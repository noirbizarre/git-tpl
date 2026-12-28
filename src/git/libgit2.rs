//! The libgit2 backend.
//!
//! **This is the only file permitted to name `git2`.** The
//! `git-backend-isolation` prek hook fails the commit if `git2::` appears
//! anywhere else under `src/`. See `docs/architecture/adr/011-git-backend-isolation.md`.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use git2::build::TreeUpdateBuilder;
use git2::{
    AutotagOption, Cred, CredentialType, Delta, DiffFormat, DiffOptions, ErrorClass, ErrorCode,
    FetchOptions, ObjectType, PushOptions, RemoteCallbacks, Repository, RepositoryOpenFlags,
};

use super::ignore::IgnoreStack;
use super::{
    AheadBehind, Change, ChangeKind, Commit, FileMode, FileStat, GitBackend, GitError,
    HistoryEntry, MergeOutcome, MergePreview, ObjectFormat, Oid, TemplateOperationGuard, TreeEntry,
};

/// A repository opened through libgit2.
pub struct LibGit2 {
    repo: Repository,
}

/// Git's conventional lock excludes native Git index writers too, unlike the
/// operation lock, which only coordinates git-tpl configuration transactions.
struct AttachmentIndexLock {
    path: PathBuf,
    file: File,
    published: bool,
}

impl Drop for AttachmentIndexLock {
    fn drop(&mut self) {
        // A failed attachment must not leave Git believing an index writer is
        // still active. After successful rename this path is already absent.
        if !self.published {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn attachment_io(context: &str, error: std::io::Error) -> GitError {
    GitError::Backend {
        context: context.into(),
        reason: error.to_string(),
    }
}

impl LibGit2 {
    /// Checkout against the original HEAD before publishing its destination.
    fn checkout_fast_forward(&self, target: Oid, expected: Option<Oid>) -> Result<(), GitError> {
        let mut transaction = self
            .repo
            .transaction()
            .map_err(|e| backend("begin checkout", &e))?;
        // Lock HEAD too: switching branches while checkout runs would otherwise
        // publish the result to a branch no longer checked out.
        transaction
            .lock_ref("HEAD")
            .map_err(|e| backend("lock HEAD", &e))?;
        let head = self
            .repo
            .find_reference("HEAD")
            .map_err(|e| backend("read HEAD", &e))?;
        let branch = head
            .symbolic_target()
            .map_err(|e| backend("read symbolic HEAD", &e))?
            .unwrap_or("HEAD");
        // Detached HEAD is already locked above; only symbolic HEAD needs
        // a second lock on the branch whose target will actually advance.
        if branch != "HEAD" {
            transaction
                .lock_ref(branch)
                .map_err(|e| backend("lock the branch", &e))?;
        }
        if self.resolve_ref(branch)? != expected {
            return Err(GitError::Backend {
                context: "fast-forward the branch".into(),
                reason: "the branch moved concurrently; inspect HEAD and retry".into(),
            });
        }
        let target = self
            .repo
            .find_commit(self.raw_oid(target)?)
            .map_err(|e| backend("read checkout target", &e))?;
        let mut checkout = git2::build::CheckoutBuilder::new();
        // Default baseline is HEAD, still unmoved under the locks. In particular,
        // ignored files are user data too, not permission to overwrite them.
        checkout.safe().overwrite_ignored(false);
        self.repo
            .checkout_tree(target.as_object(), Some(&mut checkout))
            .map_err(|e| backend("safely check out the merged tree", &e))?;
        transaction
            .set_target(
                branch,
                target.id(),
                None,
                "tpl: fast-forward to the template state",
            )
            .map_err(|e| backend("prepare the branch update", &e))?;
        transaction
            .commit()
            .map_err(|e| backend("publish the checked-out branch", &e))
    }

    /// The diff between two trees, limited to `paths`.
    ///
    /// The three diff methods below differ only in how they read the result;
    /// building it in one place is what keeps their pathspec handling and their
    /// tree resolution from drifting apart.
    fn tree_diff(
        &self,
        from: Option<Oid>,
        to: Oid,
        paths: &[String],
    ) -> Result<git2::Diff<'_>, GitError> {
        let old = from
            .map(|oid| self.raw_oid(oid))
            .transpose()?
            .map(|oid| self.repo.find_tree(oid))
            .transpose()
            .map_err(|e| backend("read the old tree", &e))?;
        let new = self
            .repo
            .find_tree(self.raw_oid(to)?)
            .map_err(|e| backend("read the new tree", &e))?;

        let mut options = DiffOptions::new();
        for path in paths {
            options
                .pathspec(path)
                .map_err(|e| backend("limit the diff to a path", &e))?;
        }

        self.repo
            .diff_tree_to_tree(old.as_ref(), Some(&new), Some(&mut options))
            .map_err(|e| backend("diff the trees", &e))
    }

    /// Open the repository containing `path`, searching upwards.
    pub fn discover(path: &Path) -> Result<Self, GitError> {
        // `open_ext` with no ceiling directories searches upwards, which is
        // what every Git command does — running `git tpl status` from a
        // subdirectory must work.
        let repo = Repository::open_ext(
            path,
            RepositoryOpenFlags::empty(),
            std::iter::empty::<&std::ffi::OsStr>(),
        )
        .map_err(|error| {
            // Anything but "not found" is a repository that could not be read;
            // calling it missing hides the only useful explanation (#272).
            if error.code() != ErrorCode::NotFound {
                return GitError::OpenRepository {
                    path: path.to_path_buf(),
                    reason: error.message().to_string(),
                };
            }
            // A `.jj` upward from here without a discoverable `.git` means
            // this is a non-colocated Jujutsu workspace: its backing store
            // at `.jj/repo/store/git` is bare and invisible to Git's own
            // discovery. `git init` would not fix it — it would create a
            // second, unrelated repository — so the diagnosis has to differ.
            if has_ancestor(path, ".jj") {
                GitError::JujutsuNotColocated {
                    path: path.to_path_buf(),
                }
            } else {
                GitError::NotARepository {
                    path: path.to_path_buf(),
                }
            }
        })?;
        Ok(Self { repo })
    }

    /// Create a repository at `path` and open it.
    pub fn init(path: &Path) -> Result<Self, GitError> {
        let repo = Repository::init(path).map_err(|e| backend("initialise the repository", &e))?;
        Ok(Self { repo })
    }

    /// Create a repository at `path`, with a fixed initial branch — `main`,
    /// never whatever `init.defaultBranch` the machine running this happens
    /// to have. Used by `git tpl test`'s isolated sandbox (ADR-033), where
    /// the whole point is a result that does not depend on the ambient Git
    /// configuration of the machine running the suite, the same way `init`
    /// (used for a real project) correctly need not guard against it.
    pub fn init_isolated(path: &Path) -> Result<Self, GitError> {
        let mut opts = git2::RepositoryInitOptions::new();
        opts.initial_head("refs/heads/main")
            .map_err(|e| backend("name the isolated branch", &e))?;
        let repo = Repository::init_opts(path, &opts)
            .map_err(|e| backend("initialise the isolated repository", &e))?;
        Ok(Self { repo })
    }

    /// Open a repository at an exact path, without searching upwards.
    ///
    /// Used for template repositories, where searching upwards could silently
    /// pick up an unrelated enclosing repository.
    pub fn open(path: &Path) -> Result<Self, GitError> {
        let repo = Repository::open(path).map_err(|e| {
            if e.code() == ErrorCode::NotFound {
                GitError::NotARepository {
                    path: path.to_path_buf(),
                }
            } else {
                GitError::OpenRepository {
                    path: path.to_path_buf(),
                    reason: e.message().to_string(),
                }
            }
        })?;
        Ok(Self { repo })
    }

    /// Initialize disposable object storage without persisting a credential-bearing remote URL.
    pub fn init_source_cache(path: &Path, format: ObjectFormat) -> Result<Self, GitError> {
        let mut options = git2::RepositoryInitOptions::new();
        options.bare(true).object_format(to_object_format(format));
        let repo = Repository::init_opts(path, &options).map_err(|e| GitError::Backend {
            context: format!("initialize source cache at {}", path.display()),
            reason: e.message().into(),
        })?;
        Ok(Self { repo })
    }

    /// Refresh the namespace read by revision lookup, never an older shadow branch.
    fn refresh_source_impl(&self, url: &str, exact: Option<Oid>) -> Result<(), GitError> {
        let mut remote = self
            .repo
            .remote_anonymous(url)
            .map_err(|e| translate_remote(url, None, &e))?;
        let mut options = FetchOptions::new();
        // As for clone_bare, an OS error before transfer is not evidence of a cache write failure.
        let receiving = Rc::new(Cell::new(false));
        let progress = Rc::clone(&receiving);
        let mut callbacks = credential_callbacks(url);
        callbacks.transfer_progress(move |_| {
            progress.set(true);
            true
        });
        options.remote_callbacks(callbacks);
        // FETCH_HEAD would persist the requested URL, including embedded access tokens.
        options.update_fetchhead(false);
        options.download_tags(AutotagOption::None);
        remote
            .fetch(
                &["+refs/heads/*:refs/heads/*", "+refs/tags/*:refs/tags/*"],
                Some(&mut options),
                Some("git-tpl: refresh source objects"),
            )
            .map_err(|e| {
                // The transport outlives a failed fetch, so a format refusal is
                // recognised without matching libgit2's message.
                let local = self.object_format();
                match remote.object_format().map(from_object_format) {
                    Ok(format) if format != local => GitError::ObjectFormat {
                        url: super::cache::redact(url),
                        remote: format,
                        local,
                    },
                    _ => translate_remote(url, receiving.get().then_some(self.repo.path()), &e),
                }
            })?;
        let advertised: std::collections::BTreeSet<String> = remote
            .list()
            .map_err(|e| translate_remote(url, None, &e))?
            .iter()
            .map(|head| head.name().to_owned())
            .collect();
        let default = remote
            .default_branch()
            .ok()
            .and_then(|name| name.as_str().ok().map(str::to_owned));
        // Explicit deletion includes tags: auto-follow/prune defaults leave moved or deleted pins stale.
        let names: Vec<String> = self
            .repo
            .references()
            .map_err(|e| GitError::Backend {
                context: "list source cache refs".into(),
                reason: e.message().into(),
            })?
            .filter_map(Result::ok)
            .filter_map(|r| r.name().ok().map(str::to_owned))
            .filter(|name| {
                (name.starts_with("refs/heads/") || name.starts_with("refs/tags/"))
                    && !advertised.contains(name)
            })
            .collect();
        for name in names {
            self.repo
                .find_reference(&name)
                .and_then(|mut r| r.delete())
                .map_err(|e| GitError::Backend {
                    context: format!("prune source reference {name}"),
                    reason: e.message().into(),
                })?;
        }
        if let Some(default) = default {
            self.repo
                .set_head(&default)
                .map_err(|e| GitError::Backend {
                    context: "update source default branch".into(),
                    reason: e.message().into(),
                })?;
        } else {
            // A deleted/default-less HEAD must not retain the previous branch's meaning.
            self.repo
                .set_head("refs/heads/__git_tpl_no_default__")
                .map_err(|e| GitError::Backend {
                    context: "clear source default branch".into(),
                    reason: e.message().into(),
                })?;
        }
        // An id of the other format is at most an abbreviation here.
        if let Some(oid) = exact
            && oid.format() == self.object_format()
            && !self.complete_commit(oid)?
        {
            receiving.set(false);
            remote
                .fetch(
                    &[&oid.to_hex()],
                    Some(&mut options),
                    Some("git-tpl: fetch source commit"),
                )
                .map_err(|e| {
                    if e.code() == ErrorCode::NotFound {
                        GitError::NoSuchRevision {
                            origin: url.into(),
                            reference: oid.to_hex(),
                        }
                    } else {
                        translate_remote(url, receiving.get().then_some(self.repo.path()), &e)
                    }
                })?;
        }
        Ok(())
    }

    /// A commit alone is insufficient for an offline hit after an interrupted transfer.
    fn complete_commit_impl(&self, oid: Oid) -> Result<bool, GitError> {
        let Ok(Ok(commit)) = self.raw_oid(oid).map(|oid| self.repo.find_commit(oid)) else {
            return Ok(false);
        };
        let Ok(tree) = commit.tree() else {
            return Ok(false);
        };
        let mut complete = true;
        let walked = tree.walk(git2::TreeWalkMode::PreOrder, |_, entry| {
            // Gitlinks refer to another repository and intentionally have no local object.
            if entry.filemode() != 0o160000 && self.repo.find_object(entry.id(), None).is_err() {
                complete = false;
                return git2::TreeWalkResult::Abort;
            }
            git2::TreeWalkResult::Ok
        });
        if !complete {
            return Ok(false);
        }
        walked.map_err(|e| GitError::Backend {
            context: "validate cached source tree".into(),
            reason: e.message().into(),
        })?;
        Ok(complete)
    }

    /// Clone a template repository into `into`, as a bare mirror.
    ///
    /// The callbacks are here to attribute a failure, not to report progress.
    /// A clone writes a repository as well as reading a remote, and libgit2
    /// gives both halves `ErrorClass::Os` — "Disk quota exceeded" and
    /// "Connection refused" are indistinguishable by class or code. So the
    /// stage is recorded as it is passed: `remote_create` runs once the
    /// repository exists and before anything connects, and `transfer_progress`
    /// runs once objects are arriving. Where the clone stopped says which half
    /// failed, and no message has to be guessed at.
    pub fn clone_bare(url: &str, into: &Path) -> Result<Self, GitError> {
        let mut builder = git2::build::RepoBuilder::new();
        builder.bare(true);

        let stage = Rc::new(Cell::new(Stage::Creating));

        let creating = Rc::clone(&stage);
        builder.remote_create(move |repo, name, url| {
            creating.set(Stage::Connecting);
            repo.remote(name, url)
        });

        let mut callbacks = credential_callbacks(url);
        let receiving = Rc::clone(&stage);
        callbacks.transfer_progress(move |_| {
            receiving.set(Stage::Receiving);
            true
        });

        let mut fetch = FetchOptions::new();
        fetch.remote_callbacks(callbacks);
        // Tags matter: `ref = "v1.4.0"` is a common way to pin a template, and
        // the default fetch would not bring them.
        fetch.download_tags(AutotagOption::All);
        builder.fetch_options(fetch);

        let repo = builder.clone(url, into).map_err(|e| match stage.get() {
            // Never reached `remote_create`, so nothing was sent anywhere: the
            // repository itself could not be written. This is the case that
            // used to be reported as `tpl::git::network`, telling a user with a
            // full $TMPDIR to go and check their proxy.
            Stage::Creating => GitError::Clone {
                url: url.to_string(),
                path: into.to_path_buf(),
                reason: e.message().to_string(),
            },
            // Past the creation. The two remaining stages differ only in
            // whether there is a destination to blame: while connecting there
            // is nothing written yet, so the wire is the only candidate; once
            // objects are arriving the remote has demonstrably answered, and a
            // failure that is not a transport error is the local write.
            stage => {
                let destination = matches!(stage, Stage::Receiving).then_some(into);
                translate_remote(url, destination, &e)
            }
        })?;
        Ok(Self { repo })
    }

    /// The only way an id reaches libgit2.
    ///
    /// libgit2 formats an id of the wrong length past the end of its object
    /// path buffer (rust-lang/git2-rs#1356), so a mismatch must stop here.
    fn raw_oid(&self, oid: Oid) -> Result<git2::Oid, GitError> {
        let format = self.object_format();
        if oid.format() != format {
            return Err(GitError::Backend {
                context: format!("could not look up object {oid}"),
                reason: format!(
                    "it is a {} id, but the repository uses {format}",
                    oid.format()
                ),
            });
        }
        git2::Oid::from_bytes(oid.as_bytes()).map_err(|e| backend("read an object id", &e))
    }

    /// The signature to author commits with.
    fn signature(&self) -> Result<git2::Signature<'_>, GitError> {
        self.repo.signature().map_err(|_| GitError::NoIdentity)
    }

    /// Turn `collect_workdir`'s output into blobs and a tree.
    ///
    /// Shared by `tree_from_workdir` and `tree_from_directory`: both walk a
    /// directory into the same `(relative path, absolute path, mode)`
    /// shape, and differ only in whether that walk consulted an `IgnoreStack`.
    fn tree_from_entries(
        &self,
        entries: Vec<(String, PathBuf, FileMode)>,
    ) -> Result<Oid, GitError> {
        let mut blobs = Vec::new();
        for (path, absolute, mode) in entries {
            // read_link never follows a dangling link or a directory link into another tree.
            let content = if mode == FileMode::Link {
                std::fs::read_link(&absolute)
                    .map(|target| target.into_os_string().into_encoded_bytes())
            } else {
                std::fs::read(&absolute)
            }
            .map_err(|e| GitError::Backend {
                context: format!("read `{}`", absolute.display()),
                reason: e.to_string(),
            })?;
            let oid = self.write_blob(&content)?;
            blobs.push(TreeEntry { path, oid, mode });
        }

        self.build_tree(&blobs)
    }
}

impl GitBackend for LibGit2 {
    fn object_format(&self) -> ObjectFormat {
        from_object_format(self.repo.object_format())
    }

    fn refresh_source(&self, url: &str, exact: Option<Oid>) -> Result<(), GitError> {
        self.refresh_source_impl(url, exact)
    }

    fn complete_commit(&self, oid: Oid) -> Result<bool, GitError> {
        self.complete_commit_impl(oid)
    }
    fn lock_template_operation(&self) -> Result<TemplateOperationGuard, GitError> {
        // repo.path() is worktree-private for linked worktrees: their project
        // configurations are separate even though rendered refs are shared (CAS).
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.repo.path().join("tpl-operation.lock"))
            .map_err(|e| attachment_io("open the template-operation lock", e))?;
        file.try_lock().map_err(|e| match e {
            std::fs::TryLockError::WouldBlock => GitError::RepositoryBusy,
            std::fs::TryLockError::Error(error) => {
                attachment_io("lock the template operation", error)
            }
        })?;
        Ok(TemplateOperationGuard { _file: file })
    }

    fn git_dir(&self) -> PathBuf {
        self.repo.path().to_path_buf()
    }

    fn workdir(&self) -> Result<PathBuf, GitError> {
        self.repo
            .workdir()
            .map(Path::to_path_buf)
            .ok_or_else(|| GitError::NotARepository {
                path: self.repo.path().to_path_buf(),
            })
    }

    fn is_empty(&self) -> Result<bool, GitError> {
        Ok(self.repo.head().is_err())
    }

    fn is_clean(&self) -> Result<bool, GitError> {
        let mut options = git2::StatusOptions::new();
        // libgit2 2.0 rewrites stale index stat data during status by default.
        // `update` must not write the index at all (invariant 1).
        options
            .include_untracked(false)
            .include_ignored(false)
            .update_index(false);
        let statuses = self
            .repo
            .statuses(Some(&mut options))
            .map_err(|e| backend("read the repository status", &e))?;
        Ok(statuses.is_empty())
    }

    fn is_index_clean(&self) -> Result<bool, GitError> {
        let mut index = self
            .repo
            .index()
            .map_err(|e| backend("read the attachment index", &e))?;
        // Index publication uses an atomic rename, and other Git processes may
        // stage while we prompt; neither may be hidden by libgit2's cached index.
        index
            .read(true)
            .map_err(|e| backend("refresh the attachment index", &e))?;
        if index.has_conflicts() {
            return Ok(false);
        }
        let head = self
            .head_commit()?
            .map(|oid| self.raw_oid(oid))
            .transpose()?
            .map(|oid| self.repo.find_commit(oid).and_then(|commit| commit.tree()))
            .transpose()
            .map_err(|e| backend("read the attachment baseline", &e))?;
        // A tree/index diff ignores unstaged worktree edits and compares an
        // unborn index against emptiness rather than declaring it clean.
        let diff = self
            .repo
            .diff_tree_to_index(head.as_ref(), Some(&index), None)
            .map_err(|e| backend("compare the attachment index to HEAD", &e))?;
        Ok(diff.deltas().len() == 0)
    }

    fn is_normal_state(&self) -> bool {
        self.repo.state() == git2::RepositoryState::Clean
    }

    fn head_commit(&self) -> Result<Option<Oid>, GitError> {
        match self.repo.head() {
            Ok(head) => {
                let commit = head
                    .peel_to_commit()
                    .map_err(|e| backend("resolve HEAD", &e))?;
                Ok(Some(to_oid(commit.id())))
            }
            // An unborn branch is a normal state, not an error: `git tpl init`
            // in a fresh `git init` must work.
            Err(e) if e.code() == ErrorCode::UnbornBranch || e.code() == ErrorCode::NotFound => {
                Ok(None)
            }
            Err(e) => Err(backend("resolve HEAD", &e)),
        }
    }

    fn head_branch(&self) -> Result<Option<String>, GitError> {
        match self.repo.head() {
            // git2 0.21 reports a non-UTF-8 branch name as an error; a name we
            // cannot spell is as good as absent to every caller here.
            Ok(head) => Ok(head.shorthand().ok().map(str::to_string)),
            Err(e) if e.code() == ErrorCode::UnbornBranch => {
                // An unborn HEAD still names the branch it will create.
                Ok(self
                    .repo
                    .find_reference("HEAD")
                    .ok()
                    // `Result<Option<&str>>`: `Err` is non-UTF-8, `Ok(None)` is
                    // a direct rather than a symbolic reference.
                    .and_then(|r| r.symbolic_target().ok().flatten().map(str::to_string))
                    .and_then(|t| t.strip_prefix("refs/heads/").map(str::to_string)))
            }
            Err(_) => Ok(None),
        }
    }

    fn resolve_ref(&self, name: &str) -> Result<Option<Oid>, GitError> {
        match self.repo.find_reference(name) {
            Ok(reference) => {
                let commit = reference
                    .peel_to_commit()
                    .map_err(|e| backend("resolve the ref", &e))?;
                Ok(Some(to_oid(commit.id())))
            }
            Err(e) if e.code() == ErrorCode::NotFound => Ok(None),
            Err(e) => Err(backend("look up the ref", &e)),
        }
    }

    fn commit(&self, oid: Oid) -> Result<Commit, GitError> {
        let commit = self
            .repo
            .find_commit(self.raw_oid(oid)?)
            .map_err(|e| backend("read the commit", &e))?;
        Ok(Commit {
            oid,
            tree: to_oid(commit.tree_id()),
            parents: commit.parent_ids().map(to_oid).collect(),
            message: commit.message().unwrap_or_default().to_string(),
        })
    }

    fn history(
        &self,
        tip: Oid,
        hide: Option<Oid>,
        max_count: Option<usize>,
    ) -> Result<Vec<HistoryEntry>, GitError> {
        let mut walk = self
            .repo
            .revwalk()
            .map_err(|e| backend("prepare history", &e))?;
        // Topology wins over clock skew: a parent must not appear ahead of its child.
        walk.set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::TIME)
            .map_err(|e| backend("order history", &e))?;
        walk.push(self.raw_oid(tip)?)
            .map_err(|e| backend("start history", &e))?;
        if let Some(hide) = hide {
            walk.hide(self.raw_oid(hide)?)
                .map_err(|e| backend("exclude applied history", &e))?;
        }
        walk.take(max_count.unwrap_or(usize::MAX))
            .map(|oid| {
                let oid = oid.map_err(|e| backend("walk history", &e))?;
                let commit = self
                    .repo
                    .find_commit(oid)
                    .map_err(|e| backend("read history commit", &e))?;
                // A bad encoding must not hide a commit from a changelog.
                let message = String::from_utf8_lossy(commit.message_bytes());
                Ok(HistoryEntry {
                    oid: to_oid(oid),
                    subject: message.lines().next().unwrap_or_default().to_string(),
                    committed_at: commit.time().seconds(),
                })
            })
            .collect()
    }

    fn list_tree(&self, tree: Oid) -> Result<Vec<TreeEntry>, GitError> {
        let tree = self
            .repo
            .find_tree(self.raw_oid(tree)?)
            .map_err(|e| backend("read the tree", &e))?;

        let mut entries = Vec::new();
        tree.walk(git2::TreeWalkMode::PreOrder, |dir, entry| {
            // `Ok` since git2 0.21. An entry whose name is not UTF-8 is skipped
            // exactly as before: we cannot render a path we cannot spell, and
            // silently dropping it keeps the walk deterministic.
            if let (Ok(name), Some(mode)) =
                (entry.name(), FileMode::from_u32(entry.filemode() as u32))
                && (mode.is_blob() || mode == FileMode::Link)
            {
                entries.push(TreeEntry {
                    path: format!("{dir}{name}"),
                    oid: to_oid(entry.id()),
                    mode,
                });
            }
            git2::TreeWalkResult::Ok
        })
        .map_err(|e| backend("walk the tree", &e))?;

        // Git's tree order sorts directories as if they ended in `/`, so a
        // pre-order walk does not yield paths in plain lexicographic order.
        // Rendering compares and reports these, so normalise it here rather
        // than leaving every caller to remember.
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(entries)
    }

    fn read_blob(&self, oid: Oid) -> Result<Vec<u8>, GitError> {
        let blob = self
            .repo
            .find_blob(self.raw_oid(oid)?)
            .map_err(|e| backend("read the blob", &e))?;
        Ok(blob.content().to_vec())
    }

    fn write_blob(&self, content: &[u8]) -> Result<Oid, GitError> {
        self.repo
            .blob(content)
            .map(to_oid)
            .map_err(|e| backend("write the blob", &e))
    }

    fn build_tree(&self, entries: &[TreeEntry]) -> Result<Oid, GitError> {
        // An empty tree still has to exist as an object, or a template that
        // renders nothing would fail rather than producing an empty commit.
        let empty = self
            .repo
            .treebuilder(None)
            .and_then(|b| b.write())
            .map_err(|e| backend("create the empty tree", &e))?;

        if entries.is_empty() {
            return Ok(to_oid(empty));
        }

        let mut builder = TreeUpdateBuilder::new();
        for entry in entries {
            builder
                .upsert(
                    &entry.path,
                    self.raw_oid(entry.oid)?,
                    to_filemode(entry.mode),
                )
                .map_err(|e| backend("add an entry to the tree", &e))?;
        }

        let base = self
            .repo
            .find_tree(empty)
            .map_err(|e| backend("read the empty tree", &e))?;
        builder
            .create_updated(&self.repo, &base)
            .map(to_oid)
            .map_err(|e| backend("build the tree", &e))
    }

    fn create_commit(&self, tree: Oid, parents: &[Oid], message: &str) -> Result<Oid, GitError> {
        let signature = self.signature()?;
        let tree = self
            .repo
            .find_tree(self.raw_oid(tree)?)
            .map_err(|e| backend("read the tree", &e))?;

        let parent_ids = parents
            .iter()
            .map(|p| self.raw_oid(*p))
            .collect::<Result<Vec<_>, _>>()?;
        let parent_commits: Vec<_> = parent_ids
            .into_iter()
            .map(|oid| self.repo.find_commit(oid))
            .collect::<Result<_, _>>()
            .map_err(|e| backend("read a parent commit", &e))?;
        let parent_refs: Vec<_> = parent_commits.iter().collect();

        // `None` for the ref: creating the commit and moving the ref are
        // separate steps, so that `update` can decide not to move anything if
        // the tree turned out identical.
        self.repo
            .commit(None, &signature, &signature, message, &tree, &parent_refs)
            .map(to_oid)
            .map_err(|e| backend("create the commit", &e))
    }

    fn set_ref(&self, name: &str, oid: Oid, reflog_message: &str) -> Result<(), GitError> {
        self.repo
            .reference(name, self.raw_oid(oid)?, true, reflog_message)
            .map_err(|e| backend("update the ref", &e))?;
        Ok(())
    }

    fn compare_and_set_ref(
        &self,
        name: &str,
        expected: Option<Oid>,
        target: Oid,
        message: &str,
    ) -> Result<(), GitError> {
        let mut transaction = self
            .repo
            .transaction()
            .map_err(|e| backend("begin ref publication", &e))?;
        // Absence must be checked under the same lock as publication: checking
        // first and then creating a ref can overwrite a concurrent first render.
        transaction
            .lock_ref(name)
            .map_err(|e| backend("lock the rendered ref", &e))?;
        let actual = match self.repo.find_reference(name) {
            Ok(reference) => {
                // Rendered refs are direct. Following a symbolic ref here would
                // let a writer replace another destination without locking it.
                Some(to_oid(reference.target().ok_or_else(|| {
                    GitError::Backend {
                        context: "publish the rendered ref".into(),
                        reason: format!("`{name}` must be a direct ref"),
                    }
                })?))
            }
            Err(e) if e.code() == ErrorCode::NotFound => None,
            Err(e) => return Err(backend("read the locked ref", &e)),
        };
        if actual != expected {
            return Err(GitError::StaleRef {
                name: name.into(),
                expected,
                actual,
            });
        }
        transaction
            .set_target(name, self.raw_oid(target)?, None, message)
            .map_err(|e| backend("prepare ref publication", &e))?;
        transaction
            .commit()
            .map_err(|e| backend("publish the rendered ref", &e))
    }

    fn diff_trees(
        &self,
        from: Option<Oid>,
        to: Oid,
        paths: &[String],
    ) -> Result<Vec<Change>, GitError> {
        let diff = self.tree_diff(from, to, paths)?;

        let mut changes = Vec::new();
        for delta in diff.deltas() {
            changes.push(Change {
                kind: change_kind(delta.status()),
                path: delta_path(&delta),
            });
        }

        changes.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(changes)
    }

    fn diff_stat(
        &self,
        from: Option<Oid>,
        to: Oid,
        paths: &[String],
    ) -> Result<Vec<FileStat>, GitError> {
        let diff = self.tree_diff(from, to, paths)?;

        // The counts are accumulated by path, because the line callback is
        // handed a delta rather than its index and the two must be joined
        // somehow. Order is imposed by the sort at the end, never by the map.
        let mut order: HashMap<String, usize> = HashMap::new();
        let mut stats: Vec<FileStat> = Vec::new();
        for delta in diff.deltas() {
            let path = delta_path(&delta);
            order.insert(path.clone(), stats.len());
            stats.push(FileStat {
                kind: change_kind(delta.status()),
                path,
                insertions: 0,
                deletions: 0,
                binary: false,
            });
        }

        let counted = RefCell::new(stats);
        diff.foreach(
            &mut |_, _| true,
            None,
            None,
            Some(&mut |delta, _hunk, line| {
                // `>` and `<` mark a missing trailing newline. `git diff --stat`
                // does not count them, and counting them would report "a
                // newline was added" as a changed line.
                let counter = match line.origin() {
                    '+' => 0,
                    '-' => 1,
                    _ => return true,
                };
                if let Some(&i) = order.get(&delta_path(&delta)) {
                    let mut stats = counted.borrow_mut();
                    if counter == 0 {
                        stats[i].insertions += 1;
                    } else {
                        stats[i].deletions += 1;
                    }
                }
                true
            }),
        )
        .map_err(|e| backend("summarise the diff", &e))?;

        let mut stats = counted.into_inner();

        // Read after the walk, not before: libgit2 only sets the binary flag on
        // a delta once it has loaded the file's contents, which `foreach` is
        // what causes. Asked earlier, every file claims to be text.
        for delta in diff.deltas() {
            if delta.flags().is_binary()
                && let Some(&i) = order.get(&delta_path(&delta))
            {
                stats[i].binary = true;
                // A binary delta produces no lines, so any count here would be
                // a leftover, not a measurement.
                stats[i].insertions = 0;
                stats[i].deletions = 0;
            }
        }

        stats.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(stats)
    }

    fn diff_patch(&self, from: Option<Oid>, to: Oid, paths: &[String]) -> Result<String, GitError> {
        let diff = self.tree_diff(from, to, paths)?;

        let mut out = String::new();
        diff.print(DiffFormat::Patch, |_, _, line| {
            match line.origin() {
                '+' | '-' | ' ' => out.push(line.origin()),
                _ => {}
            }
            out.push_str(&String::from_utf8_lossy(line.content()));
            true
        })
        .map_err(|e| backend("format the diff", &e))?;

        Ok(out)
    }

    fn is_ancestor(&self, ancestor: Oid, descendant: Oid) -> Result<bool, GitError> {
        self.repo
            .graph_descendant_of(self.raw_oid(descendant)?, self.raw_oid(ancestor)?)
            .or_else(|_| Ok::<bool, GitError>(ancestor == descendant))
            .map(|is_descendant| is_descendant || ancestor == descendant)
    }

    fn ahead_behind(&self, local: Oid, upstream: Oid) -> Result<AheadBehind, GitError> {
        let (ahead, behind) = self
            .repo
            .graph_ahead_behind(self.raw_oid(local)?, self.raw_oid(upstream)?)
            .map_err(|e| backend("compare the refs", &e))?;
        Ok(AheadBehind { ahead, behind })
    }

    fn merge(
        &self,
        commit: Oid,
        message: &str,
        commit_result: bool,
        stage: &[&Path],
    ) -> Result<MergeOutcome, GitError> {
        let their_commit = self
            .repo
            .find_commit(self.raw_oid(commit)?)
            .map_err(|e| backend("read the commit to merge", &e))?;
        let annotated = self
            .repo
            .find_annotated_commit(self.raw_oid(commit)?)
            .map_err(|e| backend("prepare the merge", &e))?;

        let head = self.head_commit()?;

        // No commits yet: the template commit simply becomes the branch. This
        // is `git tpl init` in a freshly `git init`ed directory, and produces
        // the cleanest possible history for a generated project.
        let Some(head_oid) = head else {
            self.checkout_fast_forward(commit, None)?;
            return Ok(MergeOutcome::FastForward { to: commit });
        };

        let (analysis, _) = self
            .repo
            .merge_analysis(&[&annotated])
            .map_err(|e| backend("analyse the merge", &e))?;

        if analysis.is_up_to_date() {
            return Ok(MergeOutcome::UpToDate);
        }

        if analysis.is_fast_forward() {
            self.checkout_fast_forward(commit, Some(head_oid))?;
            return Ok(MergeOutcome::FastForward { to: commit });
        }

        // A real merge. libgit2's `merge` writes the result into the index and
        // the worktree, leaving conflicts exactly as Git would — which is the
        // whole point: git-tpl contributes no conflict resolution.
        let mut checkout = git2::build::CheckoutBuilder::new();
        checkout.allow_conflicts(true).conflict_style_merge(true);

        self.repo
            .merge(&[&annotated], None, Some(&mut checkout))
            .map_err(|e| backend("merge", &e))?;

        let mut index = self
            .repo
            .index()
            .map_err(|e| backend("read the index", &e))?;

        if index.has_conflicts() {
            let mut paths: Vec<String> = index
                .conflicts()
                .map_err(|e| backend("read the conflicts", &e))?
                .filter_map(|c| c.ok())
                .filter_map(|c| {
                    c.our
                        .or(c.their)
                        .or(c.ancestor)
                        .map(|entry| String::from_utf8_lossy(&entry.path).into_owned())
                })
                .collect();
            paths.sort();
            paths.dedup();
            // The merge state is left in place deliberately, so that
            // `git status`, `git mergetool` and `git merge --abort` all work.
            return Ok(MergeOutcome::Conflicted { paths });
        }

        if !commit_result {
            return Ok(MergeOutcome::Staged);
        }

        // Staged into the merge's own index rather than committed on top of the
        // merge afterwards: a second commit adding only the attachment said
        // nothing the merge did not, and made every `init` two commits deep.
        // See ADR-021.
        //
        // `write` as well as `add_path`, or the on-disk index disagrees with
        // the commit about to be made and the file reads as modified in
        // `git status`.
        if !stage.is_empty() {
            for path in stage {
                index
                    .add_path(path)
                    .map_err(|e| backend("stage the file", &e))?;
            }
            index.write().map_err(|e| backend("write the index", &e))?;
        }

        let tree_oid = index
            .write_tree_to(&self.repo)
            .map_err(|e| backend("write the merged tree", &e))?;
        let tree = self
            .repo
            .find_tree(tree_oid)
            .map_err(|e| backend("read the merged tree", &e))?;
        let head_commit = self
            .repo
            .find_commit(self.raw_oid(head_oid)?)
            .map_err(|e| backend("read HEAD", &e))?;
        let signature = self.signature()?;

        let merge_commit = self
            .repo
            .commit(
                Some("HEAD"),
                &signature,
                &signature,
                message,
                &tree,
                &[&head_commit, &their_commit],
            )
            .map_err(|e| backend("create the merge commit", &e))?;

        self.repo
            .cleanup_state()
            .map_err(|e| backend("clean up the merge state", &e))?;

        Ok(MergeOutcome::Merged {
            commit: to_oid(merge_commit),
        })
    }

    fn merge_explicit(
        &self,
        commit: Oid,
        message: &str,
        commit_result: bool,
    ) -> Result<MergeOutcome, GitError> {
        // Native Git can include staged edits in a merge commit. They belong
        // to the user, and must never ride along with template integration.
        if !self.is_normal_state() {
            return Err(GitError::RepositoryBusy);
        }
        if !self.is_index_clean()? {
            return Err(GitError::DirtyIndex);
        }
        let before = self.head_commit()?;
        let root = self.repo.workdir().unwrap_or(self.repo.path());
        let mut command = std::process::Command::new("git");
        // A caller's hook environment must not redirect integration to another
        // repository or index, especially in linked worktrees.
        for key in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_COMMON_DIR",
            "GIT_OBJECT_DIRECTORY",
            "GIT_ALTERNATE_OBJECT_DIRECTORIES",
            "GIT_INDEX_FILE",
            "GIT_NAMESPACE",
        ] {
            command.env_remove(key);
        }
        let output = command
            .current_dir(root)
            .arg("--git-dir")
            .arg(self.repo.path())
            .arg("--work-tree")
            .arg(root)
            // Explicit options override branch mergeOptions: never squash away
            // the merge base or hide local/configuration edits in an autostash.
            .args([
                "merge",
                "--ff",
                "--no-squash",
                "--no-autostash",
                "--no-edit",
                "--no-overwrite-ignore",
                "--allow-unrelated-histories",
            ])
            .arg(if commit_result {
                "--commit"
            } else {
                "--no-commit"
            })
            .arg("--message")
            .arg(message)
            .arg(commit.to_hex())
            // Driver and hook stdout must not escape into the JSON envelope.
            .output()
            .map_err(|error| GitError::MergeFailed {
                reason: error.to_string(),
            })?;

        let mut index = self
            .repo
            .index()
            .map_err(|e| backend("read the index", &e))?;
        // libgit2 caches the index across calls; native Git wrote it externally.
        index
            .read(true)
            .map_err(|e| backend("refresh the index", &e))?;
        if output.status.code() == Some(1) && index.has_conflicts() {
            let mut paths = BTreeSet::new();
            for conflict in index
                .conflicts()
                .map_err(|e| backend("read the conflicts", &e))?
            {
                let conflict = conflict.map_err(|e| backend("read a conflict", &e))?;
                if let Some(entry) = conflict.our.or(conflict.their).or(conflict.ancestor) {
                    paths.insert(String::from_utf8_lossy(&entry.path).into_owned());
                }
            }
            // Ordinary conflicts are successful outcomes; fatal driver/hook
            // failures remain errors even if Git left partial merge state.
            return Ok(MergeOutcome::Conflicted {
                paths: paths.into_iter().collect(),
            });
        }
        if !output.status.success() {
            let reason = format!(
                "{}\n{}",
                String::from_utf8_lossy(&output.stderr).trim(),
                String::from_utf8_lossy(&output.stdout).trim(),
            );
            return Err(GitError::MergeFailed {
                reason: if reason.trim().is_empty() {
                    output.status.to_string()
                } else {
                    reason.trim().to_owned()
                },
            });
        }
        let after = self.head_commit()?;
        if after != before {
            let after = after.ok_or_else(|| GitError::MergeFailed {
                reason: "HEAD disappeared during integration".into(),
            })?;
            return Ok(if after == commit {
                MergeOutcome::FastForward { to: after }
            } else {
                MergeOutcome::Merged { commit: after }
            });
        }
        if self.repo.state() == git2::RepositoryState::Merge {
            return Ok(MergeOutcome::Staged);
        }
        Ok(MergeOutcome::UpToDate)
    }

    fn merge_preview(&self, ours: Oid, theirs: Oid) -> Result<MergePreview, GitError> {
        let our_commit = self
            .repo
            .find_commit(self.raw_oid(ours)?)
            .map_err(|e| backend("read the commit to merge into", &e))?;
        let their_commit = self
            .repo
            .find_commit(self.raw_oid(theirs)?)
            .map_err(|e| backend("read the commit to merge", &e))?;

        // `merge_commits` produces an index of its own rather than the
        // repository's. Nothing on disk moves, which is what lets `git tpl diff`
        // preview a merge without touching HEAD, the index or the worktree.
        let mut index = self
            .repo
            .merge_commits(&our_commit, &their_commit, None)
            .map_err(|e| backend("merge in memory", &e))?;

        let mut conflicts: Vec<String> = Vec::new();

        if index.has_conflicts() {
            // Collected before resolving: `conflicts()` borrows the index, and
            // the loop below has to mutate it.
            let pending: Vec<git2::IndexConflict> = index
                .conflicts()
                .map_err(|e| backend("read the conflicts", &e))?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| backend("read the conflicts", &e))?;

            for conflict in pending {
                let entry = conflict
                    .our
                    .as_ref()
                    .or(conflict.their.as_ref())
                    .or(conflict.ancestor.as_ref())
                    .ok_or_else(|| GitError::Backend {
                        context: "resolve a conflict for the preview".into(),
                        reason: "the conflict names no file on any side".into(),
                    })?;
                let path = String::from_utf8_lossy(&entry.path).into_owned();
                conflicts.push(path.clone());

                // Conflict markers rather than a resolution: this mirrors
                // `git merge-tree --write-tree`, and a preview that quietly
                // picked a side would understate the work a merge leaves.
                let (mode, content) = match (&conflict.ancestor, &conflict.our, &conflict.their) {
                    (Some(ancestor), Some(our), Some(their)) => {
                        let merged = self
                            .repo
                            .merge_file_from_index(ancestor, our, their, None)
                            .map_err(|e| backend("merge a conflicting file", &e))?;
                        (merged.mode(), merged.content().to_vec())
                    }
                    (None, Some(our), Some(their)) => {
                        // Both sides added the file, so there is no ancestor to
                        // diff against. An empty one gives the same markers Git
                        // writes for an add/add conflict.
                        let empty = self
                            .repo
                            .blob(&[])
                            .map_err(|e| backend("write the empty ancestor blob", &e))?;
                        let mut ancestor = copy_entry(our);
                        ancestor.id = empty;
                        let merged = self
                            .repo
                            .merge_file_from_index(&ancestor, our, their, None)
                            .map_err(|e| backend("merge a conflicting file", &e))?;
                        (merged.mode(), merged.content().to_vec())
                    }
                    _ => {
                        // One side deleted what the other changed. Git keeps the
                        // surviving content and leaves the decision to the user;
                        // so does the preview.
                        let blob = self
                            .repo
                            .find_blob(entry.id)
                            .map_err(|e| backend("read a conflicting file", &e))?;
                        (entry.mode, blob.content().to_vec())
                    }
                };

                index
                    .conflict_remove(Path::new(&path))
                    .map_err(|e| backend("clear a conflict", &e))?;
                // The blob is written to the repository first, and the entry
                // added by id: the index `merge_commits` hands back is
                // free-standing, so it cannot write content itself.
                let blob = self
                    .repo
                    .blob(&content)
                    .map_err(|e| backend("write the conflicted file", &e))?;
                index
                    .add(&git2::IndexEntry {
                        ctime: git2::IndexTime::new(0, 0),
                        mtime: git2::IndexTime::new(0, 0),
                        dev: 0,
                        ino: 0,
                        // libgit2 leaves the mode at zero when it cannot agree
                        // on one; a regular file is the only sane fallback for
                        // content it just produced.
                        mode: if mode == 0 { 0o100644 } else { mode },
                        uid: 0,
                        gid: 0,
                        file_size: content.len() as u32,
                        id: blob,
                        // Stage zero: an entry still at a conflict stage cannot
                        // be written into a tree.
                        flags: 0,
                        flags_extended: 0,
                        path: path.clone().into_bytes(),
                    })
                    .map_err(|e| backend("record the conflicted file", &e))?;
            }

            conflicts.sort();
            conflicts.dedup();
        }

        let tree = index
            .write_tree_to(&self.repo)
            .map_err(|e| backend("write the merged tree", &e))?;

        Ok(MergePreview {
            tree: to_oid(tree),
            conflicts,
        })
    }

    fn fetch_refspec(&self, remote: &str, refspec: &str) -> Result<(), GitError> {
        let mut remote_handle = self
            .repo
            .find_remote(remote)
            .map_err(|_| GitError::Backend {
                context: format!("find the remote `{remote}`"),
                reason: format!("no remote named `{remote}` is configured"),
            })?;
        let url = remote_handle.url().unwrap_or(remote).to_string();

        let mut options = FetchOptions::new();
        options.remote_callbacks(credential_callbacks(&url));

        remote_handle
            .fetch(&[refspec], Some(&mut options), None)
            .map_err(|e| translate_remote(&url, None, &e))
    }

    fn push_refspec(&self, remote: &str, refspec: &str) -> Result<(), GitError> {
        let mut remote_handle = self
            .repo
            .find_remote(remote)
            .map_err(|_| GitError::Backend {
                context: format!("find the remote `{remote}`"),
                reason: format!("no remote named `{remote}` is configured"),
            })?;
        let url = remote_handle.url().unwrap_or(remote).to_string();

        let mut rejection = None;
        {
            let mut callbacks = credential_callbacks(&url);
            // Transport success only means the pack arrived. Receive hooks and
            // server policy reject individual refs through this callback.
            callbacks.push_update_reference(|reference, status| {
                if let Some(reason) = status {
                    rejection = Some((reference.to_string(), reason.to_string()));
                }
                Ok(())
            });
            let mut options = PushOptions::new();
            options.remote_callbacks(callbacks);
            remote_handle
                .push(&[refspec], Some(&mut options))
                .map_err(|e| translate_remote(&url, None, &e))?;
        }
        match rejection {
            Some((reference, reason)) => Err(GitError::PushRejected { reference, reason }),
            None => Ok(()),
        }
    }

    fn add_remote(&self, name: &str, url: &str) -> Result<(), GitError> {
        self.repo.remote(name, url).map(|_| ()).map_err(|e| {
            // Reported as its own kind rather than as a backend failure: the
            // caller asks `remote_url` first, but that reports a non-UTF-8 URL
            // as absent, so an existing remote can still surface here and is
            // not an error the user did anything to cause.
            if e.code() == ErrorCode::Exists {
                return GitError::RemoteExists {
                    name: name.to_string(),
                };
            }
            backend(&format!("add the remote `{name}`"), &e)
        })
    }

    fn config_string(&self, key: &str) -> Result<Option<String>, GitError> {
        // A snapshot reads through Git's own precedence — repository, then
        // user, then system — so `git config tpl.remote` and git-tpl always
        // agree about what is in effect.
        let mut config = self
            .repo
            .config()
            .map_err(|e| backend("read the Git configuration", &e))?;
        let snapshot = config
            .snapshot()
            .map_err(|e| backend("snapshot the Git configuration", &e))?;
        match snapshot.get_str(key) {
            Ok(value) => Ok(Some(value.to_string())),
            Err(e) if e.code() == ErrorCode::NotFound => Ok(None),
            Err(e) => Err(backend("read a configuration value", &e)),
        }
    }

    fn config_bool(&self, key: &str) -> Result<Option<bool>, GitError> {
        let mut config = self
            .repo
            .config()
            .map_err(|e| backend("read the Git configuration", &e))?;
        let snapshot = config
            .snapshot()
            .map_err(|e| backend("snapshot the Git configuration", &e))?;
        match snapshot.get_bool(key) {
            Ok(value) => Ok(Some(value)),
            Err(e) if e.code() == ErrorCode::NotFound => Ok(None),
            Err(e) => Err(backend("read a configuration value", &e)),
        }
    }

    fn global_config_bool(key: &str) -> Result<Option<bool>, GitError> {
        let config = git2::Config::open_default()
            .map_err(|e| backend("read the global Git configuration", &e))?;
        match config.get_bool(key) {
            Ok(value) => Ok(Some(value)),
            Err(e) if e.code() == ErrorCode::NotFound => Ok(None),
            Err(e) => Err(backend("read a global configuration value", &e)),
        }
    }

    fn config_entries(&self) -> Result<Vec<(String, String)>, GitError> {
        let mut config = self
            .repo
            .config()
            .map_err(|e| backend("read the Git configuration", &e))?;
        // The snapshot must outlive the iterator, which borrows it.
        let snapshot = config
            .snapshot()
            .map_err(|e| backend("snapshot the Git configuration", &e))?;
        let entries = snapshot
            .entries(None)
            .map_err(|e| backend("list the Git configuration", &e))?;

        let mut collected = Vec::new();
        entries
            .for_each(|entry| {
                // Non-UTF-8 keys and values are skipped rather than lossily
                // converted: a mangled seed is worse than an absent one,
                // because the user would have to notice and correct it.
                if let (Ok(name), Ok(value)) = (entry.name(), entry.value()) {
                    collected.push((name.to_string(), value.to_string()));
                }
            })
            .map_err(|e| backend("read a configuration entry", &e))?;
        Ok(collected)
    }

    fn remote_url(&self, name: &str) -> Result<Option<String>, GitError> {
        match self.repo.find_remote(name) {
            // A non-UTF-8 URL is skipped for the same reason a non-UTF-8
            // configuration value is: it cannot be shown at a prompt.
            Ok(remote) => Ok(remote.url().ok().map(str::to_string)),
            Err(e) if e.code() == ErrorCode::NotFound => Ok(None),
            Err(e) => Err(backend("read a remote", &e)),
        }
    }

    fn resolve_revision(&self, reference: &str, origin: &str) -> Result<Oid, GitError> {
        // `revparse_single` handles SHAs, tags and local branches. A bare
        // clone's branches live under `refs/remotes/origin/`, so a plain
        // `main` needs the fallback below.
        let candidates = [
            reference.to_string(),
            format!("refs/tags/{reference}"),
            format!("refs/remotes/origin/{reference}"),
            format!("refs/heads/{reference}"),
        ];

        for candidate in &candidates {
            if let Ok(object) = self.repo.revparse_single(candidate)
                && let Ok(commit) = object.peel_to_commit()
            {
                return Ok(to_oid(commit.id()));
            }
        }

        Err(GitError::NoSuchRevision {
            reference: reference.to_string(),
            origin: origin.to_string(),
        })
    }

    fn is_tag(&self, reference: &str) -> Result<bool, GitError> {
        // Mirrors the `refs/tags/{reference}` candidate in `resolve_revision`
        // exactly, so the two can never disagree about what counts as a tag.
        Ok(self
            .repo
            .revparse_single(&format!("refs/tags/{reference}"))
            .is_ok())
    }

    fn resolve_pin(&self, reference: &str, origin: &str) -> Result<Option<Oid>, GitError> {
        let missing = || GitError::NoSuchRevision {
            reference: reference.into(),
            origin: origin.into(),
        };
        // Full IDs must stay immutable even when an untrusted repository supplies
        // a same-named tag; cached acquisition uses the same exact-object rule.
        let format = self.object_format();
        if let Some(oid) = Oid::parse(reference).filter(|oid| oid.format() == format) {
            self.repo
                .find_commit(self.raw_oid(oid)?)
                .map_err(|_| missing())?;
            return Ok(Some(oid));
        }
        let tag = if reference.starts_with("refs/tags/") {
            reference.to_string()
        } else {
            format!("refs/tags/{reference}")
        };
        // Exact ref lookup excludes revspec operators and gives tags precedence
        // over same-named branches, without validating then resolving again.
        match self.repo.find_reference(&tag) {
            Ok(tag) => {
                return tag
                    .peel_to_commit()
                    .map(|commit| Some(to_oid(commit.id())))
                    .map_err(|_| missing());
            }
            Err(e) if e.code() == ErrorCode::NotFound || e.code() == ErrorCode::InvalidSpec => {}
            Err(e) => return Err(backend("look up the pinned tag", &e)),
        }
        if !(7..=format.hex_len()).contains(&reference.len())
            || !reference.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Ok(None);
        }
        // Look up objects, never names. Do not peel a blob/tree/tag object into
        // a commit or filter ambiguity away by searching commits alone.
        let object = self
            .repo
            .find_object_by_prefix(reference, None)
            .map_err(|_| missing())?;
        let commit = object.into_commit().map_err(|_| missing())?;
        Ok(Some(to_oid(commit.id())))
    }

    fn default_branch(&self) -> Result<String, GitError> {
        // `HEAD` in a bare clone points at whatever the remote said its default
        // branch was, which is the correct answer and needs no guessing between
        // `main` and `master`.
        if let Ok(head) = self.repo.head()
            // `Result` since git2 0.21: a non-UTF-8 name is an error rather
            // than a silent `None`. Either way we fall through to the guesses.
            && let Ok(name) = head.shorthand()
        {
            return Ok(name.to_string());
        }
        for candidate in ["main", "master"] {
            if self.resolve_revision(candidate, "").is_ok() {
                return Ok(candidate.to_string());
            }
        }
        Err(GitError::NoSuchRevision {
            reference: "HEAD".into(),
            origin: "the template repository".into(),
        })
    }

    fn commit_tree(&self, commit: Oid) -> Result<Oid, GitError> {
        let commit = self
            .repo
            .find_commit(self.raw_oid(commit)?)
            .map_err(|e| backend("read the commit", &e))?;
        Ok(to_oid(commit.tree_id()))
    }

    fn commit_tree_if_exists(&self, commit: Oid) -> Result<Option<Oid>, GitError> {
        // A source may have changed format since this commit was recorded.
        if commit.format() != self.object_format() {
            return Ok(None);
        }
        match self.repo.find_commit(self.raw_oid(commit)?) {
            Ok(commit) => Ok(Some(to_oid(commit.tree_id()))),
            Err(error) if error.code() == ErrorCode::NotFound => Ok(None),
            Err(error) => Err(backend("read the commit", &error)),
        }
    }

    fn tree_from_workdir(&self, root: &Path) -> Result<(Oid, Vec<String>), GitError> {
        // Git's workdir and the caller can spell the same directory through
        // different aliases (/var vs /private/var, or Windows path prefixes).
        // Tracked-path membership and ignore matching need one identity.
        let root = root
            .canonicalize()
            .map_err(|e| attachment_io("resolve the working-tree snapshot root", e))?;
        // The rules in force above `root`. `root` is the template source, which
        // may sit below the working tree, and the outer rules still apply.
        //
        // `core.excludesFile` comes from libgit2's own config chain rather than
        // from the environment, so a repository-local override means here what
        // it means to Git — and the ignore stack agrees with the value every
        // other part of the tool would read.
        let workdir = self
            .repo
            .workdir()
            .ok_or_else(|| GitError::Backend {
                context: "read the working tree".into(),
                reason: "the repository is bare".into(),
            })?
            .canonicalize()
            .map_err(|e| attachment_io("resolve the working tree", e))?;
        let excludes_file = self
            .repo
            .config()
            .ok()
            .and_then(|config| config.get_path("core.excludesFile").ok());
        let stack = IgnoreStack::new(&workdir, self.repo.path(), excludes_file.as_deref(), &root);

        // Ignore rules govern discovery, never files already tracked in the
        // index. Include their ancestors so ignored directories are not pruned.
        let index = self
            .repo
            .index()
            .map_err(|e| backend("read tracked paths", &e))?;
        let mut tracked = BTreeSet::new();
        for entry in index.iter() {
            let path = workdir.join(String::from_utf8_lossy(&entry.path).as_ref());
            for ancestor in path.ancestors().take_while(|p| p.starts_with(&workdir)) {
                tracked.insert(ancestor.to_path_buf());
            }
        }

        let mut entries = Vec::new();
        let mut ignored = Vec::new();
        collect_workdir(
            &root,
            &root,
            Some(&stack),
            &tracked,
            false,
            &mut entries,
            &mut ignored,
        )?;
        ignored.sort();
        entries.sort_by(|a, b| a.0.cmp(&b.0));

        Ok((self.tree_from_entries(entries)?, ignored))
    }

    fn tree_from_directory(&self, dir: &Path) -> Result<Oid, GitError> {
        let mut entries = Vec::new();
        // Discarded: nothing here is ignored, because nothing is checked
        // against an `IgnoreStack` — `collect_workdir` is only asked to skip
        // `.git` and to walk in a deterministic order.
        let mut ignored = Vec::new();
        collect_workdir(
            dir,
            dir,
            None,
            &BTreeSet::new(),
            false,
            &mut entries,
            &mut ignored,
        )?;
        entries.sort_by(|a, b| a.0.cmp(&b.0));

        self.tree_from_entries(entries)
    }

    fn read_path(&self, tree: Oid, path: &str) -> Result<Option<Vec<u8>>, GitError> {
        let tree = self
            .repo
            .find_tree(self.raw_oid(tree)?)
            .map_err(|e| backend("read the tree", &e))?;
        match tree.get_path(Path::new(path)) {
            Ok(entry) => {
                let blob = self
                    .repo
                    .find_blob(entry.id())
                    .map_err(|e| backend("read the file", &e))?;
                Ok(Some(blob.content().to_vec()))
            }
            Err(e) if e.code() == ErrorCode::NotFound => Ok(None),
            Err(e) => Err(backend("look up the path", &e)),
        }
    }

    fn subtree(&self, tree: Oid, path: &str) -> Result<Option<Oid>, GitError> {
        if path.is_empty() || path == "." {
            return Ok(Some(tree));
        }
        let tree = self
            .repo
            .find_tree(self.raw_oid(tree)?)
            .map_err(|e| backend("read the tree", &e))?;
        match tree.get_path(Path::new(path)) {
            Ok(entry) if entry.kind() == Some(ObjectType::Tree) => Ok(Some(to_oid(entry.id()))),
            Ok(_) => Ok(None),
            Err(e) if e.code() == ErrorCode::NotFound => Ok(None),
            Err(e) => Err(backend("look up the subtree", &e)),
        }
    }

    fn stage(&self, relative: &Path) -> Result<(), GitError> {
        let mut index = self
            .repo
            .index()
            .map_err(|e| backend("read the index", &e))?;
        index
            .add_path(relative)
            .map_err(|e| backend("stage the file", &e))?;
        index.write().map_err(|e| backend("write the index", &e))?;
        Ok(())
    }

    fn commit_index(&self, message: &str) -> Result<Oid, GitError> {
        let signature = self.signature()?;
        let mut index = self
            .repo
            .index()
            .map_err(|e| backend("read the index", &e))?;
        let tree_oid = index
            .write_tree()
            .map_err(|e| backend("write the tree", &e))?;
        let tree = self
            .repo
            .find_tree(tree_oid)
            .map_err(|e| backend("read the tree", &e))?;

        let parents: Vec<git2::Commit<'_>> = match self.head_commit()? {
            Some(oid) => vec![
                self.repo
                    .find_commit(self.raw_oid(oid)?)
                    .map_err(|e| backend("read HEAD", &e))?,
            ],
            None => Vec::new(),
        };
        let parent_refs: Vec<_> = parents.iter().collect();

        self.repo
            .commit(
                Some("HEAD"),
                &signature,
                &signature,
                message,
                &tree,
                &parent_refs,
            )
            .map(to_oid)
            .map_err(|e| backend("create the commit", &e))
    }

    fn commit_attachment(&self, message: &str) -> Result<Oid, GitError> {
        let index_path = self.repo.path().join("index");
        let lock_path = self.repo.path().join("index.lock");
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock_path)
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    GitError::RepositoryBusy
                } else {
                    attachment_io("lock the attachment index", e)
                }
            })?;
        let mut index_lock = AttachmentIndexLock {
            path: lock_path,
            file,
            published: false,
        };
        // Lock HEAD and its destination as well: an external commit or checkout
        // must not change the baseline between index validation and publication.
        let mut transaction = self
            .repo
            .transaction()
            .map_err(|e| backend("begin attachment publication", &e))?;
        transaction
            .lock_ref("HEAD")
            .map_err(|e| backend("lock attachment HEAD", &e))?;
        let head = self
            .repo
            .find_reference("HEAD")
            .map_err(|e| backend("read attachment HEAD", &e))?;
        let destination = head
            .symbolic_target()
            .map_err(|e| backend("read attachment branch", &e))?
            .unwrap_or("HEAD");
        if destination != "HEAD" {
            transaction
                .lock_ref(destination)
                .map_err(|e| backend("lock attachment branch", &e))?;
        }
        if !self.is_normal_state() {
            return Err(GitError::RepositoryBusy);
        }
        // Force a fresh read: this Repository may have cached its index before
        // the questionnaire, while another process staged files in the meantime.
        let mut index = self
            .repo
            .index()
            .map_err(|e| backend("read attachment index", &e))?;
        index
            .read(true)
            .map_err(|e| backend("refresh attachment index", &e))?;
        let parent = self
            .head_commit()?
            .map(|oid| self.raw_oid(oid))
            .transpose()?
            .map(|oid| self.repo.find_commit(oid))
            .transpose()
            .map_err(|e| backend("read attachment parent", &e))?;
        let baseline = parent
            .as_ref()
            .map(|commit| commit.tree())
            .transpose()
            .map_err(|e| backend("read attachment baseline", &e))?;
        if index.has_conflicts()
            || self
                .repo
                .diff_tree_to_index(baseline.as_ref(), Some(&index), None)
                .map_err(|e| backend("validate attachment index", &e))?
                .deltas()
                .len()
                != 0
        {
            return Err(GitError::DirtyIndex);
        }

        // Build independently of the user's index, including non-renderable
        // HEAD entries (submodules and non-UTF-8 paths) without flattening them.
        let temporary = tempfile::tempdir_in(self.repo.path())
            .map_err(|e| attachment_io("prepare the isolated attachment index", e))?;
        let mut isolated = git2::Index::open_ext(
            &temporary.path().join("index"),
            to_object_format(self.object_format()),
        )
        .map_err(|e| backend("open the isolated attachment index", &e))?;
        if let Some(baseline) = &baseline {
            isolated
                .read_tree(baseline)
                .map_err(|e| backend("seed the attachment tree", &e))?;
        }
        // Preserve stat data and user index flags (assume-unchanged and
        // skip-worktree) without letting the original index supply tree content.
        let baseline_entries: HashMap<_, _> = isolated
            .iter()
            .map(|entry| (entry.path.clone(), (entry.id, entry.mode)))
            .collect();
        for original in index.iter() {
            if baseline_entries.get(&original.path) == Some(&(original.id, original.mode)) {
                isolated
                    .add(&original)
                    .map_err(|e| backend("preserve attachment index metadata", &e))?;
            }
        }
        let config_path = Path::new(".config/git.tpl.toml");
        let content = std::fs::read(self.workdir()?.join(config_path))
            .map_err(|e| attachment_io("read the attachment configuration", e))?;
        let blob = self
            .repo
            .blob(&content)
            .map_err(|e| backend("write the attachment configuration", &e))?;
        isolated
            .add(&git2::IndexEntry {
                ctime: git2::IndexTime::new(0, 0),
                mtime: git2::IndexTime::new(0, 0),
                dev: 0,
                ino: 0,
                mode: 0o100644,
                uid: 0,
                gid: 0,
                file_size: content.len() as u32,
                id: blob,
                flags: 0,
                flags_extended: 0,
                path: b".config/git.tpl.toml".to_vec(),
            })
            .map_err(|e| backend("record the attachment configuration", &e))?;
        let tree = isolated
            .write_tree_to(&self.repo)
            .map_err(|e| backend("write the attachment tree", &e))?;
        let parents: Vec<_> = parent
            .as_ref()
            .map(|p| to_oid(p.id()))
            .into_iter()
            .collect();
        let commit = self.create_commit(to_oid(tree), &parents, message)?;
        isolated
            .write()
            .map_err(|e| backend("serialize the attachment index", &e))?;
        let bytes = std::fs::read(temporary.path().join("index"))
            .map_err(|e| attachment_io("read the isolated attachment index", e))?;
        index_lock
            .file
            .write_all(&bytes)
            .map_err(|e| attachment_io("prepare the attachment index", e))?;
        transaction
            .set_target(destination, self.raw_oid(commit)?, None, message)
            .map_err(|e| backend("prepare attachment publication", &e))?;
        transaction
            .commit()
            .map_err(|e| backend("publish the attachment commit", &e))?;
        std::fs::rename(&index_lock.path, index_path)
            .map_err(|e| attachment_io("publish the attachment index", e))?;
        // After rename another Git writer may already own index.lock; dropping
        // our guard must not remove that writer's newly created lock file.
        index_lock.published = true;
        Ok(commit)
    }

    fn abort_merge(&self) -> Result<(), GitError> {
        if self.repo.state() != git2::RepositoryState::Merge {
            return Err(GitError::NoMerge);
        }
        // Only explicit abort delegates recovery to Git (ADR-040). A hard
        // reset loses unrelated edits; cleanup on failure destroys recovery state.
        let output = std::process::Command::new("git")
            .arg("--git-dir")
            .arg(self.repo.path())
            .arg("--work-tree")
            .arg(self.repo.workdir().unwrap_or(self.repo.path()))
            .args(["merge", "--abort"])
            .output()
            .map_err(|e| GitError::AbortFailed {
                reason: e.to_string(),
            })?;
        if !output.status.success() {
            return Err(GitError::AbortFailed {
                reason: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            });
        }
        Ok(())
    }

    fn set_config_str(&self, key: &str, value: &str) -> Result<(), GitError> {
        let mut config = self
            .repo
            .config()
            .map_err(|e| backend("read the Git configuration", &e))?;
        config
            .set_str(key, value)
            .map_err(|e| backend("write a configuration value", &e))
    }

    fn set_config_bool(&self, key: &str, value: bool) -> Result<(), GitError> {
        let mut config = self
            .repo
            .config()
            .map_err(|e| backend("read the Git configuration", &e))?;
        config
            .set_bool(key, value)
            .map_err(|e| backend("write a configuration value", &e))
    }
}

// --- helpers ---------------------------------------------------------------

fn to_oid(oid: git2::Oid) -> Oid {
    let bytes = oid.as_bytes();
    match oid.object_format() {
        git2::ObjectFormat::Sha256 => {
            Oid::from_sha256(bytes.try_into().expect("a SHA-256 oid is 32 bytes"))
        }
        _ => Oid::from_bytes(bytes.try_into().expect("a SHA-1 oid is 20 bytes")),
    }
}

fn to_object_format(format: ObjectFormat) -> git2::ObjectFormat {
    match format {
        ObjectFormat::Sha1 => git2::ObjectFormat::Sha1,
        ObjectFormat::Sha256 => git2::ObjectFormat::Sha256,
    }
}

fn from_object_format(format: git2::ObjectFormat) -> ObjectFormat {
    match format {
        git2::ObjectFormat::Sha256 => ObjectFormat::Sha256,
        _ => ObjectFormat::Sha1,
    }
}

fn to_filemode(mode: FileMode) -> git2::FileMode {
    match mode {
        FileMode::Blob => git2::FileMode::Blob,
        FileMode::BlobExecutable => git2::FileMode::BlobExecutable,
        FileMode::Link => git2::FileMode::Link,
        FileMode::Tree => git2::FileMode::Tree,
        FileMode::Commit => git2::FileMode::Commit,
    }
}

/// How a delta reads in our own vocabulary.
///
/// A copy is an addition: the path is new, and where its content came from is
/// not something the reader of a change list can act on.
/// A field-by-field copy of an index entry.
///
/// `git2::IndexEntry` is not `Clone`, and the merge preview needs a modifiable
/// copy of one side to stand in for a missing ancestor.
fn copy_entry(entry: &git2::IndexEntry) -> git2::IndexEntry {
    git2::IndexEntry {
        ctime: entry.ctime,
        mtime: entry.mtime,
        dev: entry.dev,
        ino: entry.ino,
        mode: entry.mode,
        uid: entry.uid,
        gid: entry.gid,
        file_size: entry.file_size,
        id: entry.id,
        flags: entry.flags,
        flags_extended: entry.flags_extended,
        path: entry.path.clone(),
    }
}

fn change_kind(status: Delta) -> ChangeKind {
    match status {
        Delta::Added | Delta::Copied => ChangeKind::Added,
        Delta::Deleted => ChangeKind::Deleted,
        _ => ChangeKind::Modified,
    }
}

/// The path a delta is about, with `/` separators on every platform.
///
/// The new side first, so a rename is reported at its destination; the old side
/// is all a deletion has.
fn delta_path(delta: &git2::DiffDelta<'_>) -> String {
    delta
        .new_file()
        .path()
        .or_else(|| delta.old_file().path())
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default()
}

fn backend(context: &str, error: &git2::Error) -> GitError {
    GitError::Backend {
        context: format!("could not {context}"),
        reason: error.message().to_string(),
    }
}

/// Whether `path` or one of its ancestors contains an entry named `name`.
///
/// Mirrors the upward search `open_ext` already performs for `.git`, so a
/// `.jj` one directory up is detected exactly where a `.git` one directory up
/// would have been. Plain `std::path` walking — no `git2` involved, and used
/// only to choose which [`GitError`] a failed [`LibGit2::discover`] reports.
fn has_ancestor(path: &Path, name: &str) -> bool {
    std::iter::successors(Some(path), |p| p.parent()).any(|dir| dir.join(name).exists())
}

/// How far a clone got before it failed.
///
/// Not progress reporting — attribution. See `LibGit2::clone_bare`.
#[derive(Clone, Copy)]
enum Stage {
    /// Writing the repository. Nothing has been sent anywhere yet.
    Creating,
    /// The repository exists; connecting to and negotiating with the remote.
    Connecting,
    /// Objects are arriving, so the remote answered.
    Receiving,
}

/// Turn a failure from a remote operation into something a user can act on.
///
/// libgit2's own message for a failed SSH handshake is "authentication required
/// but no callback set", which is both wrong and useless, so authentication is
/// separated first.
///
/// `destination` is the path being written, and is `Some` only when the caller
/// knows the wire already worked — see `Stage` in `clone_bare`. Given that, an
/// error whose class is not a transport one is the local write, and saying
/// "could not reach" would be a lie. It is deliberately *not* enough to look at
/// the class alone: libgit2 reports both a refused connection and a full disk
/// as `ErrorClass::Os`, which is how a full `$TMPDIR` came to be reported as an
/// unreachable remote in the first place.
fn translate_remote(url: &str, destination: Option<&Path>, error: &git2::Error) -> GitError {
    if is_auth(error) {
        return GitError::Authentication {
            url: url.to_string(),
            methods: describe_attempted_methods(url),
        };
    }

    // The classes that can only come from a transport. `Callback` belongs here
    // because our only callbacks are the credential ones.
    let on_the_wire = matches!(
        error.class(),
        ErrorClass::Net
            | ErrorClass::Http
            | ErrorClass::Ssh
            | ErrorClass::Ssl
            | ErrorClass::Callback
    );

    match destination {
        Some(path) if !on_the_wire => GitError::Clone {
            url: url.to_string(),
            path: path.to_path_buf(),
            reason: error.message().to_string(),
        },
        _ => GitError::Network {
            url: url.to_string(),
            reason: error.message().to_string(),
        },
    }
}

/// Whether a failure was the remote refusing us rather than anything else.
///
/// The message sniff is load-bearing, not belt-and-braces: when
/// `credential_callbacks` exhausts its options it returns a `from_str` error,
/// which carries `ErrorCode::Generic` and would otherwise be misread.
fn is_auth(error: &git2::Error) -> bool {
    let message = error.message().to_lowercase();
    matches!(error.code(), ErrorCode::Auth)
        || message.contains("authentication")
        || message.contains("credentials")
        || message.contains("permission denied")
        || message.contains("access denied")
        || message.contains("401")
        || message.contains("403")
}

fn describe_attempted_methods(url: &str) -> String {
    if url.starts_with("http") {
        "a credential helper, then the URL's own credentials".to_string()
    } else {
        "the SSH agent, then the default key paths (~/.ssh/id_ed25519, ~/.ssh/id_rsa)".to_string()
    }
}

/// Credentials for fetch and push.
///
/// Tried in order of least to most surprising: the agent first, because a key
/// held there needs no passphrase prompt; then default key paths; then a
/// credential helper for HTTPS. libgit2 calls this repeatedly, once per method
/// it is willing to try, so state is kept to avoid offering the same failing
/// method forever.
fn credential_callbacks<'a>(url: &str) -> RemoteCallbacks<'a> {
    let mut callbacks = RemoteCallbacks::new();
    let url = url.to_string();
    let mut tried_agent = false;
    let mut tried_default = false;

    callbacks.credentials(move |_url, username, allowed| {
        let username = username.unwrap_or("git");

        if allowed.contains(CredentialType::SSH_KEY) {
            if !tried_agent {
                tried_agent = true;
                // Honours SSH_AUTH_SOCK, which is what makes a
                // passphrase-protected key work without a prompt.
                if let Ok(cred) = Cred::ssh_key_from_agent(username) {
                    return Ok(cred);
                }
            }
            if !tried_default {
                tried_default = true;
                if let Some(home) = std::env::var_os("HOME") {
                    let home = PathBuf::from(home);
                    for name in ["id_ed25519", "id_rsa", "id_ecdsa"] {
                        let key = home.join(".ssh").join(name);
                        if key.exists()
                            && let Ok(cred) = Cred::ssh_key(username, None, &key, None)
                        {
                            return Ok(cred);
                        }
                    }
                }
            }
        }

        if allowed.contains(CredentialType::USERNAME) {
            return Cred::username(username);
        }

        if allowed.contains(CredentialType::DEFAULT) {
            return Cred::default();
        }

        // The credential helper. Last because it may prompt.
        if allowed.contains(CredentialType::USER_PASS_PLAINTEXT)
            && let Ok(config) = git2::Config::open_default()
            && let Ok(cred) = Cred::credential_helper(&config, &url, Some(username))
        {
            return Ok(cred);
        }

        Err(git2::Error::from_str(
            "no usable credentials: tried the SSH agent, the default key paths and the credential helper",
        ))
    });

    callbacks
}

/// Walk a directory, collecting the files Git would track — or, with `stack`
/// `None`, every file, unconditionally.
///
/// `stack` holds the ignore rules in force *above* `dir`; this call adds
/// `dir`'s own `.gitignore` before looking at anything inside it. `None` is
/// for `tree_from_directory`, which reads a snapshot's own directory and must
/// not let a project's `.gitignore` govern it — there is no stack to extend,
/// so nothing is ever reported as ignored either.
fn collect_workdir(
    root: &Path,
    dir: &Path,
    stack: Option<&IgnoreStack>,
    tracked: &BTreeSet<PathBuf>,
    excluded_parent: bool,
    out: &mut Vec<(String, PathBuf, FileMode)>,
    ignored: &mut Vec<String>,
) -> Result<(), GitError> {
    let entered = stack.map(|stack| stack.entering(dir));
    let stack = entered.as_ref();

    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| GitError::Backend {
            context: format!("read `{}`", dir.display()),
            reason: e.to_string(),
        })?
        .filter_map(Result::ok)
        .collect();
    // `read_dir` order varies by filesystem; sorting keeps `--dirty` renders
    // deterministic for the same working tree.
    entries.sort_by_key(std::fs::DirEntry::file_name);

    for entry in entries {
        let path = entry.path();
        let name = entry.file_name();

        if name == ".git" {
            continue;
        }

        // Stat before asking. A rule written `build/` applies to directories
        // only, and answering without knowing which this is would either keep
        // an ignored directory or drop a file that merely shares its name.
        let file_type = entry.file_type().map_err(|e| GitError::Backend {
            context: format!("stat `{}`", path.display()),
            reason: e.to_string(),
        })?;

        let relative = path.strip_prefix(root).unwrap_or(&path);
        // Honour .gitignore, so a `--dirty` render matches what `git add -A`
        // would have staged rather than including build output.
        //
        // Recorded, not just skipped. The stack spans per-directory
        // `.gitignore`, `.git/info/exclude` *and* `core.excludesFile`, so a
        // global rule set years ago on an unrelated project can silently
        // remove a file the author can see on disk. In a render there is no
        // `git status` to consult, and an unexplained absence is the hardest
        // kind of bug to find.
        //
        // Descend ignored directories only for tracked descendants. Carry the
        // exclusion down so nested negations cannot resurrect untracked files.
        let excluded = excluded_parent
            || stack.is_some_and(|stack| stack.is_ignored(&path, file_type.is_dir()));
        if excluded && !tracked.contains(&path) {
            ignored.push(relative.to_string_lossy().replace('\\', "/"));
            continue;
        }

        if file_type.is_dir() {
            collect_workdir(root, &path, stack, tracked, excluded, out, ignored)?;
        } else if file_type.is_file() || file_type.is_symlink() {
            let relative_str = relative.to_string_lossy().replace('\\', "/");
            let mode = if file_type.is_symlink() {
                FileMode::Link
            } else if is_executable(&path) {
                FileMode::BlobExecutable
            } else {
                FileMode::Blob
            };
            out.push((relative_str, path.clone(), mode));
        }
    }

    Ok(())
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|m| m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(_path: &Path) -> bool {
    // Windows has no executable bit. Reporting `false` matches what Git records
    // for a file created there, so a tree built on Windows and one built on
    // Linux from the same source agree.
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch() -> (tempfile::TempDir, LibGit2) {
        let dir = tempfile::tempdir().unwrap();
        let repo = LibGit2::init(dir.path()).unwrap();
        // libgit2 refuses to build a signature without an identity, and a
        // developer machine may have none.
        repo.set_config_str("user.name", "Test").unwrap();
        repo.set_config_str("user.email", "test@example.invalid")
            .unwrap();
        (dir, repo)
    }

    #[test]
    fn a_fresh_repository_is_empty_and_has_no_head() {
        let (_dir, repo) = scratch();
        assert!(repo.is_empty().unwrap());
        assert_eq!(repo.head_commit().unwrap(), None);
    }

    #[test]
    fn a_tree_can_be_built_and_read_back() {
        let (_dir, repo) = scratch();

        let blob = repo.write_blob(b"hello\n").unwrap();
        let nested = repo.write_blob(b"nested\n").unwrap();
        let tree = repo
            .build_tree(&[
                TreeEntry {
                    path: "README.md".into(),
                    oid: blob,
                    mode: FileMode::Blob,
                },
                TreeEntry {
                    path: "src/lib.rs".into(),
                    oid: nested,
                    mode: FileMode::Blob,
                },
            ])
            .unwrap();

        let entries = repo.list_tree(tree).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].path, "README.md");
        assert_eq!(entries[1].path, "src/lib.rs");
        assert_eq!(repo.read_blob(entries[0].oid).unwrap(), b"hello\n");
    }

    /// Rendering must produce the same tree for the same inputs, so listing
    /// must not depend on Git's directory-suffix sort order.
    #[test]
    fn tree_listings_come_back_in_plain_path_order() {
        let (_dir, repo) = scratch();
        let blob = repo.write_blob(b"x").unwrap();

        let entries: Vec<_> = ["src/a.rs", "src-gen/b.rs", "README.md", "src/z/c.rs"]
            .iter()
            .map(|p| TreeEntry {
                path: (*p).to_string(),
                oid: blob,
                mode: FileMode::Blob,
            })
            .collect();

        let tree = repo.build_tree(&entries).unwrap();
        let listed: Vec<_> = repo
            .list_tree(tree)
            .unwrap()
            .into_iter()
            .map(|e| e.path)
            .collect();

        let mut expected: Vec<_> = entries.iter().map(|e| e.path.clone()).collect();
        expected.sort();
        assert_eq!(listed, expected);
    }

    #[test]
    fn an_empty_tree_is_buildable() {
        let (_dir, repo) = scratch();
        let tree = repo.build_tree(&[]).unwrap();
        assert!(repo.list_tree(tree).unwrap().is_empty());
    }

    /// #116. `tree_from_directory` builds a tree from a directory's own
    /// contents, with no `IgnoreStack` in the loop at all — unlike
    /// `tree_from_workdir`, it must not care what the repository's
    /// `.gitignore` says about a path inside that directory.
    #[test]
    fn tree_from_directory_ignores_no_files_regardless_of_gitignore() {
        let (dir, repo) = scratch();
        // A rule that would drop `MANIFEST` from `tree_from_workdir`, proving
        // `tree_from_directory` never consults it.
        std::fs::write(dir.path().join(".gitignore"), "MANIFEST\n").unwrap();
        let snapshot = dir.path().join("snapshot");
        std::fs::create_dir(&snapshot).unwrap();
        std::fs::write(snapshot.join("MANIFEST"), "# git-tpl snapshot 1\n").unwrap();

        let tree = repo.tree_from_directory(&snapshot).unwrap();
        let entries = repo.list_tree(tree).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, "MANIFEST");
    }

    #[test]
    fn the_executable_bit_survives_a_tree_round_trip() {
        let (_dir, repo) = scratch();
        let blob = repo.write_blob(b"#!/bin/sh\n").unwrap();
        let tree = repo
            .build_tree(&[TreeEntry {
                path: "script.sh".into(),
                oid: blob,
                mode: FileMode::BlobExecutable,
            }])
            .unwrap();

        let entries = repo.list_tree(tree).unwrap();
        assert_eq!(entries[0].mode, FileMode::BlobExecutable);
    }

    #[test]
    fn creating_a_commit_does_not_move_any_ref() {
        let (_dir, repo) = scratch();
        let tree = repo.build_tree(&[]).unwrap();

        let commit = repo.create_commit(tree, &[], "test").unwrap();

        assert_eq!(
            repo.head_commit().unwrap(),
            None,
            "HEAD must not have moved"
        );
        assert_eq!(repo.commit(commit).unwrap().tree, tree);
    }

    #[test]
    fn diffing_trees_reports_adds_modifications_and_deletions() {
        let (_dir, repo) = scratch();
        let a = repo.write_blob(b"a\n").unwrap();
        let b = repo.write_blob(b"b\n").unwrap();

        let old = repo
            .build_tree(&[
                TreeEntry {
                    path: "keep".into(),
                    oid: a,
                    mode: FileMode::Blob,
                },
                TreeEntry {
                    path: "gone".into(),
                    oid: a,
                    mode: FileMode::Blob,
                },
                TreeEntry {
                    path: "change".into(),
                    oid: a,
                    mode: FileMode::Blob,
                },
            ])
            .unwrap();
        let new = repo
            .build_tree(&[
                TreeEntry {
                    path: "keep".into(),
                    oid: a,
                    mode: FileMode::Blob,
                },
                TreeEntry {
                    path: "change".into(),
                    oid: b,
                    mode: FileMode::Blob,
                },
                TreeEntry {
                    path: "fresh".into(),
                    oid: b,
                    mode: FileMode::Blob,
                },
            ])
            .unwrap();

        let changes = repo.diff_trees(Some(old), new, &[]).unwrap();
        let described: Vec<_> = changes.iter().map(|c| (c.kind, c.path.as_str())).collect();

        assert_eq!(
            described,
            [
                (ChangeKind::Modified, "change"),
                (ChangeKind::Added, "fresh"),
                (ChangeKind::Deleted, "gone"),
            ]
        );

        // The same diff, narrowed. A pathspec that matches one file must leave
        // the other two out rather than merely un-highlighted.
        let narrowed = repo
            .diff_trees(Some(old), new, &["fresh".to_string()])
            .unwrap();
        assert_eq!(narrowed.len(), 1, "{narrowed:?}");
        assert_eq!(narrowed[0].path, "fresh");
    }

    #[test]
    fn a_diff_stat_counts_the_lines_of_each_change() {
        let (_dir, repo) = scratch();
        let one = repo.write_blob(b"a\nb\n").unwrap();
        let two = repo.write_blob(b"a\nB\nc\n").unwrap();

        let old = repo
            .build_tree(&[TreeEntry {
                path: "f".into(),
                oid: one,
                mode: FileMode::Blob,
            }])
            .unwrap();
        let new = repo
            .build_tree(&[TreeEntry {
                path: "f".into(),
                oid: two,
                mode: FileMode::Blob,
            }])
            .unwrap();

        let stats = repo.diff_stat(Some(old), new, &[]).unwrap();

        assert_eq!(stats.len(), 1, "{stats:?}");
        assert_eq!(stats[0].path, "f");
        assert_eq!(stats[0].kind, ChangeKind::Modified);
        // `b` became `B` and `c` appeared: two lines in, one out.
        assert_eq!((stats[0].insertions, stats[0].deletions), (2, 1));
        assert!(!stats[0].binary);
    }

    /// A binary file has no lines to count, and saying so is the point: two
    /// zeroes would read as "nothing changed" for a replaced image.
    #[test]
    fn a_binary_change_is_reported_without_counts() {
        let (_dir, repo) = scratch();
        let blob = repo
            .write_blob(b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0d")
            .unwrap();

        let empty = repo.build_tree(&[]).unwrap();
        let new = repo
            .build_tree(&[TreeEntry {
                path: "logo.png".into(),
                oid: blob,
                mode: FileMode::Blob,
            }])
            .unwrap();

        let stats = repo.diff_stat(Some(empty), new, &[]).unwrap();

        assert_eq!(stats.len(), 1, "{stats:?}");
        assert!(stats[0].binary, "{stats:?}");
        assert_eq!((stats[0].insertions, stats[0].deletions), (0, 0));
    }

    /// A commit whose tree holds exactly these files.
    fn commit_files(repo: &LibGit2, parents: &[Oid], files: &[(&str, &str)]) -> Oid {
        let entries: Vec<TreeEntry> = files
            .iter()
            .map(|(path, content)| TreeEntry {
                path: (*path).to_string(),
                oid: repo.write_blob(content.as_bytes()).unwrap(),
                mode: FileMode::Blob,
            })
            .collect();
        let tree = repo.build_tree(&entries).unwrap();
        repo.create_commit(tree, parents, "test").unwrap()
    }

    /// The bug this whole preview exists for: a file only one side has is not a
    /// deletion, because the merge base has it too.
    #[test]
    fn a_merge_preview_keeps_files_only_one_side_has() {
        let (_dir, repo) = scratch();

        let base = commit_files(&repo, &[], &[("shared", "one\n")]);
        let ours = commit_files(
            &repo,
            &[base],
            &[("shared", "one\n"), ("mine.md", "notes\n")],
        );
        let theirs = commit_files(&repo, &[base], &[("shared", "two\n")]);

        let preview = repo.merge_preview(ours, theirs).unwrap();

        assert!(preview.conflicts.is_empty(), "{preview:?}");
        let changes = repo
            .diff_trees(Some(repo.commit(ours).unwrap().tree), preview.tree, &[])
            .unwrap();
        let described: Vec<_> = changes.iter().map(|c| (c.kind, c.path.as_str())).collect();
        assert_eq!(
            described,
            [(ChangeKind::Modified, "shared")],
            "only the template's own change should show"
        );
    }

    /// Markers rather than a resolution: the preview shows what a merge would
    /// leave in the worktree, and `git merge-tree --write-tree` does the same.
    #[test]
    fn a_conflicting_merge_preview_writes_markers_and_names_the_path() {
        let (_dir, repo) = scratch();

        let base = commit_files(&repo, &[], &[("f", "base\n")]);
        let ours = commit_files(&repo, &[base], &[("f", "mine\n")]);
        let theirs = commit_files(&repo, &[base], &[("f", "theirs\n")]);

        let preview = repo.merge_preview(ours, theirs).unwrap();

        assert_eq!(preview.conflicts, ["f"]);
        let entries = repo.list_tree(preview.tree).unwrap();
        let content = String::from_utf8(repo.read_blob(entries[0].oid).unwrap()).unwrap();
        assert!(content.contains("<<<<<<<"), "{content}");
        assert!(content.contains("mine"), "{content}");
        assert!(content.contains("theirs"), "{content}");
    }

    /// One side deleted what the other changed. Git keeps the surviving
    /// content and leaves the decision to the user; so must the preview, and it
    /// must still produce a writable tree.
    #[test]
    fn a_delete_modify_conflict_keeps_the_surviving_content() {
        let (_dir, repo) = scratch();

        let base = commit_files(&repo, &[], &[("f", "base\n"), ("other", "x\n")]);
        let ours = commit_files(&repo, &[base], &[("f", "mine\n"), ("other", "x\n")]);
        let theirs = commit_files(&repo, &[base], &[("other", "x\n")]);

        let preview = repo.merge_preview(ours, theirs).unwrap();

        assert_eq!(preview.conflicts, ["f"]);
        let entries = repo.list_tree(preview.tree).unwrap();
        let f = entries.iter().find(|e| e.path == "f").expect("f is kept");
        assert_eq!(repo.read_blob(f.oid).unwrap(), b"mine\n");
    }

    #[test]
    fn a_merge_preview_moves_nothing() {
        let (_dir, repo) = scratch();

        let base = commit_files(&repo, &[], &[("f", "base\n")]);
        repo.set_ref("refs/heads/main", base, "test").unwrap();
        let ours = commit_files(&repo, &[base], &[("f", "mine\n")]);
        let theirs = commit_files(&repo, &[base], &[("f", "theirs\n")]);

        repo.merge_preview(ours, theirs).unwrap();

        assert_eq!(repo.resolve_ref("refs/heads/main").unwrap(), Some(base));
        assert!(
            !repo.repo.index().unwrap().has_conflicts(),
            "the repository index must be untouched"
        );
    }

    #[test]
    fn a_ref_can_be_set_and_resolved() {
        let (_dir, repo) = scratch();
        let tree = repo.build_tree(&[]).unwrap();
        let commit = repo.create_commit(tree, &[], "test").unwrap();

        repo.set_ref("refs/tpl/demo", commit, "test").unwrap();

        assert_eq!(repo.resolve_ref("refs/tpl/demo").unwrap(), Some(commit));
        assert_eq!(repo.resolve_ref("refs/tpl/absent").unwrap(), None);
    }

    #[test]
    fn expected_absence_is_locked_against_another_real_backend() {
        let (_dir, repo) = scratch();
        let other = LibGit2::discover(repo.repo.path()).unwrap();
        let target = commit_files(&repo, &[], &[("f", "content")]);
        let mut transaction = repo.repo.transaction().unwrap();
        transaction.lock_ref("refs/tpl/new").unwrap();
        assert!(
            other
                .compare_and_set_ref("refs/tpl/new", None, target, "competing writer")
                .is_err()
        );
        assert_eq!(repo.resolve_ref("refs/tpl/new").unwrap(), None);
        drop(transaction);
        other
            .compare_and_set_ref("refs/tpl/new", None, target, "first writer")
            .unwrap();
        assert!(matches!(
            repo.compare_and_set_ref("refs/tpl/new", None, target, "stale writer"),
            Err(GitError::StaleRef {
                expected: None,
                actual: Some(_),
                ..
            })
        ));
    }

    #[test]
    fn ambiguous_commit_object_prefixes_never_fall_back_to_a_branch() {
        let (_dir, repo) = scratch();
        let tree = repo.build_tree(&[]).unwrap();
        let mut seen = HashMap::new();
        // Birthday search hashes candidates in memory, writing only the two
        // colliding real commits so the fixture stays small and deterministic.
        for number in 0..1_000_000 {
            let bytes = format!(
                "tree {tree}\nauthor Test <test@example.invalid> 0 +0000\ncommitter Test <test@example.invalid> 0 +0000\n\ncandidate {number}\n"
            );
            let oid = git2::Oid::hash_object(ObjectType::Commit, bytes.as_bytes()).unwrap();
            let prefix = to_oid(oid).to_hex()[..7].to_string();
            if let Some(previous) = seen.insert(prefix.clone(), bytes.clone()) {
                let odb = repo.repo.odb().unwrap();
                odb.write(ObjectType::Commit, previous.as_bytes()).unwrap();
                odb.write(ObjectType::Commit, bytes.as_bytes()).unwrap();
                repo.set_ref(
                    &format!("refs/heads/{prefix}"),
                    to_oid(oid),
                    "ambiguous branch",
                )
                .unwrap();
                assert!(matches!(
                    repo.resolve_pin(&prefix, "fixture"),
                    Err(GitError::NoSuchRevision { .. })
                ));
                return;
            }
        }
        panic!("deterministic fixture did not find a seven-character collision");
    }

    #[test]
    fn a_configuration_value_reads_through_gits_own_precedence() {
        let (_dir, repo) = scratch();
        repo.set_config_str("tpl.remote", "upstream").unwrap();
        repo.set_config_bool("tpl.autoPush", true).unwrap();

        assert_eq!(
            repo.config_string("tpl.remote").unwrap().as_deref(),
            Some("upstream")
        );
        assert_eq!(repo.config_bool("tpl.autoPush").unwrap(), Some(true));
        assert_eq!(repo.config_string("tpl.absent").unwrap(), None);
    }

    /// A refused connection and a full disk are both `ErrorClass::Os`, so the
    /// class alone cannot decide. What decides is whether the caller knows the
    /// remote already answered — and when it did, an `Os` error is the local
    /// write, not unreachability. This is the misclassification that reported a
    /// full `$TMPDIR` as `tpl::git::network`.
    #[test]
    fn a_local_failure_after_the_remote_answered_is_a_clone_failure() {
        let error = git2::Error::new(
            ErrorCode::GenericError,
            ErrorClass::Os,
            "failed to initialize repository with template 'info/exclude': Disk quota exceeded",
        );

        let error = translate_remote(
            "https://host.invalid/t.git",
            Some(Path::new("/tmp/x")),
            &error,
        );

        std::assert_matches!(
            &error,
            GitError::Clone { path, reason, .. }
                if path == Path::new("/tmp/x") && reason.contains("Disk quota exceeded"),
            "{error:?}"
        );
    }

    /// The converse: a transport class stays a network failure even once the
    /// remote has answered, because a connection can drop mid-transfer.
    #[test]
    fn a_transport_failure_after_the_remote_answered_is_still_a_network_failure() {
        let error = git2::Error::new(ErrorCode::GenericError, ErrorClass::Net, "connection reset");

        let error = translate_remote(
            "https://host.invalid/t.git",
            Some(Path::new("/tmp/x")),
            &error,
        );

        std::assert_matches!(
            &error,
            GitError::Network { reason, .. } if reason == "connection reset",
            "{error:?}"
        );
    }

    /// Authentication is decided before anything else, and outranks having a
    /// destination to blame: no amount of disk space fixes a rejected key.
    #[test]
    fn a_rejected_credential_is_an_authentication_failure() {
        let error = git2::Error::new(ErrorCode::Auth, ErrorClass::Http, "401");

        let error = translate_remote(
            "https://host.invalid/t.git",
            Some(Path::new("/tmp/x")),
            &error,
        );

        std::assert_matches!(
            &error,
            GitError::Authentication { methods, .. } if methods.contains("credential helper"),
            "{error:?}"
        );
    }

    /// `credential_callbacks` gives up with `Error::from_str`, which carries
    /// `ErrorCode::Generic` and `ErrorClass::None`. Only the message identifies
    /// it, so the message sniff is load-bearing rather than belt-and-braces.
    #[test]
    fn a_callback_that_ran_out_of_credentials_is_recognised_by_its_message() {
        let error = git2::Error::from_str(
            "no usable credentials: tried the SSH agent, the default key paths and the credential helper",
        );
        assert!(is_auth(&error));

        let error = translate_remote("git@host.invalid:t.git", None, &error);

        std::assert_matches!(
            &error,
            GitError::Authentication { methods, .. } if methods.contains("SSH agent"),
            "{error:?}"
        );
    }
}
