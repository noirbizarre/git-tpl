//! Orchestration — one operation per command.
//!
//! Everything below this module is unaware that commands exist. These
//! functions compose resolution, evaluation, rendering and Git into the
//! operations the CLI exposes.

pub mod backport;
mod backport_trace;
pub mod compose;
pub mod extends;
pub mod hunks;
pub mod log;
mod once;
pub mod resolve;
mod switch;
pub mod testing;
pub mod unsubstitute;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use miette::Diagnostic;
use thiserror::Error;

use crate::config::{CONFIG_PATH, Config, ConfigError};
use crate::context::Context;
use crate::data::{
    AlwaysTrust, DataError, Decided, Decision, Loader, REMOTE_LIMIT_BYTES, RefuseRemote, TrustGate,
    declared_remotes,
};
use crate::eval::{DefaultsOnly, EvalError, Evaluation, Partials, Prompter};
use crate::git::cache::{Access, CacheError};
use crate::git::{
    AheadBehind, Change, FileMode, FileStat, GitBackend, GitError, MergeOutcome, Oid,
};
use crate::gitconfig::{Preferences, push_refspec, seed};
use crate::graph::{Graph, GraphError};
use crate::provenance::{ComposedRevision, Provenance, Recorded};
use crate::refs::{TemplateId, TemplateIdError};
use crate::render::{RenderError, Rendered, write_tree};
use crate::seed::SeedContext;
use crate::template::{MANIFEST_NAME, Value};
use crate::userconfig::UserConfig;

pub use resolve::{Request, ResolveError, Resolved};
pub use switch::{SwitchOutcome, switch};

pub use crate::migration::{self, Migration, MigrationError, Move};
pub use backport::{
    Backport, BackportError, BackportedFile, PlannedFile, PlannedHunk, Skipped, backport, backports,
};
pub use hunks::{Hunk, HunkSelection, Picker, Picking, Selection};
pub use unsubstitute::{Proposal, Unsubstitute, Unsubstituter, Unsubstitution, Verdict};

/// Errors from any operation.
#[derive(Debug, Error, Diagnostic)]
pub enum OpError {
    /// Ref metadata must never silently lose a permanently initialized entry.
    #[error("initialized one-shot file `{path}` is missing from rendered commit {revision}")]
    #[diagnostic(
        code(tpl::ops::once_missing),
        help(
            "restore the rendered ref from its intact history or fetch a valid copy before updating"
        )
    )]
    OnceMissing {
        /// The missing output path.
        path: String,
        /// The rendered commit carrying its capture record.
        revision: Oid,
    },
    /// A migration cannot rename user-owned baseline output.
    #[error("migration move touches initialized one-shot file `{path}`")]
    #[diagnostic(
        code(tpl::ops::once_move),
        help(
            "remove the move involving this initialized path; one-shot files keep their original output paths"
        )
    )]
    OnceMove {
        /// The protected path.
        path: String,
    },
    /// A raw payload could not be delivered to the caller.
    #[error("could not write to stdout")]
    #[diagnostic(
        code(tpl::ops::stdout_failed),
        help("reason: {reason}\ncheck the output destination or receiving process and retry")
    )]
    StdoutFailed {
        /// The write or flush failure.
        reason: String,
    },
    /// Source object storage or explicit offline policy failed.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Cache(#[from] CacheError),
    /// The applied template's source history cannot be determined.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Log(#[from] log::LogError),

    /// Native Git could not display a merge preview.
    #[error("could not display the diff with Git: {reason}")]
    #[diagnostic(
        code(tpl::ops::diff_display),
        help("ensure `git` is on PATH and check Git's diff and pager configuration")
    )]
    DiffDisplay {
        /// The operating-system error or Git exit status.
        reason: String,
    },

    /// The project configuration is missing or invalid.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Config(#[from] ConfigError),

    /// The user's own configuration is invalid.
    ///
    /// Separate from `Config` because the two files have different owners: this
    /// one is on the machine running the command, and no amount of editing the
    /// project will fix it.
    #[error(transparent)]
    #[diagnostic(transparent)]
    UserConfig(#[from] crate::userconfig::UserConfigError),

    /// The template could not be resolved.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Resolve(#[from] ResolveError),

    /// A pinned child template could not be rendered or would overwrite another file.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Compose(#[from] compose::ComposeError),

    /// The template's dependency graph is invalid.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Graph(#[from] GraphError),

    /// Evaluation failed.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Eval(#[from] EvalError),

    /// An `--answers-from` file could not be read.
    ///
    /// Separate from `InvalidArgument` because the flag itself was well formed:
    /// what failed was the file it named, and the diagnostic that says so
    /// already carries the path and the reason.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Answers(#[from] crate::answers::AnswersError),

    /// A data source was refused, or could not be confirmed.
    ///
    /// Separate from `Eval` because the trust gate runs before evaluation
    /// starts, so this failure has no question to attach itself to.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Data(#[from] DataError),

    /// Rendering failed.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Render(#[from] RenderError),

    /// A template failed its static checks.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Lint(#[from] crate::lint::LintError),

    /// The test runner could not run.
    ///
    /// Only failures that stop the run reach here. An unmet expectation is a
    /// [`testing::Failure`] carried in the report, not an error: twelve failing
    /// cases must all be reported, and an error would report one.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Test(#[from] testing::TestingError),

    /// A backport could not be produced.
    ///
    /// Always a refusal, never a wrong patch: a backport that guesses ships a
    /// broken template to every downstream project at once. See ADR-020.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Backport(#[from] BackportError),

    /// A Git operation failed.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Git(#[from] GitError),

    /// A migration could not be parsed or applied.
    ///
    /// Its own variant rather than folded into `Render` or `Git`: a migration
    /// is neither — it is discovered from a tree diff and applied to one, but
    /// the failure a user needs to act on is about the migration file itself.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Migration(#[from] MigrationError),

    /// The template id could not be determined.
    #[error(transparent)]
    #[diagnostic(transparent)]
    TemplateId(#[from] TemplateIdError),

    /// A `note_file` names nothing at the template revision.
    ///
    /// Fatal rather than silent, and it can be: the note is resolved before the
    /// ref is created and before the merge, so nothing has been written to the
    /// user's repository yet. Showing nothing instead would leave a template
    /// author with an `init` that succeeds and a note that never appears.
    #[error("`{path}` is not in the template at {revision_description}")]
    #[diagnostic(
        code(tpl::ops::missing_note_file),
        help(
            "`note_file` is relative to the template repository root, not to the \
             render root — a note beside the manifest is `NEXT-STEPS.md`, not \
             `template/NEXT-STEPS.md`. `git tpl lint` reports this without a \
             repository."
        )
    )]
    MissingNoteFile {
        /// The path, as it resolved.
        path: String,
        /// The revision it was looked for at, as `reference (revision)`.
        //
        // `*_description`, not `revision`: the naming rule reserves `revision`
        // for an `Oid`, and this is the printable pair `describe_revision`
        // produces.
        revision_description: String,
    },

    /// A `note_file` is not valid UTF-8.
    ///
    /// Refused rather than decoded lossily, for the same reason a binary
    /// partial is: replacement characters would look like something was shown.
    #[error("`{path}` is not valid UTF-8")]
    #[diagnostic(
        code(tpl::ops::note_file_not_utf8),
        help("a note is text; this path names a binary file")
    )]
    NoteFileNotUtf8 {
        /// The path, as it resolved.
        path: String,
    },

    /// A migration file's own content is not valid UTF-8.
    #[error("`{path}` is not valid UTF-8")]
    #[diagnostic(
        code(tpl::ops::migration_file_not_utf8),
        help("a migration file is TOML text; this path names a binary file")
    )]
    MigrationFileNotUtf8 {
        /// The migration file's path.
        path: String,
    },

    /// Migration discovery needs a template revision no longer in the clone.
    #[error("cannot check migrations: template commit {revision} is unavailable in `{origin}`")]
    #[diagnostic(
        code(tpl::ops::missing_template_revision),
        help(
            "the current template contains migration files, but the previous template tree is needed to tell \
             which are new. Restore commit {revision} under a fetchable branch or tag in `{origin}`, then retry \
             `git tpl update`"
        )
    )]
    MissingTemplateRevision {
        /// The commit recorded in the previous rendered ref's provenance.
        revision: Oid,
        /// The source repository used by this update.
        origin: String,
    },

    /// A migration's `message_file` names nothing at the template revision.
    ///
    /// Fatal rather than silent, for the same reason `MissingNoteFile` is:
    /// discovered and resolved before the ref moves, so nothing has been
    /// committed yet.
    #[error("`{path}` is not in the template at {revision_description}")]
    #[diagnostic(
        code(tpl::ops::missing_migration_message_file),
        help(
            "`message_file` in a migration is relative to the template repository \
             root, not to the render root. `git tpl lint` reports this without a \
             repository."
        )
    )]
    MissingMigrationMessageFile {
        /// The migration file that declared it.
        migration: String,
        /// The `message_file` path, as it resolved.
        path: String,
        /// The revision it was looked for at, as `reference (revision)`.
        revision_description: String,
    },

    /// A migration's `message_file` is not valid UTF-8.
    #[error("`{path}` is not valid UTF-8")]
    #[diagnostic(
        code(tpl::ops::migration_message_file_not_utf8),
        help("a message is text; this path names a binary file")
    )]
    MigrationMessageFileNotUtf8 {
        /// The migration file that declared it.
        migration: String,
        /// The `message_file` path, as it resolved.
        path: String,
    },

    /// `init` was run on a project that already has a template.
    #[error("this repository already has a template attached")]
    #[diagnostic(
        code(tpl::ops::already_initialised),
        help(
            "`{CONFIG_PATH}` already exists. Run `git tpl update` to re-render, \
             or edit the answers there and update."
        )
    )]
    AlreadyInitialised,

    /// A new template must not replace any existing filesystem entry.
    #[error("`{}` already exists", path.display())]
    #[diagnostic(
        code(tpl::ops::manifest_exists),
        help("edit the existing manifest, or run `git tpl new` in another directory")
    )]
    ManifestExists {
        /// The manifest path that was not overwritten.
        path: PathBuf,
    },

    /// The directory basename cannot supply a lossless TOML string.
    #[error("could not infer a template name from `{}`", path.display())]
    #[diagnostic(
        code(tpl::ops::template_name_unavailable),
        help(
            "run `git tpl new` in a directory with a UTF-8 basename, rather than a filesystem root"
        )
    )]
    TemplateNameUnavailable {
        /// The directory whose basename could not be used.
        path: PathBuf,
    },

    /// A command-line argument was not usable.
    ///
    /// Its own variant rather than a `GitError`: a malformed `--answer` has
    /// nothing to do with Git, and dressing it as one sends the reader looking
    /// in the wrong place.
    #[error("{message}")]
    #[diagnostic(code(tpl::ops::invalid_argument))]
    InvalidArgument {
        /// What was wrong.
        message: String,
    },

    /// The destination `init` was pointed at does not exist.
    ///
    /// Its own variant rather than `InvalidArgument`: the argument was well
    /// formed, and the fix — `--create`, or create the directory yourself — is
    /// worth naming rather than folded into a generic message.
    #[error("`{}` does not exist", path.display())]
    #[diagnostic(
        code(tpl::ops::no_such_directory),
        help("create it first, or pass --create to create it and the repository")
    )]
    NoSuchDirectory {
        /// The destination that was asked for.
        path: PathBuf,
    },

    /// The rendered ref does not exist.
    #[error("`{ref_name}` does not exist")]
    #[diagnostic(
        code(tpl::ops::no_rendered_ref),
        help(
            "in a fresh clone, restore the original rendered ref before `git tpl update`; see https://noirbizarre.github.io/git-tpl/commands/fetch/#restoring-an-absent-local-ref"
        )
    )]
    NoRenderedRef {
        /// The ref that was looked for.
        ref_name: String,
    },

    /// The path is not in the rendering.
    ///
    /// Both fields are carried because the two things the reader does not
    /// already know are which path was looked for *after normalisation* and
    /// which ref was read.
    #[error("`{path}` is not in `{ref_name}`")]
    #[diagnostic(
        code(tpl::ops::no_such_path),
        help("run `git tpl show .` to list what the template renders")
    )]
    NoSuchPath {
        /// The path that was looked for.
        path: String,
        /// The ref it was looked for in.
        ref_name: String,
    },

    /// Generated output could not be written to disk.
    ///
    /// Its own variant rather than a `ConfigError`: nothing about the project
    /// is at fault. Somebody asked for a file in a directory they cannot write,
    /// and the two things they do not already know are which path was attempted
    /// and what the operating system said about it.
    #[error("could not write `{path}`")]
    #[diagnostic(
        code(tpl::ops::write_failed),
        help("reason: {reason}\ncheck that the directory exists and is writable")
    )]
    WriteFailed {
        /// The path that could not be written.
        path: String,
        /// What the operating system reported.
        reason: String,
    },
}

/// The newly created template manifest.
#[derive(Debug)]
pub struct NewOutcome {
    /// The path of the manifest that was created.
    pub path: PathBuf,
    /// The template name, taken from the directory basename.
    pub name: String,
}

/// Create a minimal, schema-associated manifest in an existing directory.
///
/// The directory need not be a Git repository. Existing destination entries
/// are never overwritten, including symlinks and directories.
pub fn new_template(directory: &Path) -> Result<NewOutcome, OpError> {
    let name = directory
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| OpError::TemplateNameUnavailable {
            path: directory.to_owned(),
        })?
        .to_owned();
    let path = directory.join(MANIFEST_NAME);
    // Serialize only the name: default manifest fields would add boilerplate,
    // and interpolating a basename directly would mishandle TOML metacharacters.
    let body = toml::to_string(&BTreeMap::from([("name", &name)]))
        .expect("a string-valued table always serializes as TOML");
    let content =
        format!("#:schema https://noirbizarre.github.io/git-tpl/template.schema.json\n\n{body}");
    // Exclusive creation closes the check-then-write race and refuses even a
    // dangling symlink rather than following it to an unrelated destination.
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| {
            // Windows can report access denied for an existing directory.
            // Inspect only after the exclusive open fails, never to authorize writing.
            if error.kind() == std::io::ErrorKind::AlreadyExists || path.symlink_metadata().is_ok()
            {
                OpError::ManifestExists { path: path.clone() }
            } else {
                OpError::WriteFailed {
                    path: path.display().to_string(),
                    reason: error.to_string(),
                }
            }
        })?;
    file.write_all(content.as_bytes())
        .map_err(|error| OpError::WriteFailed {
            path: path.display().to_string(),
            reason: error.to_string(),
        })?;
    Ok(NewOutcome { path, name })
}

/// How answers are obtained during an operation.
pub enum Answering<'a> {
    /// Prompt for anything unanswered.
    Interactive(&'a mut dyn Prompter),
    /// Take defaults; a question with no default is an error.
    ///
    /// Owns its prompter rather than borrowing a shared one, so that
    /// `Answering::Defaults` can be constructed without the caller having to
    /// keep a `DefaultsOnly` alive alongside it.
    Defaults(DefaultsOnly),
}

impl Answering<'_> {
    /// Take defaults for every unanswered question.
    pub fn defaults() -> Self {
        Answering::Defaults(DefaultsOnly)
    }

    /// Whether a human is going to be asked anything.
    ///
    /// Read before any prompt seed is fetched, so a non-interactive run does
    /// not so much as read the machine's Git configuration.
    fn is_interactive(&self) -> bool {
        matches!(self, Answering::Interactive(_))
    }

    fn prompter(&mut self) -> &mut dyn Prompter {
        match self {
            Answering::Interactive(prompter) => *prompter,
            Answering::Defaults(defaults) => defaults,
        }
    }
}

/// How a revision is written in output: the name asked for, plus the commit it
/// resolved to.
///
/// A branch name alone cannot tell you whether the template moved, which is the
/// question every one of these lines exists to answer.
pub fn describe_revision(reference: &str, revision: Oid) -> String {
    crate::revision::describe_revision(reference, revision)
}

/// Make `dir` exist and be empty.
///
/// Cleared rather than merged into, because a template that stops producing a
/// file must be seen to stop: writing over a previous run would leave the old
/// file behind, and the author would conclude the conditional works.
///
/// `failed` names the caller's own diagnostic, because "could not write your
/// output directory" and "could not write a snapshot" are different failures
/// to the person reading them.
pub fn clear_directory<E>(
    dir: &Path,
    failed: &impl Fn(&Path, &str, &std::io::Error) -> E,
) -> Result<(), E> {
    let dir = resolve_output_root(dir).map_err(|error| failed(dir, "clear", &error))?;
    match std::fs::remove_dir_all(&dir) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(failed(&dir, "clear", &error)),
    }
    std::fs::create_dir_all(&dir).map_err(|error| failed(&dir, "create", &error))
}

/// Write a rendered tree onto the filesystem under `root`.
///
/// Validate the complete output set before writing, so a rendered link can never
/// become the directory through which another output is written.
pub fn materialise<'a, E>(
    root: &Path,
    files: impl IntoIterator<Item = (&'a str, &'a [u8], FileMode)>,
    failed: &impl Fn(&Path, &str, &std::io::Error) -> E,
) -> Result<(), E> {
    let root = resolve_output_root(root).map_err(|error| failed(root, "materialise", &error))?;
    let mut files: Vec<_> = files.into_iter().collect();
    let paths: std::collections::BTreeSet<_> = files.iter().map(|(path, _, _)| *path).collect();
    for (path, _, mode) in &files {
        let invalid = |reason| std::io::Error::new(std::io::ErrorKind::InvalidInput, reason);
        if !crate::render::is_output_path(path)
            || paths.len() != files.len()
            || path.contains('\\')
            || Path::new(path)
                .components()
                .any(|part| !matches!(part, std::path::Component::Normal(_)))
            || path
                .match_indices('/')
                .any(|(index, _)| paths.contains(&path[..index]))
        {
            return Err(failed(
                &root.join(path),
                "materialise",
                &invalid("output path escapes or overlaps another output"),
            ));
        }
        if !matches!(
            mode,
            FileMode::Blob | FileMode::BlobExecutable | FileMode::Link
        ) {
            return Err(failed(
                &root.join(path),
                "materialise",
                &invalid("unsupported output mode"),
            ));
        }
        reject_symlink_ancestors(&root.join(path))
            .map_err(|error| failed(&root.join(path), "materialise", &error))?;
        #[cfg(not(unix))]
        if *mode == FileMode::Link {
            return Err(failed(
                &root.join(path),
                "materialise",
                &std::io::Error::new(
                    std::io::ErrorKind::Unsupported,
                    "materialising symbolic links is unsupported on this platform",
                ),
            ));
        }
    }
    // Links go last: filesystem aliases (case folding or Unicode normalisation)
    // must not let a newly created link become an ordinary output's ancestor.
    files.sort_by_key(|(_, _, mode)| *mode == FileMode::Link);
    for (path, content, mode) in files {
        let target = root.join(path);
        // Recheck after earlier writes too, since distinct Git names can alias
        // on the destination filesystem even when lexical prefix checks pass.
        reject_symlink_ancestors(&target)
            .map_err(|error| failed(&target, "materialise", &error))?;
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|error| failed(parent, "create", &error))?;
        }
        if mode == FileMode::Link {
            if target.exists() {
                std::fs::remove_file(&target)
                    .map_err(|error| failed(&target, "replace", &error))?;
            }
            create_symlink(content, &target)
                .map_err(|error| failed(&target, "create a symlink at", &error))?;
        } else {
            std::fs::write(&target, content).map_err(|error| failed(&target, "write", &error))?;
            set_executable(&target, mode == FileMode::BlobExecutable)
                .map_err(|error| failed(&target, "set the permissions of", &error))?;
        }
    }
    Ok(())
}

/// Resolve caller-selected parent aliases while keeping the output root itself protected.
///
/// macOS places temporary directories below `/var`, an alias for `/private/var`.
/// Checking every lexical ancestor would reject ordinary output there. Resolve
/// only the existing parent prefix, then check the root and every generated child.
pub fn resolve_output_root(path: &Path) -> std::io::Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    let invalid = || {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "output needs a directory name",
        )
    };
    let mut suffix = vec![absolute.file_name().ok_or_else(invalid)?.to_owned()];
    let mut parent = absolute.parent().ok_or_else(invalid)?;
    loop {
        match parent.canonicalize() {
            Ok(mut resolved) => {
                for component in suffix.iter().rev() {
                    resolved.push(component);
                }
                // Never canonicalise the leaf: that would silently accept an
                // output-root link and let --force clear its target directory.
                reject_symlink_ancestors(&resolved)?;
                return Ok(resolved);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                suffix.push(parent.file_name().ok_or_else(invalid)?.to_owned());
                parent = parent.parent().ok_or_else(invalid)?;
            }
            Err(error) => return Err(error),
        }
    }
}

/// Refuse existing links before directory cleanup or writes can follow them.
pub fn reject_symlink_ancestors(path: &Path) -> std::io::Result<()> {
    // Absolute spelling makes relative `..` paths check every traversed ancestor too.
    let absolute = std::path::absolute(path)?;
    for ancestor in absolute.ancestors() {
        match std::fs::symlink_metadata(ancestor) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("refusing symlink `{}`", ancestor.display()),
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn create_symlink(content: &[u8], target: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        // Git's target is opaque bytes, not text to interpolate or a path to resolve.
        std::os::unix::fs::symlink(std::ffi::OsStr::from_bytes(content), target)
    }
    #[cfg(not(unix))]
    {
        let _ = (content, target);
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "materialising symbolic links is unsupported on this platform",
        ))
    }
}

/// Apply the executable bit, on the platforms that have one.
///
/// Git records nothing else about permissions, so this is the whole of what a
/// materialised tree has to reproduce. On Windows there is no bit to set,
/// which is why a snapshot records the mode separately.
fn set_executable(path: &Path, executable: bool) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(path)?.permissions();
        let mode = permissions.mode();
        // Cleared as well as set. Only ever setting it means a file that stops
        // being executable keeps a mode the rendering does not have.
        permissions.set_mode(if executable {
            mode | 0o111
        } else {
            mode & !0o111
        });
        std::fs::set_permissions(path, permissions)?;
    }
    #[cfg(not(unix))]
    {
        let _ = (path, executable);
    }
    Ok(())
}

/// How a template's remote data sources are authorised.
///
/// Per invocation, and nothing is recorded: the next run asks again. A
/// persistent trust list is a user-side fact and belongs in a user
/// configuration file, not in the project — a project cannot consent on its
/// reader's behalf.
pub enum Trust<'a> {
    /// Confirm each source with the user before any is fetched.
    Ask(&'a mut dyn TrustGate),
    /// Allow everything without asking. `--trust`.
    Always(AlwaysTrust),
    /// Refuse everything, because there is nobody to ask.
    Refuse(RefuseRemote),
    /// Replay a decision already taken earlier in this invocation.
    ///
    /// For `git tpl test`, which renders one template many times: the consent
    /// is sought once, before the first case, and every case then honours it —
    /// including the sources the user refused.
    Decided(Decided),
}

impl Trust<'_> {
    /// Allow every remote source for this run.
    pub fn always() -> Self {
        Trust::Always(AlwaysTrust)
    }

    /// Refuse every remote source, loudly, at the point of use.
    pub fn refuse() -> Self {
        Trust::Refuse(RefuseRemote)
    }

    /// Honour a decision taken earlier in this invocation.
    pub fn decided(decisions: BTreeMap<String, Decision>) -> Self {
        Trust::Decided(Decided::new(decisions))
    }

    fn gate(&mut self) -> &mut dyn TrustGate {
        match self {
            Trust::Ask(gate) => *gate,
            Trust::Always(always) => always,
            Trust::Refuse(refuse) => refuse,
            Trust::Decided(decided) => decided,
        }
    }
}

/// A rendered state, as bytes, before any Git object exists.
///
/// This is what a project-free render produces: `git tpl render --output` and
/// `git tpl lint` need the files and the context, and have no repository to
/// write blobs into. [`Render`] is this plus the tree.
pub struct RenderedFiles {
    backport_trace: backport_trace::Trace,
    /// The resolved template.
    pub template: Resolved,
    /// The resolved context.
    pub context: Context,
    /// The rendered files, sorted by output path.
    pub files: Vec<Rendered>,
    /// What produced them.
    pub provenance: Provenance,
    /// Supplied answers that name no question in this template.
    pub ignored_answers: Vec<String>,
}

/// A rendered state, before it is committed.
///
/// Production owns its resolved input; migration cases borrow the suite's captured
/// input so a second resolution cannot change what an update is testing.
pub struct Render<T = Resolved> {
    /// The resolved template.
    pub template: T,
    /// The resolved context.
    pub context: Context,
    /// The rendered tree.
    pub tree: Oid,
    /// What produced it.
    pub provenance: Provenance,
    /// Supplied answers that name no question in this template.
    ///
    /// Reported rather than fatal, and reported rather than silent — see the
    /// comment where it is computed.
    pub ignored_answers: Vec<String>,
}

/// What a rendering needs to know about the template it is rendering.
///
/// A struct rather than loose arguments here, because unlike the decisions in
/// [`render_files`] these four travel together: they are one template
/// reference, and a caller that has one has all of them.
pub struct Target<'a> {
    /// Where the template comes from.
    pub source: &'a str,
    /// The branch, tag or SHA to render, or `None` for the default branch.
    pub reference: Option<&'a str>,
    /// A render root overriding the manifest's, or `None`.
    pub root: Option<&'a str>,
    /// Render the template's working tree rather than a committed revision.
    pub dirty: bool,
}

impl<'a> Target<'a> {
    /// The template a project has recorded.
    pub fn from_config(config: &'a Config, dirty: bool) -> Self {
        Self {
            source: &config.template.source,
            reference: config.template.r#ref.as_deref(),
            root: config.template.root.as_deref(),
            dirty,
        }
    }
}

/// A rendering, against a template somebody else resolved.
///
/// [`RenderedFiles`] is this plus the [`Resolved`] that produced it. The two
/// are split so that a caller with many answer sets — [`testing::run`] — can
/// resolve once: separate invocations refresh mutable refs independently,
/// so a resolution per answer set costs a lookup each and, worse, could render
/// two answer sets against two different revisions if the branch moved between
/// them.
pub struct RenderedOnce {
    backport_trace: backport_trace::Trace,
    /// The resolved context.
    pub context: Context,
    /// The rendered files, sorted by output path.
    pub files: Vec<Rendered>,
    /// What produced them.
    pub provenance: Provenance,
    /// Supplied answers that name no question in this template.
    pub ignored_answers: Vec<String>,
}

/// Refuse a supplied answer that names no question, under `--strict-answers`.
///
/// The lenient default exists for *recorded* answers: a template drops
/// questions over time, and a project that answered one is not at fault. A
/// hand-written `--answers-from` is a different trust level — there a typo'd
/// key silently swaps in the default, and for a boolean that deletes a whole
/// conditional subtree while the warning scrolls past.
///
/// Takes a plain `bool` rather than a CLI type: nothing below the command
/// layer may know `AnswerArgs` exists, but `init` and `update` must refuse
/// *before* they write a commit, which is earlier than either ever returns
/// to its caller — so the check has to live here, not in `commands/`.
///
/// `testing::run_case`/`run_case_plain` are the one caller that always passes
/// `true`: a case's `[answers]` is hand-authored and has no `--strict-answers`
/// to opt into, so the leniency this function otherwise defaults to has no
/// argument in its favour there. See ADR-029.
pub fn enforce_strict_answers(
    strict: bool,
    ignored: &[String],
    known: impl IntoIterator<Item = String>,
) -> Result<(), OpError> {
    if !strict {
        return Ok(());
    }
    let Some(key) = ignored.first() else {
        return Ok(());
    };
    let known: Vec<String> = known.into_iter().collect();
    let suggestion = crate::suggest::closest(key, known.iter().map(String::as_str))
        .map(|close| format!("Did you mean `{close}`? "))
        .unwrap_or_default();
    Err(crate::answers::AnswersError::UnknownKey {
        key: key.clone(),
        suggestion,
    }
    .into())
}

/// Resolve, evaluate and render — to bytes, with no repository required.
///
/// `project` is `None` for a project-free render. Two things depend on it, and
/// both degrade honestly rather than guessing: prompt seeds are not collected
/// (there is no `git config` to read, and nobody to prompt), and a `local` data
/// source becomes [`DataError::NeedsProject`](crate::data::DataError::NeedsProject)
/// rather than being resolved against the process's working directory.
///
/// Everything short of writing a Git object happens here, so `render` and a
/// project-free render cannot come to disagree about what a rendering is.
// Every argument is a distinct decision the caller has already made, and
// bundling them into a struct would only move the list somewhere a reader has
// to go and find it.
#[allow(clippy::too_many_arguments)]
pub fn render_files(
    target: Target<'_>,
    project: Option<(&dyn GitBackend, &Path)>,
    supplied: crate::answers::SuppliedAnswers,
    user: &UserConfig,
    access: &Access,
    answering: Answering<'_>,
    trust: Trust<'_>,
) -> Result<RenderedFiles, OpError> {
    render_files_with_composed(
        target, project, supplied, user, access, answering, trust, None,
    )
}

/// Render the historical child commits named by a rendered ref instead of following their configured branches.
#[allow(clippy::too_many_arguments)]
pub fn render_files_with_composed(
    target: Target<'_>,
    project: Option<(&dyn GitBackend, &Path)>,
    supplied: crate::answers::SuppliedAnswers,
    user: &UserConfig,
    access: &Access,
    answering: Answering<'_>,
    trust: Trust<'_>,
    composed: Option<&[ComposedRevision]>,
) -> Result<RenderedFiles, OpError> {
    let location = target.source;
    render_files_from_location(
        target,
        location,
        project,
        supplied,
        user,
        access,
        answering,
        trust,
        composed,
        Preparation::Files,
        &once::for_project(project)?,
    )
}

/// Keep configured identity (trust, defaults and provenance) separate from filesystem access.
#[allow(clippy::too_many_arguments)]
fn render_files_from_location(
    target: Target<'_>,
    location: &str,
    project: Option<(&dyn GitBackend, &Path)>,
    supplied: crate::answers::SuppliedAnswers,
    user: &UserConfig,
    access: &Access,
    answering: Answering<'_>,
    mut trust: Trust<'_>,
    composed: Option<&[ComposedRevision]>,
    preparation: Preparation<'_>,
    baseline: &once::Baseline,
) -> Result<RenderedFiles, OpError> {
    // A reborrow, not a move: `resolve` confirms an `[extends]` ancestor's
    // source (if any), and `render_resolved` below still needs the same
    // `trust` afterwards, for `[data]`. The two are independent confirmations
    // over the same invocation's `Trust`, not one shared decision.
    let template = resolve::resolve_with_retained(
        Request {
            source: location,
            reference: target.reference,
            root: target.root,
            dirty: target.dirty,
        },
        user,
        access,
        &mut trust,
        !baseline.is_empty(),
    )?;

    let rendered = render_resolved_preparing(
        &template,
        target.source,
        project,
        supplied,
        user,
        answering,
        trust,
        composed,
        preparation,
        baseline,
        |_| Ok(()),
    )?;

    Ok(RenderedFiles {
        backport_trace: rendered.backport_trace,
        template,
        context: rendered.context,
        files: rendered.files,
        provenance: rendered.provenance,
        ignored_answers: rendered.ignored_answers,
    })
}

/// Evaluate and render an already-resolved template.
///
/// The body of [`render_files`] minus the resolution, so that a caller holding
/// one [`Resolved`] can render it repeatedly against different answer sets
/// without re-cloning and without risking two revisions in one run.
#[allow(clippy::too_many_arguments)]
pub fn render_resolved(
    template: &Resolved,
    source: &str,
    project: Option<(&dyn GitBackend, &Path)>,
    supplied: crate::answers::SuppliedAnswers,
    user: &UserConfig,
    answering: Answering<'_>,
    trust: Trust<'_>,
) -> Result<RenderedOnce, OpError> {
    render_resolved_with_composed(
        template, source, project, supplied, user, answering, trust, None,
    )
}

/// Re-render a prior commit's children from the SHAs its own provenance records.
#[allow(clippy::too_many_arguments)]
pub fn render_resolved_with_composed(
    template: &Resolved,
    source: &str,
    project: Option<(&dyn GitBackend, &Path)>,
    supplied: crate::answers::SuppliedAnswers,
    user: &UserConfig,
    answering: Answering<'_>,
    trust: Trust<'_>,
    recorded_composed: Option<&[ComposedRevision]>,
) -> Result<RenderedOnce, OpError> {
    render_resolved_preparing(
        template,
        source,
        project,
        supplied,
        user,
        answering,
        trust,
        recorded_composed,
        match project {
            Some((_, root)) if Config::exists_in(root) => Preparation::Update,
            Some(_) => Preparation::Init,
            None => Preparation::Files,
        },
        &once::for_project(project)?,
        |_| Ok(()),
    )
}

/// Inspect with an explicit demand root while the scoped loader is still alive.
#[allow(clippy::too_many_arguments)]
pub fn render_context(
    target: Target<'_>,
    supplied: crate::answers::SuppliedAnswers,
    user: &UserConfig,
    access: &Access,
    answering: Answering<'_>,
    mut trust: Trust<'_>,
    expression: Option<&str>,
) -> Result<RenderedFiles, OpError> {
    let template = resolve::resolve(
        Request {
            source: target.source,
            reference: target.reference,
            root: target.root,
            dirty: target.dirty,
        },
        user,
        access,
        &mut trust,
    )?;
    let partials = template.partials()?;
    let rendered = render_resolved_preparing(
        &template,
        target.source,
        None,
        supplied,
        user,
        answering,
        trust,
        None,
        Preparation::Files,
        &once::Baseline::new(),
        |session| {
            if let Some(expression) = expression {
                session.run(|context| {
                    crate::eval::evaluate(expression, context, "--eval", &partials)
                })?;
            } else {
                session.computed()?;
            }
            Ok(())
        },
    )?;
    Ok(RenderedFiles {
        backport_trace: rendered.backport_trace,
        template,
        context: rendered.context,
        files: rendered.files,
        provenance: rendered.provenance,
        ignored_answers: rendered.ignored_answers,
    })
}

#[derive(Clone, Copy)]
enum Preparation<'a> {
    Backport,
    Files,
    Init,
    Update,
    // A source transition has no shared migration history with the old source.
    Switch(&'a BTreeMap<String, Value>),
}

#[allow(clippy::too_many_arguments)]
fn render_resolved_preparing(
    template: &Resolved,
    source: &str,
    project: Option<(&dyn GitBackend, &Path)>,
    supplied: crate::answers::SuppliedAnswers,
    user: &UserConfig,
    mut answering: Answering<'_>,
    mut trust: Trust<'_>,
    recorded_composed: Option<&[ComposedRevision]>,
    preparation: Preparation<'_>,
    baseline: &once::Baseline,
    prepare: impl FnOnce(&mut crate::eval::Session<'_, '_>) -> Result<(), OpError>,
) -> Result<RenderedOnce, OpError> {
    // Built and validated before anything is prompted: a cycle or a typo
    // discovered after six answered questions is the worst possible time.
    let graph = Graph::build(&template.manifest)?;

    // A supplied answer naming no question is ignored rather than fatal: an
    // answers file carried over from another generator has `_src_path` and
    // `_commit` in it, and a template drops questions over time — erroring
    // would make `--answers-from` useless for the case that motivated it.
    // Silence would swallow a typo, so it is reported instead. The caller
    // prints it; this layer does not print.
    let ignored_answers: Vec<String> = supplied
        .keys()
        .filter(|key| !template.manifest.questions.contains_key(*key))
        .cloned()
        .collect();

    // Every remote source is confirmed here, before evaluation, so the user
    // sees the whole of what the template wants to do on the network in one
    // place. Loading is lazy and interleaved with the questionnaire, so asking
    // at fetch time would scatter network prompts through the questions.
    //
    // A template with no remote data is never asked about — the overwhelming
    // majority, and they must not acquire a prompt they have no use for.
    let requests = declared_remotes(&template.manifest.data);

    // A `[trust]` entry is prior consent, deliberately written, and no weaker
    // than `--trust` — so it grants even when there is nobody to ask. Refusing
    // it non-interactively would leave `--trust` on every CI invocation as the
    // only way to use a template you have already agreed to, which teaches
    // people to pass `--trust` unconditionally.
    //
    // Applied here rather than where `Trust` is constructed, because that is in
    // the CLI and only this layer has the source: `update` reads it out of the
    // project configuration. One place, so `init`, `update` and both dry runs
    // cannot disagree.
    //
    // An *unmatched* template is untouched, and `Trust::Refuse` still refuses
    // it loudly. Nothing is granted by omission.
    let decisions: BTreeMap<String, Decision> = if requests.is_empty() {
        BTreeMap::new()
    } else if user.trust.allows(source)
        || (crate::refs::local_path(source).is_some()
            && template
                .repo
                .workdir()
                .is_ok_and(|location| user.trust.allows_local_location(&location)))
    {
        // Persistent consent covers this template's data, never a child's
        // repository or ancestors. Preserve the invocation gate for composition.
        Trust::always()
            .gate()
            .confirm(&requests, REMOTE_LIMIT_BYTES)?
    } else {
        trust.gate().confirm(&requests, REMOTE_LIMIT_BYTES)?
    };

    // `template_trees()` is this template's own first, then each ancestor in
    // order — exactly the shape `Loader::new` plus `with_ancestors` wants.
    let mut template_trees = template.template_trees();
    let own_tree = template_trees.remove(0);
    let mut loader = Loader::new(own_tree, project.map(|(_, root)| root.to_path_buf()))
        .with_access(template.access.clone())
        .with_decisions(decisions);
    if template.has_ancestors() {
        loader = loader.with_ancestors(template_trees, template.data_origin().clone());
    }

    // The evaluator invokes acquisition only after deciding to ask. Cache the
    // snapshot across those calls so later prompts cannot observe another machine state.
    let interactive = answering.is_interactive();
    let mut machine = None;
    let mut seed = |name: &str, question: &crate::template::Question| {
        if interactive {
            prompt_seed(
                project.map(|(repo, _)| repo),
                name,
                question,
                user,
                &mut machine,
            )
        } else {
            // Defaults-only must not read machine facts, even for unanswered questions.
            Ok(None)
        }
    };
    let seeds = BTreeMap::new();

    // Read once, up front, and shared by the manifest expressions below and the
    // file rendering further down — one environment, one set of importable
    // names, so a macro usable in a `.jinja` file is usable in a `computed`.
    let partials = template.partials()?;

    let empty_candidates = BTreeMap::new();
    let candidates = match preparation {
        Preparation::Switch(candidates) => candidates,
        _ => &empty_candidates,
    };
    let mut session = crate::eval::resolve_session_with_seed_provider(
        Evaluation {
            manifest: &template.manifest,
            graph: &graph,
            supplied,
            seeds: &seeds,
            partials: &partials,
        },
        candidates,
        &mut loader,
        answering.prompter(),
        &mut seed,
    )?;

    // Bytes, not blobs. Turning them into Git objects is `render`'s job, and it
    // is the only part of a rendering that needs a repository to write into.
    // `strict` is the template's own choice. Lenient is still the default, so
    // that turning it on is a decision an author makes rather than one an
    // upgrade makes for them; `git tpl lint` reports the same names as
    // warnings meanwhile. See ADR-014.
    let undefined = if template.manifest.strict.unwrap_or(false) {
        crate::eval::Undefined::Strict
    } else {
        crate::eval::Undefined::Lenient
    };
    // A template with no `[extends]` takes the plain, single-repository path
    // unchanged; one with a chain merges every layer's entries first
    // (`Resolved::entries`) and reads each blob from the repository that
    // actually declared it.
    let mut evaluate_body = |text: &str, location: &str| {
        session.run(|context| {
            crate::eval::render_string_with(text, context, location, &partials, undefined)
        })
    };
    let mut declarations = BTreeMap::new();
    for (key, policy) in &template.manifest.files {
        let path = evaluate_body(key, &format!("files.{key}"))?;
        // The same conditional expression can suppress both a source and its policy.
        if path.is_empty() && !key.is_empty() {
            continue;
        }
        crate::render::validate_file_path(&path)?;
        if let Some((first, _)) = declarations.insert(path.clone(), (key.clone(), policy.once)) {
            return Err(RenderError::Collision {
                first,
                second: key.clone(),
                rendered: path,
            }
            .into());
        }
    }
    let mut files = if template.has_ancestors() {
        let entries = template.entries()?;
        let repos = template.repos();
        crate::render::render_layered_evaluating(&repos, &entries, baseline, &mut evaluate_body)?
    } else {
        let entries = template.own_entries()?;
        crate::render::render_entries_evaluating(
            template.repo.as_ref(),
            &entries,
            baseline,
            &mut evaluate_body,
        )?
    };

    // Prepare parent expressions before acquiring children: retrying composition
    // would repeat child prompts and network work, not just pure evaluation.
    for entry in &template.manifest.compose {
        session.run(|context| {
            crate::eval::render_string_with(
                &entry.source,
                context,
                "compose.source",
                &partials,
                crate::eval::Undefined::Strict,
            )
        })?;
    }
    prepare(&mut session)?;
    // Init previews need the same metadata demands even before a destination exists.
    if matches!(preparation, Preparation::Init) {
        session.run(|context| template_note_context(template, context))?;
        for (name, url) in &template.manifest.remotes {
            session.run(|context| {
                crate::eval::render_string(url, context, &format!("remotes.{name}"), &partials)
            })?;
        }
    }
    if let Some((repo, root)) = project
        && matches!(preparation, Preparation::Update)
        && Config::path_in(root).exists()
    {
        let config = Config::load(root)?;
        if config.template.source == source {
            let id = TemplateId::resolve(source, config.template.id.as_deref())?;
            let previous = repo
                .resolve_ref(&id.ref_name())?
                .map(|oid| repo.commit(oid))
                .transpose()?
                .and_then(|commit| Provenance::parse(&commit.message));
            session.run(|context| {
                discover_migrations_context(template, context, previous.as_ref(), source)
            })?;
        }
    }
    let context = session.finish();

    let mut captured = std::collections::BTreeSet::new();
    let mut backport_trace = if matches!(preparation, Preparation::Backport) {
        backport_trace::capture(
            template,
            source,
            &files,
            backport_trace::Environment {
                context: context.clone(),
                partials: partials.clone(),
                undefined,
            },
        )?
    } else {
        BTreeMap::new()
    };

    let composed = if !template.manifest.compose.is_empty() {
        compose::render_traced(
            &template.manifest.compose,
            &context,
            &partials,
            user,
            &template.access,
            &mut trust,
            &mut files,
            recorded_composed,
            baseline,
            &mut captured,
            matches!(preparation, Preparation::Backport).then_some(&mut backport_trace),
        )?
    } else {
        compose::Composition::default()
    };

    for file in &files {
        if declarations.get(&file.path).is_some_and(|(_, once)| *once) {
            captured.insert(file.path.clone());
        }
    }
    if project.is_some() {
        // Only the outer project restores absent paths: doing this in each child would duplicate siblings.
        captured.extend(baseline.keys().cloned());
        let present: std::collections::BTreeSet<_> =
            files.iter().map(|file| file.path.clone()).collect();
        for (path, initialized) in baseline {
            if !present.contains(path) {
                files.push(initialized.clone());
            }
        }
        files.sort_by(|left, right| left.path.cmp(&right.path));
    }
    crate::render::validate_paths(&files)?;
    let provenance = Provenance {
        source: source.to_string(),
        reference: template.reference.clone(),
        revision: template.revision,
        dirty: template.dirty,
        answers_digest: context.answers_digest(),
        data: loader.provenance().to_vec(),
        extends: template.extends_provenance(),
        composed: composed.revisions,
        composed_data: composed.data,
        once: captured,
        version: crate::VERSION.to_string(),
        template_name: template.manifest.name.clone(),
    };

    Ok(RenderedOnce {
        backport_trace,
        context,
        files,
        provenance,
        ignored_answers,
    })
}

/// Resolve, evaluate and render — everything short of touching a ref.
///
/// The library's entry point. `init` and `update` reach the same rendering
/// through their own preparation, so none can disagree about what a rendering
/// is. A thin wrapper over [`render_files`]: the only
/// thing it adds is writing the bytes into the project as Git objects.
#[allow(clippy::too_many_arguments)]
pub fn render(
    project: &dyn GitBackend,
    project_root: &Path,
    config: &Config,
    supplied: crate::answers::SuppliedAnswers,
    dirty: bool,
    user: &UserConfig,
    access: &Access,
    answering: Answering<'_>,
    trust: Trust<'_>,
) -> Result<Render, OpError> {
    let id = TemplateId::resolve(&config.template.source, config.template.id.as_deref())?;
    let tip = project.resolve_ref(&id.ref_name())?;
    render_preparing(
        project,
        project_root,
        config,
        supplied,
        dirty,
        user,
        access,
        answering,
        trust,
        Preparation::Update,
        tip,
    )
}

#[allow(clippy::too_many_arguments)]
fn render_preparing(
    project: &dyn GitBackend,
    project_root: &Path,
    config: &Config,
    supplied: crate::answers::SuppliedAnswers,
    dirty: bool,
    user: &UserConfig,
    access: &Access,
    answering: Answering<'_>,
    trust: Trust<'_>,
    preparation: Preparation<'_>,
    tip: Option<Oid>,
) -> Result<Render, OpError> {
    let baseline = once::load(project, tip)?;
    let location = crate::config::source_location(&config.template.source, project_root);
    let rendered = render_files_from_location(
        Target::from_config(config, dirty),
        &location,
        Some((project, project_root)),
        supplied,
        user,
        access,
        answering,
        trust,
        None,
        preparation,
        &baseline,
    )?;

    rendered_tree(project, rendered)
}

fn rendered_tree(project: &dyn GitBackend, rendered: RenderedFiles) -> Result<Render, OpError> {
    // Blobs are read from the template repository — often a leased source cache —
    // and written into the project, which is where the ref will point.
    let tree = write_tree(project, &rendered.files)?;

    Ok(Render {
        template: rendered.template,
        context: rendered.context,
        tree,
        provenance: rendered.provenance,
        ignored_answers: rendered.ignored_answers,
    })
}

/// Acquire one prompt's seed, in precedence order, only when it will be asked.
///
/// Two sources, and the user's own wins:
///
/// ```text
/// [defaults] in the user configuration  >  default_from  >  the question's default
/// ```
///
/// A `default_from` is the *template author's* suggestion about where an answer
/// usually comes from; `[defaults]` is the person at the keyboard stating it
/// outright. When both speak, the person does.
///
/// A key that names no question — or names one of another type — is skipped in
/// silence, unlike an ignored `--answers-from` key. The difference is the file:
/// an answers file is supplied for *this* template, so a key it does not
/// recognise is a typo, whereas `[defaults]` is written once for every template
/// the user will ever generate and is *expected* to overshoot. Reporting
/// `author` on every run of every template that has no `author` question would
/// be noise, and noise is how a real warning stops being read.
///
/// A source that is simply unset is absent: a template suggesting `git.user.name`
/// must still work for someone who has never set one, and the question's own
/// `default` covers that. The same goes for an expression rendering to nothing.
fn prompt_seed(
    project: Option<&dyn GitBackend>,
    name: &str,
    question: &crate::template::Question,
    user: &UserConfig,
    machine: &mut Option<SeedContext>,
) -> Result<Option<Value>, OpError> {
    // The user's explicit preference wins without evaluating a shadowed expression
    // (which may fail on this machine). A wrong-type preference is unrelated input.
    if let Some(value) = user
        .defaults
        .get(name)
        .filter(|value| question.kind.accepts(value))
    {
        return Ok(Some(value.clone()));
    }
    let Some(project) = project else {
        return Ok(None);
    };
    // The shorthand keeps its own path: no engine, no parse, and exactly
    // the behaviour it had before expressions existed.
    if let Some(key) = question.git_config_key() {
        return Ok(seed(project, key)?.map(Value::String));
    }

    let Some(expression) = question.default_from_expression() else {
        return Ok(None);
    };

    let machine = match machine {
        Some(built) => built,
        None => {
            // `tpl.remote` and not `--remote`: a flag about where template
            // refs are pushed must not silently change a prompt default.
            let remote = Preferences::load(project)?.remote;
            machine.insert(crate::seed::collect(project, &remote)?)
        }
    };

    let rendered = crate::eval::render_seed(
        expression,
        machine,
        &format!("questions.{name}.default_from"),
    )?;

    // An expression resolving to nothing is an absent seed, not an empty
    // prompt — the same rule `gitconfig::seed` applies to an unset key.
    Ok((!rendered.trim().is_empty()).then_some(Value::String(rendered)))
}

/// What happened to one declared remote.
///
/// A template declares Git remotes under `[remotes]`; git-tpl adds them on
/// `init` and never fetches or pushes them. See ADR-019.
#[derive(Debug, Clone, PartialEq)]
pub enum RemoteOutcome {
    /// It was not configured, and now is.
    Added,
    /// It was already configured with this URL, so nothing was done.
    Unchanged,
    /// It was configured with a *different* URL and was left alone.
    ///
    /// Never overwritten. A template that could repoint an existing `origin` is
    /// a template that could redirect the user's next push, and the URL in the
    /// repository was put there by a person.
    Skipped {
        /// The URL the repository already had.
        existing: String,
    },
}

/// One declared remote and what became of it.
///
/// Not `Remote`: [`crate::remote::Remote`] is a *parsed remote URL*, taken
/// apart to seed a prompt. This is a template's declaration and its fate, which
/// is a different thing, and two types called `Remote` would be one concept
/// wearing two meanings.
#[derive(Debug, Clone, PartialEq)]
pub struct DeclaredRemote {
    /// The remote's name, as declared.
    pub name: String,
    /// The URL the template asked for, with its expression evaluated.
    pub url: String,
    /// What happened.
    pub outcome: RemoteOutcome,
}

/// The result of an `init`.
pub struct InitOutcome {
    /// Source spelling persisted relative to the destination project.
    pub source: String,
    /// The template id, and so the ref name.
    pub id: TemplateId,
    /// The commit created on the rendered ref.
    pub commit: Oid,
    /// What was rendered.
    pub changes: Vec<Change>,
    /// How the merge into the branch went, if one was attempted.
    pub merge: Option<MergeOutcome>,
    /// Where the configuration was written.
    pub config_path: PathBuf,
    /// Whether it was committed, or left staged for the user's merge
    /// resolution.
    pub config_committed: bool,
    /// The revision that was rendered, ready to print.
    pub revision_description: String,
    /// The reference asked for, paired with `revision`/`dirty` for a
    /// caller building its own `--json` `revision` object rather than
    /// parsing `revision_description`'s prose.
    pub reference: String,
    /// The commit `reference` resolved to.
    pub revision: Oid,
    /// Whether an uncommitted working tree was rendered.
    pub dirty: bool,
    /// Supplied answers that name no question in this template.
    pub ignored_answers: Vec<String>,
    /// Template files a `.gitignore` removed from the rendering.
    ///
    /// Only ever non-empty under `--dirty`, and surfaced rather than silent:
    /// a global `core.excludesFile` rule the author forgot they wrote is
    /// otherwise invisible, since there is no `git status` inside a render.
    pub ignored: Vec<String>,
    /// The template's own note to the user, raw and unsanitised.
    ///
    /// Sanitised where it is shown, not here: this layer does not print, and a
    /// `--json` consumer is not a terminal and must get the text as written.
    /// See [`crate::note`].
    pub note: Option<String>,
    /// The declared remotes, in declaration order, and what became of each.
    pub remotes: Vec<DeclaredRemote>,
}

/// A resolved init preview, retaining the requested ref's baseline rather than the old attachment's.
pub struct PreparedInit {
    /// The single resolved revision used for both schema and output.
    pub template: Resolved,
    /// The source spelling real init would persist at this destination.
    pub source: String,
    baseline: once::Baseline,
}

impl PreparedInit {
    /// Render the same revision whose schema was inspected, with init-only metadata demands.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &self,
        source: &str,
        project: Option<(&dyn GitBackend, &Path)>,
        supplied: crate::answers::SuppliedAnswers,
        user: &UserConfig,
        answering: Answering<'_>,
        trust: Trust<'_>,
    ) -> Result<RenderedOnce, OpError> {
        render_resolved_preparing(
            &self.template,
            source,
            project,
            supplied,
            user,
            answering,
            trust,
            None,
            Preparation::Init,
            &self.baseline,
            |_| Ok(()),
        )
    }
}

/// Prepare a read-only init, including schema-only and projectless previews.
#[allow(clippy::too_many_arguments)]
pub fn prepare_init_preview(
    source: &str,
    reference: Option<String>,
    explicit_id: Option<&str>,
    project: Option<(&dyn GitBackend, &Path)>,
    dirty: bool,
    user: &UserConfig,
    access: &Access,
    trust: &mut Trust<'_>,
) -> Result<PreparedInit, OpError> {
    let (config, _, tip) = init_attachment(source, reference, explicit_id, project)?;
    resolve_init(&config, source, project, tip, dirty, user, access, trust)
}

fn init_attachment(
    source: &str,
    reference: Option<String>,
    explicit_id: Option<&str>,
    project: Option<(&dyn GitBackend, &Path)>,
) -> Result<(Config, TemplateId, Option<Oid>), OpError> {
    let mut config = Config::new(source, reference);
    config.template.id = explicit_id.map(str::to_string);
    let id = TemplateId::resolve(source, explicit_id)?;
    let tip = if let Some((repo, root)) = project {
        config.template.rebase_local(root)?;
        // Capture before prompting so another renderer cannot silently become this init's parent.
        repo.resolve_ref(&id.ref_name())?
    } else {
        None
    };
    Ok((config, id, tip))
}

#[allow(clippy::too_many_arguments)]
fn resolve_init(
    config: &Config,
    source: &str,
    project: Option<(&dyn GitBackend, &Path)>,
    tip: Option<Oid>,
    dirty: bool,
    user: &UserConfig,
    access: &Access,
    trust: &mut Trust<'_>,
) -> Result<PreparedInit, OpError> {
    // Missing roots are valid only when this init's target ref supplies retained output.
    let baseline = match project {
        Some((repo, _)) => once::load(repo, tip)?,
        None => once::Baseline::new(),
    };
    // Storage rebasing must not change init's consent/default lookup identity.
    let location = project.map_or_else(
        || source.to_owned(),
        |(_, root)| crate::config::source_location(&config.template.source, root).into_owned(),
    );
    let template = resolve::resolve_with_retained(
        Request {
            source: &location,
            reference: config.template.r#ref.as_deref(),
            root: config.template.root.as_deref(),
            dirty,
        },
        user,
        access,
        trust,
        !baseline.is_empty(),
    )?;
    Ok(PreparedInit {
        template,
        source: config.template.source.clone(),
        baseline,
    })
}

/// Attach a template to a repository and merge the initial rendering.
///
/// The merge is the load-bearing step: without it the template commit is not an
/// ancestor of the branch, so the *first* `update` would have no merge base and
/// Git could not tell the user's edits from the template's — every file that
/// differs would conflict, including ones the user customised that the template
/// never changed. See `docs/architecture/adr/009-init-merges-unrelated-histories.md`, and
/// `tests/init.rs::without_a_merge_base_a_customisation_conflicts_the_template_never_touched`
/// for the demonstration.
#[allow(clippy::too_many_arguments)]
pub fn init(
    project: &dyn GitBackend,
    project_root: &Path,
    source: &str,
    reference: Option<String>,
    explicit_id: Option<&str>,
    supplied: crate::answers::SuppliedAnswers,
    dirty: bool,
    merge_after: bool,
    force: bool,
    strict_answers: bool,
    user: &UserConfig,
    access: &Access,
    answering: Answering<'_>,
    trust: Trust<'_>,
) -> Result<InitOutcome, OpError> {
    init_using(
        project,
        project_root,
        source,
        reference,
        explicit_id,
        supplied,
        merge_after,
        force,
        strict_answers,
        |config, supplied, tip| {
            let mut trust = trust;
            let prepared = resolve_init(
                config,
                source,
                Some((project, project_root)),
                tip,
                dirty,
                user,
                access,
                &mut trust,
            )?;
            let rendered = prepared.render(
                source,
                Some((project, project_root)),
                supplied,
                user,
                answering,
                trust,
            )?;
            let files = RenderedFiles {
                template: prepared.template,
                context: rendered.context,
                files: rendered.files,
                provenance: rendered.provenance,
                ignored_answers: rendered.ignored_answers,
                backport_trace: rendered.backport_trace,
            };
            rendered_tree(project, files)
        },
    )
}

// The harness supplies captured revisions here, while init retains ownership of every
// publication and attachment step. Resolving again would lose a suite's dirty snapshot.
#[allow(clippy::too_many_arguments)]
fn init_using<T: std::borrow::Borrow<Resolved>>(
    project: &dyn GitBackend,
    project_root: &Path,
    source: &str,
    reference: Option<String>,
    explicit_id: Option<&str>,
    supplied: crate::answers::SuppliedAnswers,
    merge_after: bool,
    force: bool,
    strict_answers: bool,
    render: impl FnOnce(
        &Config,
        crate::answers::SuppliedAnswers,
        Option<Oid>,
    ) -> Result<Render<T>, OpError>,
) -> Result<InitOutcome, OpError> {
    // Serialize cooperating initializers/updaters through configuration persistence,
    // including the identical-tree path that has no new commit to publish.
    let _operation = project.lock_template_operation()?;
    // `--force` re-asks the questions and renders onto the existing ref, which
    // is not a new operation: the ref is append-only, so another rendering on
    // it is exactly what `update` writes. The only thing `force` adds is
    // asking again, which `update` has no way to do.
    if !force && Config::exists_in(project_root) {
        return Err(OpError::AlreadyInitialised);
    }

    // Every attachment writes a commit, even --no-merge (ADR-021). Refuse
    // before rendering or saving so staged user changes cannot ride in it.
    if !project.is_normal_state() {
        return Err(GitError::RepositoryBusy.into());
    }
    if !project.is_index_clean()? {
        return Err(GitError::DirtyIndex.into());
    }
    // Merging also needs the worktree clean; --no-merge may preserve unstaged edits.
    if merge_after && !project.is_empty()? && !project.is_clean()? {
        return Err(GitError::DirtyWorktree.into());
    }

    let (mut config, id, tip) = init_attachment(
        source,
        reference,
        explicit_id,
        Some((project, project_root)),
    )?;
    let ref_name = id.ref_name();
    let parents: Vec<_> = tip.into_iter().collect();

    let mut rendered = render(&config, supplied, parents.first().copied())?;
    let template = rendered.template.borrow();
    rendered.provenance.source = config.template.source.clone();

    // Before the ref is created, not after: `--force` re-renders onto an
    // existing ref, and a refusal that arrived once the commit already
    // existed would have to be undone rather than simply never made.
    enforce_strict_answers(
        strict_answers,
        &rendered.ignored_answers,
        template.manifest.questions.keys().cloned(),
    )?;

    // Before the ref, before the configuration, before the merge. A `note_file`
    // that names nothing is an authoring mistake, and this is the last moment
    // at which saying so costs the user nothing: after the next line there is a
    // commit in their repository to explain away.
    let note = template_note(&rendered)?;

    // Questions can leave the command waiting while another terminal stages
    // changes. Refuse before publication rather than incorporating those edits.
    if !project.is_normal_state() {
        return Err(GitError::RepositoryBusy.into());
    }
    if !project.is_index_clean()? {
        return Err(GitError::DirtyIndex.into());
    }

    // A forced reattachment to the same ref must descend from its tip: an
    // orphan here destroys the merge base of every previous attachment.
    // Only a genuinely new ref starts with an orphan rendering.
    let commit =
        project.create_commit(rendered.tree, &parents, &rendered.provenance.to_message())?;
    project.compare_and_set_ref(
        &ref_name,
        parents.first().copied(),
        commit,
        "tpl: initial render",
    )?;

    let changes = project.diff_trees(
        parents
            .first()
            .map(|parent| project.commit(*parent).map(|commit| commit.tree))
            .transpose()?,
        rendered.tree,
        &[],
    )?;

    // Written after rendering, so a template that fails to render leaves no
    // half-initialised project behind.
    config.answers = rendered.context.answers().clone();
    config.composed = rendered
        .provenance
        .composed
        .iter()
        .map(ComposedRevision::lock)
        .collect();
    let config_path = config.save(project_root)?;

    // `.config/git.tpl.toml` is versioned with the project — a fresh clone must
    // be understandable from it alone. Leaving it untracked would mean the
    // template attachment existed only on the machine that ran `init`.
    //
    // It rides in the merge commit rather than in one of its own: the merge is
    // the attachment, and a `chore(tpl): attach` commit on top of it said
    // nothing the merge did not. See ADR-021.
    let merge = if merge_after {
        let outcome = project.merge(
            commit,
            &format!(
                "Merge template {} into {}\n\n\
                 Initial rendering of the template attached by `git tpl init`.\n\
                 Records the template source and the answers used to render it.\n\
                 See {CONFIG_PATH}.\n",
                template.manifest.name,
                project
                    .head_branch()?
                    .unwrap_or_else(|| "the branch".into())
            ),
            true,
            &[Path::new(CONFIG_PATH)],
        )?;
        Some(outcome)
    } else {
        None
    };

    let config_committed = match &merge {
        // The merge commit carries it.
        Some(MergeOutcome::Merged { .. }) => true,

        // Conflicts are the user's to resolve, and their resolution commit is
        // where the configuration belongs. Committing now would make a commit
        // in the middle of a merge they have not finished.
        Some(MergeOutcome::Conflicted { .. }) => {
            project.stage(Path::new(CONFIG_PATH))?;
            false
        }

        // No merge commit exists to carry it: an empty repository
        // fast-forwards to the render commit (ADR-009), and `--no-merge` asked
        // for no merge at all. The render commit itself cannot hold the
        // configuration — it is the ref tip, and must stay byte-identical to
        // the rendering, or an unchanged template would stop producing no
        // commit.
        //
        // Staged after the merge, not before: a dirty index makes libgit2
        // refuse to merge, and the failure would be about the index rather
        // than about anything the user did.
        _ => {
            project.commit_attachment(&format!(
                "chore(tpl): attach the {} template\n\n\
                 Records the template source and the answers used to render it.\n\
                 See {CONFIG_PATH}.\n",
                template.manifest.name
            ))?;
            true
        }
    };

    // After the ref, the merge and the configuration, so a template's own
    // additions cannot get between the user and a rendering that already
    // succeeded. `init`-only: `update` being a ref-only operation is most of
    // its value. See ADR-019.
    //
    // The note is resolved much earlier, above — it can fail, and this is past
    // the point where failing is free.
    let remotes = add_remotes(project, &rendered)?;

    Ok(InitOutcome {
        source: config.template.source,
        id,
        commit,
        changes,
        merge,
        config_path,
        config_committed,
        revision_description: describe_revision(&template.reference, template.revision),
        reference: template.reference.clone(),
        revision: template.revision,
        dirty: template.dirty,
        ignored_answers: rendered.ignored_answers,
        ignored: template.ignored.clone(),
        note,
        remotes,
    })
}

/// The template's note to the user, with its expression evaluated.
///
/// Evaluated here rather than in `render.rs`: nothing about a note reaches the
/// tree, and running it through the renderer would put a value that is never
/// written to a file inside the code path invariant 2 guards.
///
/// Called *before* the ref is created and before the merge, which is what makes
/// a missing file an error rather than a shrug. While the note was read out of
/// the rendered tree it could only be resolved after the merge, and failing an
/// `init` that had already written to the user's repository would have been a
/// worse outcome than showing nothing.
fn template_note<T: std::borrow::Borrow<Resolved>>(
    rendered: &Render<T>,
) -> Result<Option<String>, OpError> {
    template_note_context(rendered.template.borrow(), &rendered.context)
}

fn template_note_context(
    template: &Resolved,
    context: &Context,
) -> Result<Option<String>, OpError> {
    let manifest = &template.manifest;
    if manifest.note.is_none() && manifest.note_file.is_none() {
        return Ok(None);
    }

    let partials = template.partials()?;

    let Some(declared) = &manifest.note_file else {
        return manifest
            .note
            .as_ref()
            .map(|text| crate::eval::render_string(text, context, "note", &partials))
            .transpose()
            .map_err(Into::into);
    };

    let path = crate::eval::render_string(declared, context, "note_file", &partials)?;
    let path = crate::git::tree_path(path.trim());

    // A path that renders to nothing is a template choosing to say nothing for
    // these answers — `note_file = "{% if ci %}notes/ci.md{% endif %}"`. That is
    // a decision, not a mistake, and is the one absence not worth reporting.
    if path.is_empty() {
        return Ok(None);
    }

    // Repository-root-relative, read from the whole template tree rather than
    // the rendered subtree — the same namespace partials live in. The note is
    // read from the template and never written into the project.
    let Some(bytes) = template.repo.read_path(template.tree, path)? else {
        return Err(OpError::MissingNoteFile {
            path: path.to_string(),
            revision_description: describe_revision(&template.reference, template.revision),
        });
    };

    // Not `from_utf8_lossy`: a binary note is an authoring mistake, and printing
    // replacement characters would hide it behind something that looks shown.
    let text = String::from_utf8(bytes).map_err(|_| OpError::NoteFileNotUtf8 {
        path: path.to_string(),
    })?;

    // Rendered if and only if it is a template, which is the rule the renderer
    // applies to files. Nothing is inferred from the content: an author who
    // wants interpolation names the `.jinja`.
    if path.ends_with(crate::render::TEMPLATE_SUFFIX) {
        return crate::eval::render_string(&text, context, path, &partials)
            .map(Some)
            .map_err(Into::into);
    }

    Ok(Some(text))
}

/// A migration's message, with its expression evaluated.
///
/// The other half of [`template_note`], and resolved exactly the same way —
/// `message_file` is repository-root-relative, read from the whole template
/// tree, rendered only if it ends in `.jinja`. [`crate::migration::parse`]
/// only validates the *shape* of `message`/`message_file`; evaluating either
/// against a project's answers needs the [`Context`] this function has and
/// [`crate::migration`] deliberately does not.
fn migration_message(
    migration: &Migration,
    template: &Resolved,
    context: &Context,
    partials: &std::sync::Arc<Partials>,
) -> Result<Option<String>, OpError> {
    let Some(declared) = &migration.message_file else {
        return migration
            .message
            .as_ref()
            .map(|text| crate::eval::render_string(text, context, &migration.path, partials))
            .transpose()
            .map_err(Into::into);
    };

    let path = crate::eval::render_string(declared, context, &migration.path, partials)?;
    let path = crate::git::tree_path(path.trim());

    // A path that renders to nothing is the migration choosing to say
    // nothing for these answers — the same reading `template_note` gives
    // `note_file`.
    if path.is_empty() {
        return Ok(None);
    }

    let Some(bytes) = template.repo.read_path(template.tree, path)? else {
        return Err(OpError::MissingMigrationMessageFile {
            migration: migration.path.clone(),
            path: path.to_string(),
            revision_description: describe_revision(&template.reference, template.revision),
        });
    };

    let text = String::from_utf8(bytes).map_err(|_| OpError::MigrationMessageFileNotUtf8 {
        migration: migration.path.clone(),
        path: path.to_string(),
    })?;

    if path.ends_with(crate::render::TEMPLATE_SUFFIX) {
        return crate::eval::render_string(&text, context, path, partials)
            .map(Some)
            .map_err(Into::into);
    }

    Ok(Some(text))
}

/// Find migrations crossed by this render without moving any project ref.
/// Dry-run must use the same discovery as update or a message-only migration
/// is incorrectly reported as an unchanged rendering.
pub fn discover_update_migrations<T: std::borrow::Borrow<Resolved>>(
    rendered: &Render<T>,
    previous: Option<&Recorded>,
) -> Result<Vec<AppliedMigration>, OpError> {
    discover_migrations_context(
        rendered.template.borrow(),
        &rendered.context,
        previous,
        &rendered.provenance.source,
    )
}

fn discover_migrations_context(
    template: &Resolved,
    context: &Context,
    previous: Option<&Recorded>,
    source: &str,
) -> Result<Vec<AppliedMigration>, OpError> {
    let mut migrations = Vec::new();
    if let Some(old_commit) = previous.and_then(|recorded| recorded.revision) {
        let new_tree = template.tree;
        let Some(old_tree) = template.repo.commit_tree_if_exists(old_commit)? else {
            // The rendered ref stores output, not the source's migration files.
            // With no migrations at the new revision there is nothing to miss;
            // otherwise guessing would silently drop a move or repeat one.
            if template
                .repo
                .list_tree(new_tree)?
                .iter()
                .any(|entry| migration::is_migration_path(&entry.path))
            {
                return Err(OpError::MissingTemplateRevision {
                    revision: old_commit,
                    origin: source.to_string(),
                });
            }
            return Ok(migrations);
        };
        if old_tree != new_tree {
            let partials = template.partials()?;
            for (path, bytes) in
                migration::discover_new(template.repo.as_ref(), old_tree, new_tree)?
            {
                let text = String::from_utf8(bytes)
                    .map_err(|_| OpError::MigrationFileNotUtf8 { path: path.clone() })?;
                let parsed = migration::parse(&text, &path)?;
                let message = migration_message(&parsed, template, context, &partials)?;
                migrations.push(AppliedMigration {
                    path,
                    message,
                    moves: parsed.moves,
                });
            }
        }
    }
    Ok(migrations)
}

/// Add the remotes a template declares, reporting what happened to each.
///
/// Never fetches and never pushes — ADR-019's closure rule admits the addition
/// and nothing beyond it.
fn add_remotes<T: std::borrow::Borrow<Resolved>>(
    project: &dyn GitBackend,
    rendered: &Render<T>,
) -> Result<Vec<DeclaredRemote>, OpError> {
    let template = rendered.template.borrow();
    let declared = &template.manifest.remotes;
    if declared.is_empty() {
        return Ok(Vec::new());
    }

    let partials = template.partials()?;
    let mut remotes = Vec::with_capacity(declared.len());

    for (name, url) in declared {
        let url = crate::eval::render_string(
            url,
            &rendered.context,
            &format!("remotes.{name}"),
            &partials,
        )?;

        let outcome = match project.remote_url(name)? {
            // Already exactly this. Reported as unchanged rather than added, so
            // a second `init --force` does not claim to have done something.
            Some(existing) if existing == url => RemoteOutcome::Unchanged,
            // Left alone, loudly. Overwriting would let a template redirect a
            // push the user is about to make.
            Some(existing) => RemoteOutcome::Skipped { existing },
            // Absent — or present with a URL that is not UTF-8, which
            // `remote_url` cannot tell apart from absent. The add settles it.
            None => match project.add_remote(name, &url) {
                Ok(()) => RemoteOutcome::Added,
                // There after all. Left alone, exactly as a readable one would
                // have been; the URL cannot be shown because it is not text.
                Err(GitError::RemoteExists { .. }) => RemoteOutcome::Skipped {
                    existing: "(not valid UTF-8)".to_string(),
                },
                Err(error) => return Err(error.into()),
            },
        };

        remotes.push(DeclaredRemote {
            name: name.clone(),
            url,
            outcome,
        });
    }

    Ok(remotes)
}

/// One migration discovered and applied by an `update`.
///
/// The message is raw and unsanitised, in `InitOutcome::note`'s tradition:
/// this layer does not print, and a `--json` consumer is not a terminal and
/// must get the text as written. Sanitised where it is shown — see
/// [`crate::note`].
pub struct AppliedMigration {
    /// The migration file's path, repository-root-relative.
    pub path: String,
    /// The migration's message, if it declared one.
    pub message: Option<String>,
    /// The paths it moved, if any.
    pub moves: Vec<migration::Move>,
}

/// The result of an `update`.
// Returned once per command and matched immediately, so boxing would only add
// indirection to every construction and match.
#[allow(clippy::large_enum_variant)]
pub enum UpdateOutcome {
    /// The rendered tree was identical to the ref's tip; nothing was committed.
    ///
    /// The reason determinism matters: a renderer that varied would create a
    /// commit on every run, and every one would be noise to merge. Never the
    /// outcome when a migration was newly discovered — see `Updated`.
    UpToDate {
        /// The revision that was rendered, ready to print.
        revision_description: String,
        /// The reference asked for, paired with `revision`/`dirty` for a
        /// caller building its own `--json` `revision` object rather than
        /// parsing `revision_description`'s prose.
        reference: String,
        /// The commit `reference` resolved to.
        revision: Oid,
        /// Whether an uncommitted working tree was rendered.
        dirty: bool,
        /// Whether answers were recorded without creating a rendered-ref commit.
        answers_changed: bool,
        /// Whether the child lock was corrected without needing a new rendered-ref commit.
        composed_changed: bool,
        /// Supplied answers that name no question in this template. Carried
        /// even here: a typo'd key is worth reporting whether or not the
        /// rendering changed.
        ignored_answers: Vec<String>,
        /// Template files a `.gitignore` removed from the rendering.
        ///
        /// Only ever non-empty under `--dirty`, and surfaced rather than silent:
        /// a global `core.excludesFile` rule the author forgot they wrote is
        /// otherwise invisible, since there is no `git status` inside a render.
        ignored: Vec<String>,
    },
    /// A new commit was added to the rendered ref.
    Updated {
        /// The template id.
        id: TemplateId,
        /// The new commit.
        commit: Oid,
        /// What changed against the previous rendering.
        changes: Vec<Change>,
        /// The revision previously rendered, if there was one, ready to print.
        previous_revision_description: Option<String>,
        /// The reference previously recorded, if there was one. Independently
        /// optional from `previous_revision`: a hand-edited commit on the ref,
        /// or an older provenance trailer, can carry one without the other.
        previous_reference: Option<String>,
        /// The commit previously rendered, if there was one.
        previous_revision: Option<Oid>,
        /// Whether the previous rendering was of an uncommitted working tree,
        /// if there was a previous rendering.
        previous_dirty: Option<bool>,
        /// The revision now rendered, ready to print.
        revision_description: String,
        /// The reference asked for, paired with `revision`/`dirty` for a
        /// caller building its own `--json` `revision` object rather than
        /// parsing `revision_description`'s prose.
        reference: String,
        /// The commit `reference` resolved to.
        revision: Oid,
        /// Whether an uncommitted working tree was rendered.
        dirty: bool,
        /// Whether the recorded answers were rewritten — which happens when a
        /// template adds a question. Worth telling the user, since it is the
        /// one file `update` does modify.
        answers_changed: bool,
        /// Whether a composed child resolved to a different source, ref or commit.
        composed_changed: bool,
        /// Whether the commit was written onto an empty ref, and so starts a
        /// history unrelated to anything the branch has merged.
        ///
        /// Two causes, both legitimate and neither obvious: the configuration's
        /// `source` or `id` was edited, so the ref name changed; or the project
        /// was cloned without `refs/tpl/*` and never fetched. Either way the
        /// next `git tpl merge` has no merge base and can conflict on every
        /// file, which is worth saying before it happens.
        started_new_history: bool,
        /// Migrations newly crossed by this update, in application order.
        ///
        /// Empty on every ordinary update — a migration is discovered exactly
        /// once, at whichever update first crosses it. See docs/architecture/adr/024-template-migrations.md.
        migrations: Vec<AppliedMigration>,
        /// The intermediate, content-identical rename commit, when one was
        /// needed to make a move's rename reliably detectable by a plain
        /// `git merge`.
        ///
        /// `None` on almost every update, including most that carry a
        /// migration: only a move that lands alongside some other content
        /// change to the same rendering needs it. See docs/architecture/adr/024-template-migrations.md.
        moved_commit: Option<Oid>,
        /// Supplied answers that name no question in this template.
        ignored_answers: Vec<String>,
        /// Template files a `.gitignore` removed from the rendering.
        ///
        /// Only ever non-empty under `--dirty`, and surfaced rather than silent:
        /// a global `core.excludesFile` rule the author forgot they wrote is
        /// otherwise invisible, since there is no `git status` inside a render.
        ignored: Vec<String>,
    },
}

/// Recorded answers first, then command-line overrides.
///
/// A question added to the template since the last render has no recorded
/// answer and is prompted for. `update`, `render_preview` and `update`'s own
/// `--dry-run` path all need exactly this order, so it lives here once
/// instead of being copied at each call site — a divergence between copies
/// would mean two of the three disagreed about what a project's answers
/// actually are.
pub fn merge_answers(
    recorded: BTreeMap<String, Value>,
    overrides: crate::answers::SuppliedAnswers,
) -> crate::answers::SuppliedAnswers {
    // Keep saved origin separate so legacy list migration cannot loosen file typing.
    let mut supplied: crate::answers::SuppliedAnswers = recorded
        .into_iter()
        .map(|(key, value)| (key, crate::answers::SuppliedAnswer::Recorded(value)))
        .collect();
    supplied.extend(overrides);
    supplied
}

/// Re-render and advance the rendered ref.
///
/// Never touches `HEAD`, the index or rendered worktree files: the tree is built
/// as a Git object. Changed answers and child locks are saved unstaged in project configuration.
#[allow(clippy::too_many_arguments)]
pub fn update(
    project: &dyn GitBackend,
    project_root: &Path,
    reference: Option<&str>,
    overrides: crate::answers::SuppliedAnswers,
    dirty: bool,
    strict_answers: bool,
    user: &UserConfig,
    access: &Access,
    answering: Answering<'_>,
    trust: Trust<'_>,
) -> Result<UpdateOutcome, OpError> {
    update_using(
        project,
        project_root,
        reference,
        overrides,
        strict_answers,
        |config, supplied, tip| {
            render_preparing(
                project,
                project_root,
                config,
                supplied,
                dirty,
                user,
                access,
                answering,
                trust,
                Preparation::Update,
                tip,
            )
        },
    )
}

// Both callers publish through this path so tests cannot bypass locking, provenance,
// configuration concurrency checks or append-only ref publication.
fn update_using<T: std::borrow::Borrow<Resolved>>(
    project: &dyn GitBackend,
    project_root: &Path,
    reference: Option<&str>,
    overrides: crate::answers::SuppliedAnswers,
    strict_answers: bool,
    render: impl FnOnce(
        &Config,
        crate::answers::SuppliedAnswers,
        Option<Oid>,
    ) -> Result<Render<T>, OpError>,
) -> Result<UpdateOutcome, OpError> {
    let _operation = project.lock_template_operation()?;
    let mut config = Config::load(project_root)?;
    let initial_config = config.clone();
    let configured_reference = config.template.r#ref.clone();
    // `--ref` changes this invocation's render, not the attachment recorded
    // on disk; the next update must still use the configured reference.
    if let Some(reference) = reference {
        config.template.r#ref = Some(reference.to_string());
    }

    let current_keys: std::collections::BTreeSet<_> = overrides.keys().cloned().collect();
    let supplied = merge_answers(config.answers.clone(), overrides);

    let id = TemplateId::resolve(&config.template.source, config.template.id.as_deref())?;
    let ref_name = id.ref_name();
    let tip = project.resolve_ref(&ref_name)?;

    let rendered = render(&config, supplied, tip)?;
    let template = rendered.template.borrow();

    enforce_strict_answers(
        strict_answers,
        &rendered
            .ignored_answers
            .iter()
            .filter(|key| current_keys.contains(*key))
            .cloned()
            .collect::<Vec<_>>(),
        template.manifest.questions.keys().cloned(),
    )?;

    let previous = tip.map(|oid| project.commit(oid)).transpose()?;
    let recorded_previous = previous
        .as_ref()
        .and_then(|commit| Provenance::parse(&commit.message));
    let previous_revision_description = recorded_previous.as_ref().map(Recorded::describe_revision);

    // Migrations newly crossed since the last render. `recorded.revision` is
    // the `Template-Commit` trailer of the previous rendered commit — read
    // back here for the first time rather than only for display, and the
    // whole reason no template ever needs to declare a version: the
    // template's own history between that commit and the one just resolved
    // *is* the version boundary. No previous commit, or one with no
    // parseable provenance (a hand-made commit on the ref, or the very first
    // render): there is no coherent "old state" to migrate away from, so
    // migrations are skipped rather than firing every migration the template
    // has ever had.
    let migrations = discover_update_migrations(&rendered, recorded_previous.as_ref())?;
    validate_once_moves(recorded_previous.as_ref(), &migrations)?;

    // Every newly discovered migration's moves, in file order, applied
    // against the ref's current tip — never against `rendered.tree`, which
    // has no notion of where a path used to be.
    let moved_tree = plan_migration_moves(project, previous.as_ref().map(|p| p.tree), &migrations)?;

    // Identical output, and nothing newly crossed. Committing would add a
    // commit that changes nothing, which the user would then have to merge
    // for no reason. This is what the determinism guarantee buys. A migration
    // bypasses it deliberately: without a commit here, the provenance trailer
    // never advances past it, and the same migration would surface again on
    // every later update — the one piece of state this design has no other
    // way to avoid needing.
    let identical = previous.as_ref().is_some_and(|p| p.tree == rendered.tree);
    let state_changed = recorded_previous
        .as_ref()
        // Capturing unchanged bytes still needs a commit or declaration removal would lose ownership.
        .map_or(!rendered.provenance.once.is_empty(), |previous| {
            !rendered.provenance.matches_recorded_state(previous)
        });
    // Committing an exact dirty snapshot changes provenance, not output bytes.
    // Record the clean boundary so source-history inspection can recover.
    let became_clean = recorded_previous
        .as_ref()
        .is_some_and(|previous| previous.dirty && !rendered.provenance.dirty);
    let composed: Vec<_> = rendered
        .provenance
        .composed
        .iter()
        .map(ComposedRevision::lock)
        .collect();
    let composed_changed = config.composed != composed;
    // A hand edit during a prompt is not ours to overwrite, even when another
    // git-tpl invocation is excluded by the operation lock.
    if Config::load(project_root)? != initial_config {
        return Err(ConfigError::Changed {
            path: Config::path_in(project_root),
        }
        .into());
    }
    if migrations.is_empty() && identical && !state_changed && !became_clean {
        let answers_changed = config.answers != *rendered.context.answers();
        if composed_changed || answers_changed {
            if let Some(tip) = tip {
                // Validate stale snapshots even when only answers/locks change.
                project.compare_and_set_ref(
                    &ref_name,
                    Some(tip),
                    tip,
                    "tpl: validate unchanged render",
                )?;
            }
            config.answers = rendered.context.answers().clone();
            config.composed = composed;
            config.template.r#ref = configured_reference;
            config.save(project_root)?;
        }
        return Ok(UpdateOutcome::UpToDate {
            revision_description: describe_revision(&template.reference, template.revision),
            reference: template.reference.clone(),
            revision: template.revision,
            dirty: template.dirty,
            answers_changed,
            composed_changed,
            ignored_answers: rendered.ignored_answers,
            ignored: template.ignored.clone(),
        });
    }

    // A move that fully explains the difference between the two renderings
    // needs no intermediate commit: the final commit built below already *is*
    // the pure rename. One is only inserted when a move lands alongside some
    // other content change in the same update — the case a plain `git merge`'s
    // similarity heuristic could otherwise miss. See docs/architecture/adr/024-template-migrations.md.
    const MOVE_COMMIT_MESSAGE: &str = "tpl: apply migration moves\n\n\
         A content-identical rename, so that the merge that follows \
         attributes it correctly rather than seeing an unrelated \
         delete and add. Superseded immediately by the next commit.";

    let mut moved_commit = None;
    let parents: Vec<Oid> = match (&previous, moved_tree) {
        (Some(previous), Some(moved)) if moved != rendered.tree => {
            let commit = project.create_commit(moved, &[previous.oid], MOVE_COMMIT_MESSAGE)?;
            moved_commit = Some(commit);
            vec![commit]
        }
        // Append-only. The parent is the current tip, whatever the reason for
        // re-rendering — template moved, answer changed, data changed.
        // Rewriting would destroy the merge base the branch already shares
        // with the ref. See docs/architecture/adr/005-append-only-refs.md.
        _ => tip.into_iter().collect(),
    };
    // No tip to descend from: this rendering shares no ancestry with whatever
    // the branch merged before. Not an error — a fresh clone has no
    // `refs/tpl/*` until it fetches — but the caller must say so.
    let started_new_history = parents.is_empty();
    let commit =
        project.create_commit(rendered.tree, &parents, &rendered.provenance.to_message())?;
    // Compare the original published tip, not an unpublished migration parent.
    project.compare_and_set_ref(&ref_name, tip, commit, "tpl: update")?;

    let changes = project.diff_trees(previous.as_ref().map(|c| c.tree), rendered.tree, &[])?;

    // Answers are written back so that a question the template just added is
    // recorded rather than asked again on every update.
    //
    // Deliberately NOT staged or committed. `update` touching the index would
    // break HEAD/index isolation. Save only semantic answer/lock changes: serialising
    // an otherwise unchanged config would discard the user's comments and formatting.
    let answers_changed = config.answers != *rendered.context.answers();
    if answers_changed || composed_changed {
        config.answers = rendered.context.answers().clone();
        config.composed = composed;
        config.template.r#ref = configured_reference;
        config.save(project_root)?;
    }

    Ok(UpdateOutcome::Updated {
        id,
        commit,
        changes,
        previous_revision_description,
        previous_reference: recorded_previous.as_ref().and_then(|r| r.reference.clone()),
        previous_revision: recorded_previous.as_ref().and_then(|r| r.revision),
        previous_dirty: recorded_previous.as_ref().map(|r| r.dirty),
        revision_description: describe_revision(&template.reference, template.revision),
        reference: template.reference.clone(),
        revision: template.revision,
        dirty: template.dirty,
        answers_changed,
        composed_changed,
        started_new_history,
        migrations,
        moved_commit,
        ignored_answers: rendered.ignored_answers,
        ignored: template.ignored.clone(),
    })
}

/// Everything `status` reports.
pub struct Status {
    /// The template source.
    pub source: String,
    /// The template id.
    pub id: TemplateId,
    /// The rendered ref name.
    pub ref_name: String,
    /// The ref's tip, if it exists.
    pub tip: Option<Oid>,
    /// What the last rendering recorded.
    pub recorded: Option<Recorded>,
    /// What the configured `ref` resolves to now.
    pub available_reference_description: Option<String>,
    /// The commit `available_reference_description` describes, for a caller
    /// that wants the raw id rather than parsing the prose.
    pub available_commit: Option<Oid>,
    /// Whether the template has moved since the last rendering.
    pub template_moved: bool,
    /// The selected children available now; `None` if their refs cannot be checked without consent/network.
    pub available_composed: Option<Vec<ComposedRevision>>,
    /// A child branch resolved to another commit since the last rendering.
    pub composed_moved: bool,
    /// Whether the ref's tip is an ancestor of `HEAD`.
    pub merged: bool,
    /// How the local ref compares to the remote copy, if there is one.
    pub remote: Option<(String, AheadBehind)>,
    /// Whether the worktree is clean.
    pub worktree_clean: bool,
    /// How many renderings the ref holds.
    pub rendering_count: usize,
    /// Files a `.gitignore` removed from a `--dirty` template, as every other
    /// `--dirty` command reports them.
    pub ignored: Vec<String>,
}

impl Status {
    /// Whether anything is pending — the template moved, or a rendering is
    /// unmerged. Drives the exit code, so `git tpl status --quiet` is usable
    /// in CI as a drift check.
    pub fn is_pending(&self) -> bool {
        self.template_moved || self.composed_moved || (self.tip.is_some() && !self.merged)
    }
}

/// Report the state of the template attachment.
pub fn status(
    project: &dyn GitBackend,
    project_root: &Path,
    preferences: &Preferences,
    user: &UserConfig,
    access: &Access,
    dirty: bool,
) -> Result<Status, OpError> {
    let config = Config::load(project_root)?;
    let id = TemplateId::resolve(&config.template.source, config.template.id.as_deref())?;
    let ref_name = id.ref_name();

    let tip = project.resolve_ref(&ref_name)?;
    let recorded = match tip {
        Some(oid) => Provenance::parse(&project.commit(oid)?.message),
        None => None,
    };

    // Resolving the template is a network operation, so a failure here is
    // reported as "unknown" rather than aborting the whole status. Being
    // offline should not stop you learning what is attached.
    //
    // `dirty` compares against the template's working tree instead of its
    // committed revision, which is how an author asks "does my uncommitted
    // edit change anything here?" without committing it first.
    //
    // `status` prompts for nothing and has no `--trust` of its own, so the
    // only way an `[extends]` ancestor is ever confirmed here is a `[trust]`
    // entry matching *its own* source — checked inside `resolve` itself, per
    // ancestor. This fallback gate is deliberately unconditional `refuse`,
    // never `always`: an `[extends]` chain is not trusted merely because the
    // leaf template's own `source` happens to be (ADR-034) — a `Trust`
    // constructed from that would silently allow *every* ancestor once the
    // leaf matched, which is exactly the shortcut ADR-034 rules out. An
    // ancestor outside `[trust]` then degrades exactly like any other resolve
    // failure here — the "available" side is already best-effort.
    let mut trust = Trust::refuse();
    let location = crate::config::source_location(&config.template.source, project_root);
    // A removed source root is still valid when history supplies captured output,
    // just as it is for update; inspection must not hide that template's movement.
    let baseline = once::load(project, tip)?;
    let resolved = resolve::resolve_with_retained(
        Request {
            source: &location,
            reference: config.template.r#ref.as_deref(),
            root: config.template.root.as_deref(),
            dirty,
        },
        user,
        access,
        &mut trust,
        !baseline.is_empty(),
    )
    .ok();

    let available_reference_description = resolved
        .as_ref()
        .map(|r| describe_revision(&r.reference, r.revision));
    let available_commit = resolved.as_ref().map(|r| r.revision);

    let template_moved = match (&resolved, &recorded) {
        // A `--dirty` resolution reports the *base* commit, so comparing
        // revisions would say "unmoved" whenever the working tree sits on the
        // rendered commit — which is the common case and the one the flag was
        // asked about. The honest answer is that an uncommitted template is
        // always something to re-render, because nothing recorded what it
        // contained.
        (Some(resolved), _) if resolved.dirty => true,
        (Some(resolved), Some(recorded)) => recorded
            .revision
            .is_some_and(|revision| revision != resolved.revision),
        // Nothing rendered yet, but a template resolves: there is work to do.
        (Some(_), None) => tip.is_none(),
        _ => false,
    };

    let available_composed = resolved.as_ref().and_then(|template| {
        if template.manifest.compose.is_empty() {
            return Some(Vec::new());
        }
        render_resolved(
            template,
            &config.template.source,
            Some((project, project_root)),
            // Saved answers need the same legacy list conversion as update;
            // treating them as typed overrides would hide child availability.
            merge_answers(config.answers.clone(), BTreeMap::new()),
            user,
            Answering::defaults(),
            Trust::refuse(),
        )
        .ok()
        .map(|rendered| rendered.provenance.composed)
    });
    let composed_moved = match (&available_composed, &recorded) {
        (Some(available), Some(previous)) => {
            available.len() != previous.composed.len()
                || !available
                    .iter()
                    .zip(&previous.composed)
                    .all(|(new, old)| new.matches_recorded(old))
        }
        _ => false,
    };

    let head = project.head_commit()?;
    let merged = match (tip, head) {
        (Some(tip), Some(head)) => project.is_ancestor(tip, head)?,
        (None, _) => true,
        _ => false,
    };

    let remote = match tip {
        Some(tip) => {
            let remote_ref = id.remote_ref_name(&preferences.remote);
            match project.resolve_ref(&remote_ref)? {
                Some(remote_tip) => Some((remote_ref, project.ahead_behind(tip, remote_tip)?)),
                None => None,
            }
        }
        None => None,
    };

    let rendering_count = match tip {
        Some(tip) => count_renderings(project, tip)?,
        None => 0,
    };

    Ok(Status {
        source: config.template.source,
        id,
        ref_name,
        tip,
        recorded,
        available_reference_description,
        available_commit,
        template_moved,
        available_composed,
        composed_moved,
        merged,
        remote,
        worktree_clean: project.is_clean()?,
        rendering_count,
        ignored: resolved
            .map(|template| template.ignored)
            .unwrap_or_default(),
    })
}

/// Reject migration moves that would rewrite permanent initialized-path identity.
pub fn validate_once_moves(
    previous: Option<&Recorded>,
    migrations: &[AppliedMigration],
) -> Result<(), OpError> {
    if let Some(previous) = previous {
        for movement in migrations.iter().flat_map(|migration| &migration.moves) {
            for path in &previous.once {
                // Directory moves can touch initialized descendants, not only exact file names.
                if [&movement.from, &movement.to].iter().any(|endpoint| {
                    *endpoint == path
                        || path.starts_with(&format!("{endpoint}/"))
                        || endpoint.starts_with(&format!("{path}/"))
                }) {
                    return Err(OpError::OnceMove { path: path.clone() });
                }
            }
        }
    }
    Ok(())
}

/// Validate moves against the old rendering, also for previews that publish nothing.
pub fn plan_migration_moves(
    project: &dyn GitBackend,
    previous_tree: Option<Oid>,
    migrations: &[AppliedMigration],
) -> Result<Option<Oid>, OpError> {
    let moves = migrations
        .iter()
        .flat_map(|m| m.moves.iter().map(|mv| (Some(m.path.as_str()), mv)));
    match previous_tree {
        Some(tree) => Ok(migration::apply_ordered_moves(project, tree, moves)?),
        None => Ok(None),
    }
}

/// How many provenance-bearing renderings the ref holds, excluding migration scaffolding.
fn count_renderings(project: &dyn GitBackend, tip: Oid) -> Result<usize, GitError> {
    let mut count = 0;
    let mut current = Some(tip);
    let mut visited = 0;
    while let Some(oid) = current {
        let commit = project.commit(oid)?;
        if Provenance::parse(&commit.message).is_some() {
            count += 1;
        }
        // First parent only: the ref is a linear chain of renderings unless the
        // user merged a remote copy into it, and in that case the first-parent
        // count is still the meaningful "how many times did I render?".
        current = commit.parents.first().copied();
        // The traversal guard counts all commits, including uncounted scaffolding.
        visited += 1;
        if visited > 10_000 {
            // A guard, not a limit anyone should reach. Better than looping
            // forever on a malformed ref.
            break;
        }
    }
    Ok(count)
}

/// A `--dirty` preview: the commit, and what `.gitignore` kept out of it.
///
/// A struct rather than a bare `Oid` so that the ignored paths reach the
/// caller. They are only ever non-empty under `--dirty`, which is exactly when
/// a preview is being taken, and a preview that silently omitted files would
/// be answering a different question than the one asked.
pub struct Preview {
    /// The commit the preview was rendered into. No ref points at it.
    pub commit: Oid,
    /// Template files a `.gitignore` removed from the rendering.
    pub ignored: Vec<String>,
    /// Answer keys that named no question, retained for caller warnings.
    pub ignored_answers: Vec<String>,
}

/// Render the configured template now, as a commit nothing points at.
///
/// This is what `diff --dirty` and `show --dirty` preview against. The commit
/// is a loose object: no ref is created or moved, so the append-only guarantee
/// is untouched and `git gc` reclaims it. It exists at all only because
/// [`GitBackend::merge_preview`] merges *commits*, and a rendering is a tree.
///
/// Recorded answers are reused; newly applicable unanswered questions follow
/// the supplied answering policy, just as a real update would.
#[allow(clippy::too_many_arguments)]
pub fn render_preview(
    project: &dyn GitBackend,
    project_root: &Path,
    overrides: crate::answers::SuppliedAnswers,
    dirty: bool,
    strict_answers: bool,
    user: &UserConfig,
    access: &Access,
    answering: Answering<'_>,
    trust: Trust<'_>,
) -> Result<Preview, OpError> {
    let config = Config::load(project_root)?;

    // Without the recorded answers a preview would prompt for every question
    // the project already answered, which for a non-interactive caller means
    // hanging and for an interactive one means answering the questionnaire
    // again to look at a diff.
    // Obsolete recorded keys are historical state, not this invocation's typos.
    let current_keys: std::collections::BTreeSet<_> = overrides.keys().cloned().collect();
    let supplied = merge_answers(config.answers.clone(), overrides);

    let (_, ref_name) = identify(project_root)?;
    let tip = project.resolve_ref(&ref_name)?;
    let rendered = render_preparing(
        project,
        project_root,
        &config,
        supplied,
        dirty,
        user,
        access,
        answering,
        trust,
        Preparation::Files,
        tip,
    )?;

    enforce_strict_answers(
        strict_answers,
        &rendered
            .ignored_answers
            .iter()
            .filter(|key| current_keys.contains(*key))
            .cloned()
            .collect::<Vec<_>>(),
        rendered.template.manifest.questions.keys().cloned(),
    )?;

    // Parented on the rendered ref's tip when there is one, so the merge base
    // is the same one a real update would produce and the preview matches what
    // merging would actually do.
    let parents: Vec<Oid> = tip.into_iter().collect();

    Ok(Preview {
        commit: project.create_commit(
            rendered.tree,
            &parents,
            "preview: uncommitted template\n",
        )?,
        ignored: rendered.template.ignored,
        ignored_answers: rendered.ignored_answers,
    })
}

/// A template, statically analysed.
///
/// The resolution is carried alongside the findings because every caller needs
/// both: the findings to report, and the manifest's name to head the report
/// with.
pub struct Linted {
    /// The template the findings are about.
    pub template: Resolved,
    /// What the analysis found, before any `--deny`/`--allow` policy.
    pub findings: Vec<crate::lint::Finding>,
}

/// Resolve a template and analyse it, without rendering it.
///
/// Here rather than in the command module so that `lint`'s semantics can be
/// exercised without going through the CLI, and so that nothing below `ops`
/// has to know a `lint` command exists.
///
/// Severity policy — `--deny` and `--allow` — is deliberately *not* applied
/// here. It is a decision about how to present findings, not about what the
/// template contains, and the command layer owns presentation.
///
/// `lint` has no `--trust` of its own and prompts for nothing, so an
/// `[extends]` ancestor outside `[trust]` refuses outright — unlike `status`,
/// which tolerates the whole resolution failing, `lint` has nothing useful to
/// say without one.
pub fn lint(request: Request<'_>, user: &UserConfig, access: &Access) -> Result<Linted, OpError> {
    let mut trust = Trust::refuse();
    let template = resolve::resolve(request, user, access, &mut trust)?;

    // Other static rules retain their leaf-only scope. Syntax additionally
    // checks effective inherited output and every retained partial (ADR-042).
    let entries = template.own_entries()?;
    // The whole repository, not just the render root: a `note_file` names a
    // path beside the manifest, in the same namespace a partial lives in.
    let repo_entries = template.repo.list_tree(template.tree)?;
    let partials = template.partials()?;

    // The raw manifest, because a key absorbed by a preceding table header is
    // gone once the manifest is deserialised. Read here rather than kept on
    // `Resolved`, so `init`, `update` and `render` do not carry a `String`
    // none of them reads. `resolve` has already failed if the path is absent,
    // so the fallback is unreachable.
    let manifest_bytes = template
        .repo
        .read_path(template.tree, MANIFEST_NAME)?
        .unwrap_or_default();
    let manifest_text = String::from_utf8_lossy(&manifest_bytes);

    let mut findings = crate::lint::lint(
        template.repo.as_ref(),
        &template.manifest,
        &manifest_text,
        &entries,
        &repo_entries,
        &partials,
    )?;

    // The leaf pass already reports its output syntax. Only surviving ancestor
    // entries are added, so overridden/removed source cannot fail the lint.
    for layered in template
        .entries()?
        .into_iter()
        .filter(|entry| entry.origin != 0)
    {
        let entry = &layered.entry;
        if !entry.mode.is_blob() || !entry.path.ends_with(crate::render::TEMPLATE_SUFFIX) {
            continue;
        }
        let bytes = template.read_blob(layered.origin, entry.oid)?;
        // Match rendering's binary exemption rather than interpreting payloads.
        if bytes.iter().take(8192).any(|byte| *byte == 0) {
            continue;
        }
        findings.extend(crate::lint::check_syntax(
            &entry.path,
            &String::from_utf8_lossy(&bytes),
            &partials,
        ));
    }
    // MiniJinja's loader is lazy: registering a partial does not compile it.
    // Compile each declaration itself even when no reachable import uses it.
    for (path, source) in partials.declarations() {
        findings.extend(crate::lint::check_syntax(&path, source, &partials));
    }

    Ok(Linted { template, findings })
}

/// A template's answer schema, in the order the questions are asked.
pub struct Questionnaire {
    /// The template the questions belong to.
    pub template: Resolved,
    /// Question names in resolution order.
    ///
    /// Names rather than borrowed `Question`s, so this does not borrow from
    /// the `Resolved` it travels with. The caller looks each one up in
    /// `template.manifest.questions`.
    pub order: Vec<String>,
    /// Statically loadable template choices, normalized exactly as rendering.
    pub resolved_choices: BTreeMap<String, Vec<crate::template::Choice>>,
}

/// Resolve a template and compute the order its questions are asked in.
///
/// Resolution order, not declaration order: when a `when` or a `default`
/// references an earlier answer, this is the order a caller has to answer in,
/// and it is the order the graph already computes for prompting.
///
/// No `--trust` of its own and prompts for nothing, same as `lint`: an
/// `[extends]` ancestor outside `[trust]` refuses outright.
pub fn questions(
    request: Request<'_>,
    user: &UserConfig,
    access: &Access,
) -> Result<Questionnaire, OpError> {
    let mut trust = Trust::refuse();
    let template = resolve::resolve(request, user, access, &mut trust)?;
    let graph = Graph::build(&template.manifest)?;

    let order: Vec<String> = graph
        .order()
        .iter()
        .filter(|node| node.kind == crate::graph::NodeKind::Question)
        .map(|node| node.key.clone())
        // A node the manifest does not declare as a question cannot be
        // answered, so it has no place in an answer schema.
        .filter(|key| template.manifest.questions.contains_key(key))
        .collect();

    let resolved_choices = static_template_choices(&template, &order)?;
    Ok(Questionnaire {
        template,
        order,
        resolved_choices,
    })
}

fn static_template_choices(
    template: &Resolved,
    order: &[String],
) -> Result<BTreeMap<String, Vec<crate::template::Choice>>, OpError> {
    let mut trees = template.template_trees();
    let own = trees.remove(0);
    let mut loader = Loader::new(own, None)
        .with_access(template.access.clone())
        .with_ancestors(trees, template.data_origin().clone());
    let mut context = crate::context::Context::new();
    let mut resolved = BTreeMap::new();
    for name in order {
        let question = &template.manifest.questions[name];
        if question.choices.is_some() {
            continue;
        }
        let Some(reference) = &question.choices_from else {
            continue;
        };
        let Some(rest) = reference.strip_prefix("data.") else {
            continue;
        };
        let source_name = rest.split('.').next().expect("a path has a first segment");
        let Some(decl) = template.manifest.data.get(source_name) else {
            continue;
        };
        // Introspection must never guess answers, read a project, or contact
        // a runtime data host. Static files still use all normal validation.
        if crate::data::SourceKind::of(decl) != Some(crate::data::SourceKind::TemplateFile)
            || crate::template::is_expression(&decl.source)
        {
            continue;
        }
        let value = loader.load(
            source_name,
            decl,
            crate::data::Rendered {
                source: &decl.source,
                reference: decl.reference.as_deref(),
                path: decl.path.as_deref(),
            },
        )?;
        context.set_data(source_name, value);
        let value =
            context
                .get_path(reference)
                .ok_or_else(|| crate::eval::EvalError::BadChoices {
                    question: name.clone(),
                    reference: reference.clone(),
                    found: "nothing".into(),
                })?;
        resolved.insert(
            name.clone(),
            crate::eval::choices_from_value(name, reference, value)?,
        );
    }
    Ok(resolved)
}

/// The rendered ref's tip, or a helpful error.
fn require_tip(project: &dyn GitBackend, ref_name: &str) -> Result<Oid, OpError> {
    project
        .resolve_ref(ref_name)?
        .ok_or_else(|| OpError::NoRenderedRef {
            ref_name: ref_name.to_string(),
        })
}

/// The template id and ref name for a project.
pub fn identify(project_root: &Path) -> Result<(TemplateId, String), OpError> {
    let config = Config::load(project_root)?;
    let id = TemplateId::resolve(&config.template.source, config.template.id.as_deref())?;
    let ref_name = id.ref_name();
    Ok((id, ref_name))
}

/// A diff of what merging the template would change, in whichever shape was
/// asked for, together with the paths that would conflict.
pub struct DiffPreview<T> {
    /// The changes themselves: a patch, a path list, or a diffstat.
    pub changes: T,
    /// The paths the merge could not resolve, shown with conflict markers.
    pub conflicts: Vec<String>,
}

/// Concrete trees for a frontend that delegates presentation to native Git.
pub struct DiffEndpoints {
    /// The source tree, after applying `--reverse`.
    pub from: Oid,
    /// The destination tree, after applying `--reverse`.
    pub to: Oid,
    /// Paths that the merge could not resolve without conflict markers.
    pub conflicts: Vec<String>,
}

/// Resolve a merge preview without choosing how its diff is displayed.
pub fn diff_preview(
    project: &dyn GitBackend,
    project_root: &Path,
    reverse: bool,
    against: Option<Oid>,
) -> Result<DiffEndpoints, OpError> {
    let (from, to, conflicts) = diff_endpoints(project, project_root, reverse, against)?;
    // Native Git needs two concrete objects even before the first commit.
    // Building the empty tree avoids assuming a particular object hash format.
    let from = match from {
        Some(tree) => tree,
        None => project.build_tree(&[])?,
    };
    Ok(DiffEndpoints {
        from,
        to,
        conflicts,
    })
}

/// The two trees a diff runs between, oriented, and the conflicts on the way.
///
/// The second endpoint is the tree a *merge* would produce, not the rendered
/// ref's tree. Diffing `HEAD` against the ref directly reports every file the
/// project owns and the template never produced as a deletion — a merge deletes
/// none of them, because they are in the merge base.
///
/// Every diff mode resolves the same pair and applies the same `--reverse`
/// swap; doing it once is what keeps `--stat` from disagreeing with the patch
/// about which direction it is reporting.
fn diff_endpoints(
    project: &dyn GitBackend,
    project_root: &Path,
    reverse: bool,
    against: Option<Oid>,
) -> Result<(Option<Oid>, Oid, Vec<String>), OpError> {
    // `against` is a commit to preview instead of the rendered ref's tip — a
    // rendering that exists only as an object, never as a ref, which is how
    // `--dirty` previews an uncommitted template without writing anything.
    let tip = match against {
        Some(commit) => commit,
        None => {
            let (_, ref_name) = identify(project_root)?;
            require_tip(project, &ref_name)?
        }
    };

    let Some(head) = project.head_commit()? else {
        // No commits yet: the merge is the fast-forward that creates them, so
        // the whole rendering is an addition. Its inverse deletes that tree,
        // using a concrete empty destination because only `from` is optional.
        let template_tree = project.commit(tip)?.tree;
        return Ok(if reverse {
            (Some(template_tree), project.build_tree(&[])?, Vec::new())
        } else {
            (None, template_tree, Vec::new())
        });
    };

    let head_tree = project.commit(head)?.tree;
    let preview = project.merge_preview(head, tip)?;

    Ok(if reverse {
        (Some(preview.tree), head_tree, preview.conflicts)
    } else {
        (Some(head_tree), preview.tree, preview.conflicts)
    })
}

/// The patch merging the template would apply.
pub fn diff(
    project: &dyn GitBackend,
    project_root: &Path,
    paths: &[String],
    reverse: bool,
    against: Option<Oid>,
) -> Result<DiffPreview<String>, OpError> {
    let (from, to, conflicts) = diff_endpoints(project, project_root, reverse, against)?;
    Ok(DiffPreview {
        changes: project.diff_patch(from, to, paths)?,
        conflicts,
    })
}

/// The changes merging the template would make.
pub fn diff_changes(
    project: &dyn GitBackend,
    project_root: &Path,
    paths: &[String],
    reverse: bool,
    against: Option<Oid>,
) -> Result<DiffPreview<Vec<Change>>, OpError> {
    let (from, to, conflicts) = diff_endpoints(project, project_root, reverse, against)?;
    Ok(DiffPreview {
        changes: project.diff_trees(from, to, paths)?,
        conflicts,
    })
}

/// The changes merging the template would make, with their line counts.
pub fn diff_stat(
    project: &dyn GitBackend,
    project_root: &Path,
    paths: &[String],
    reverse: bool,
    against: Option<Oid>,
) -> Result<DiffPreview<Vec<FileStat>>, OpError> {
    let (from, to, conflicts) = diff_endpoints(project, project_root, reverse, against)?;
    Ok(DiffPreview {
        changes: project.diff_stat(from, to, paths)?,
        conflicts,
    })
}

/// What [`show`] found at a path.
pub enum Shown {
    /// A file, and its bytes exactly as rendered.
    File(Vec<u8>),
    /// A directory, and the root-relative paths beneath it, sorted.
    Directory(Vec<String>),
}

/// Normalise a path argument into the form a Git tree lookup expects.
///
/// Root-relative, no leading `./`, no trailing `/`. An absolute path or a `..`
/// component is refused rather than resolved: a tree lookup cannot escape a
/// tree, so this is not a security boundary, but `read_path` would answer a
/// bare "not found" for `../x` and send the reader looking in the wrong place.
fn normalise_shown_path(path: &str) -> Result<String, OpError> {
    let trimmed = path.trim_end_matches('/');
    let trimmed = trimmed.strip_prefix("./").unwrap_or(trimmed);

    if trimmed.starts_with('/') {
        return Err(OpError::InvalidArgument {
            message: format!("`{path}` is absolute; paths are relative to the repository root"),
        });
    }
    if trimmed.split('/').any(|part| part == "..") {
        return Err(OpError::InvalidArgument {
            message: format!(
                "`{path}` leaves the rendering; paths are relative to the repository root"
            ),
        });
    }

    // `.` and `./` name the whole rendering, which `subtree` already answers
    // with the root tree. Reduced to the empty string so there is one spelling
    // of "the root" below rather than three.
    Ok(if trimmed == "." {
        String::new()
    } else {
        trimmed.to_string()
    })
}

/// One path as the template renders it, read from `refs/tpl/<id>`.
///
/// The ref tip, and only the ref tip. The motivating moment is a conflicted
/// merge, where the tip is the side being read and the machine may be offline —
/// so this never resolves the template repository and never touches the
/// network.
pub fn show(
    project: &dyn GitBackend,
    project_root: &Path,
    path: &str,
    against: Option<Oid>,
) -> Result<Shown, OpError> {
    // Resolved even when `against` supplies the tree, because the
    // "no such path" diagnostic names the ref the reader was looking in, and a
    // preview is still a rendering *of* that template.
    let (_, ref_name) = identify(project_root)?;

    // As in `diff_endpoints`: `against` is a rendering that exists as an
    // object but not as a ref, so `--dirty` can show a file from an
    // uncommitted template without writing anything.
    let tree = match against {
        Some(commit) => project.commit(commit)?.tree,
        None => {
            let tip = require_tip(project, &ref_name)?;
            project.commit(tip)?.tree
        }
    };

    let path = normalise_shown_path(path)?;

    // Asked before `read_path` on purpose: the backend's `read_path` calls
    // `find_blob` on a tree oid and fails with an opaque "could not read the
    // file" when the path is a directory.
    if let Some(subtree) = project.subtree(tree, &path)? {
        let entries = project.list_tree(subtree)?;
        let paths = entries
            .into_iter()
            // `list_tree` yields paths relative to the tree it was given, so
            // the prefix goes back on: everything this command prints is
            // root-relative, like `git tpl diff --name-only`.
            .map(|entry| {
                if path.is_empty() {
                    entry.path
                } else {
                    format!("{path}/{}", entry.path)
                }
            })
            .collect();
        return Ok(Shown::Directory(paths));
    }

    match project.read_path(tree, &path)? {
        Some(bytes) => Ok(Shown::File(bytes)),
        None => Err(OpError::NoSuchPath { path, ref_name }),
    }
}

/// Merge the rendered ref into the current branch.
///
/// Delegates entirely to the backend's merge. git-tpl contributes no conflict
/// resolution — see `docs/architecture/adr/002-no-custom-reconciliation.md`.
pub fn merge(
    project: &dyn GitBackend,
    project_root: &Path,
    message: Option<&str>,
    commit_result: bool,
) -> Result<(TemplateId, MergeOutcome), OpError> {
    let (id, ref_name) = identify(project_root)?;
    let tip = require_tip(project, &ref_name)?;

    let message = message.map(str::to_string).unwrap_or_else(|| {
        format!("Merge {ref_name}\n\nTemplate changes rendered by `git tpl update`.\n")
    });

    let outcome = project.merge_explicit(tip, &message, commit_result)?;
    Ok((id, outcome))
}

/// Fetch template refs from a remote.
///
/// Never moves the local ref. What to do about a newer remote copy is the
/// user's decision, and adopting someone else's rendering silently would be a
/// surprising thing for a fetch to do.
/// Returns the ref it compared, so the caller does not have to `identify` a
/// second time to name it in the report.
pub fn fetch(
    project: &dyn GitBackend,
    project_root: &Path,
    preferences: &Preferences,
) -> Result<(String, Option<AheadBehind>), OpError> {
    let report = fetch_report(project, project_root, preferences)?;
    Ok((report.ref_name, report.relation))
}

/// Presence and ancestry are independent: no relation does not identify which ref is absent.
pub struct FetchReport {
    /// Local rendered ref that was compared.
    pub ref_name: String,
    /// Existing local tip; fetching never creates or moves it.
    pub local_tip: Option<Oid>,
    /// Tip in the fetched remote-tracking namespace.
    pub remote_tip: Option<Oid>,
    /// Ancestry comparison, available only when both tips exist.
    pub relation: Option<AheadBehind>,
}

/// Fetch without adopting a local ref and retain both presence facts for reporting.
pub fn fetch_report(
    project: &dyn GitBackend,
    project_root: &Path,
    preferences: &Preferences,
) -> Result<FetchReport, OpError> {
    let (id, ref_name) = identify(project_root)?;

    project.fetch_refspec(&preferences.remote, &preferences.fetch_refspec())?;

    let remote_ref = id.remote_ref_name(&preferences.remote);
    let local_tip = project.resolve_ref(&ref_name)?;
    let remote_tip = project.resolve_ref(&remote_ref)?;
    let relation = match (local_tip, remote_tip) {
        (Some(local), Some(remote)) => Some(project.ahead_behind(local, remote)?),
        _ => None,
    };
    Ok(FetchReport {
        ref_name,
        local_tip,
        remote_tip,
        relation,
    })
}

/// Push the rendered ref to a remote.
///
/// Refuses to push a diverged ref, and offers no way to force. A rendered ref
/// is history others may have merged from; overwriting it destroys the merge
/// base their next update needs.
pub fn push(
    project: &dyn GitBackend,
    project_root: &Path,
    preferences: &Preferences,
) -> Result<String, OpError> {
    let (id, ref_name) = identify(project_root)?;
    let tip = require_tip(project, &ref_name)?;

    let remote_ref = id.remote_ref_name(&preferences.remote);
    if let Some(remote_tip) = project.resolve_ref(&remote_ref)? {
        let relation = project.ahead_behind(tip, remote_tip)?;
        if relation.is_diverged() {
            return Err(GitError::Diverged {
                ref_name: ref_name.clone(),
                remote_ref,
                ahead: relation.ahead,
                behind: relation.behind,
            }
            .into());
        }
    }

    project.push_refspec(&preferences.remote, &push_refspec(&ref_name))?;
    Ok(ref_name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::Manifest;

    #[test]
    fn a_directory_without_a_basename_cannot_supply_a_template_name() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().ancestors().last().unwrap();
        assert!(matches!(
            new_template(root),
            Err(OpError::TemplateNameUnavailable { .. })
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_non_utf8_directory_name_is_rejected_without_creating_a_manifest() {
        use std::os::unix::ffi::OsStrExt;

        let root = tempfile::tempdir().unwrap();
        let directory = root
            .path()
            .join(std::ffi::OsStr::from_bytes(b"template-\xff"));
        // macOS rejects creating this directory itself. Name validation must
        // reject the input before filesystem access, even if it does not exist.
        assert!(matches!(
            new_template(&directory),
            Err(OpError::TemplateNameUnavailable { .. })
        ));
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
    }

    // No repository is needed to exercise personal-default matching and precedence.
    fn apply_user_defaults(
        seeds: &mut BTreeMap<String, Value>,
        manifest: &Manifest,
        user: &UserConfig,
    ) {
        for (name, question) in &manifest.questions {
            if let Some(value) = prompt_seed(None, name, question, user, &mut None).unwrap() {
                seeds.insert(name.clone(), value);
            }
        }
    }

    // Exercise the per-question provider with one shared render snapshot.
    fn prompt_seeds(
        project: &dyn GitBackend,
        manifest: &Manifest,
        user: &UserConfig,
    ) -> Result<BTreeMap<String, Value>, OpError> {
        let mut machine = None;
        let mut seeds = BTreeMap::new();
        for (name, question) in &manifest.questions {
            if let Some(value) = prompt_seed(Some(project), name, question, user, &mut machine)? {
                seeds.insert(name.clone(), value);
            }
        }
        Ok(seeds)
    }

    /// A manifest with one question of each of the kinds these tests need.
    fn manifest_with(questions: &str) -> Manifest {
        Manifest::parse(&format!("name = \"t\"\n{questions}"), "template.toml").unwrap()
    }

    fn user_with(defaults: &str) -> UserConfig {
        UserConfig::parse(&format!("[defaults]\n{defaults}"), "config.toml").unwrap()
    }

    #[test]
    fn a_user_default_overrides_a_git_seeded_one() {
        // `default_from` is the template author guessing where the answer comes
        // from; `[defaults]` is the person at the keyboard saying it outright.
        let manifest = manifest_with("[questions.author]\ntype = \"string\"\n");
        let mut seeds = BTreeMap::from([("author".to_string(), Value::String("From Git".into()))]);

        apply_user_defaults(
            &mut seeds,
            &manifest,
            &user_with("author = \"From The File\"\n"),
        );

        assert_eq!(
            seeds.get("author"),
            Some(&Value::String("From The File".into()))
        );
    }

    mod derived_seeds {
        use super::*;
        use crate::git::libgit2::LibGit2;

        fn project(name: &str) -> (tempfile::TempDir, LibGit2) {
            let parent = tempfile::tempdir().unwrap();
            let path = parent.path().join(name);
            std::fs::create_dir(&path).unwrap();
            let repo = LibGit2::init(&path).unwrap();
            (parent, repo)
        }

        const SLUG: &str = "[questions.slug]\ntype = \"string\"\n\
             default_from = \"{{ remote.name | default(dir.name) | slugify }}\"\n";

        #[test]
        fn a_remote_seeds_the_prompt() {
            let (_dir, repo) = project("some-checkout");
            repo.set_config_str("remote.origin.url", "git@github.com:me/Git Tpl.git")
                .unwrap();

            let seeds = prompt_seeds(&repo, &manifest_with(SLUG), &user_with("")).unwrap();

            assert_eq!(seeds.get("slug"), Some(&Value::String("git-tpl".into())));
        }

        /// The case the fallback exists for: a project created locally and not
        /// yet pushed anywhere.
        #[test]
        fn without_a_remote_the_directory_name_seeds_the_prompt() {
            let (_dir, repo) = project("My Project");

            let seeds = prompt_seeds(&repo, &manifest_with(SLUG), &user_with("")).unwrap();

            assert_eq!(seeds.get("slug"), Some(&Value::String("my-project".into())));
        }

        /// Precedence is unchanged by the new form: the person at the keyboard
        /// still outranks the template author's guess.
        #[test]
        fn a_user_default_still_beats_a_derived_seed() {
            let (_dir, repo) = project("some-checkout");
            repo.set_config_str("remote.origin.url", "git@github.com:me/guessed.git")
                .unwrap();

            let seeds = prompt_seeds(
                &repo,
                &manifest_with(SLUG),
                &user_with("slug = \"stated-outright\"\n"),
            )
            .unwrap();

            assert_eq!(
                seeds.get("slug"),
                Some(&Value::String("stated-outright".into()))
            );
        }

        /// An expression yielding nothing is an absent seed, not an empty
        /// prompt — the same rule an unset configuration key follows.
        #[test]
        fn an_expression_resolving_to_nothing_seeds_nothing() {
            let (_dir, repo) = project("whatever");

            let seeds = prompt_seeds(
                &repo,
                &manifest_with(
                    "[questions.author]\ntype = \"string\"\n\
                     default_from = \"{{ git.user.nickname }}\"\n",
                ),
                &user_with(""),
            )
            .unwrap();

            assert!(seeds.is_empty(), "expected no seed, got {seeds:?}");
        }

        #[test]
        fn later_derived_prompts_reuse_the_first_machine_snapshot() {
            let (_dir, repo) = project("snapshot");
            repo.set_config_str("seed.value", "first").unwrap();
            let manifest = manifest_with(
                "[questions.value]\ntype = 'string'\ndefault_from = '{{ git.seed.value }}'\n",
            );
            let question = &manifest.questions["value"];
            let user = user_with("");
            let mut machine = None;
            let first = prompt_seed(Some(&repo), "value", question, &user, &mut machine).unwrap();
            // A prompt may take arbitrarily long; another process changing Git
            // config in between must not split one render across machine states.
            repo.set_config_str("seed.value", "changed").unwrap();
            let second = prompt_seed(Some(&repo), "value", question, &user, &mut machine).unwrap();
            assert_eq!(first, Some(Value::String("first".into())));
            assert_eq!(second, first);
        }
    }

    #[test]
    fn a_user_default_naming_no_question_is_skipped() {
        // Silently, unlike an ignored `--answers-from` key: this file is
        // written once for every template the user will ever generate, so it is
        // expected to overshoot.
        let manifest = manifest_with("[questions.author]\ntype = \"string\"\n");
        let mut seeds = BTreeMap::new();

        apply_user_defaults(&mut seeds, &manifest, &user_with("licence = \"MIT\"\n"));

        assert!(seeds.is_empty());
    }

    #[test]
    fn a_user_default_of_the_wrong_type_is_skipped() {
        // A collision with an unrelated template's question of the same name.
        // Pre-filling a boolean prompt with a string is worse than not
        // pre-filling it.
        let manifest = manifest_with("[questions.ci]\ntype = \"boolean\"\n");
        let mut seeds = BTreeMap::new();

        apply_user_defaults(&mut seeds, &manifest, &user_with("ci = \"yes please\"\n"));

        assert!(seeds.is_empty());
    }

    #[test]
    fn a_user_default_seeds_a_question_of_any_kind() {
        // Not only `string`, which is all `default_from` may seed. The whole
        // point of the file is `license = "MIT"`, and `license` is a choice.
        let manifest = manifest_with(
            "[questions.license]\ntype = \"choice\"\nchoices = [\"MIT\", \"Apache-2.0\"]\n\n\
             [questions.ci]\ntype = \"boolean\"\n",
        );
        let mut seeds = BTreeMap::new();

        apply_user_defaults(
            &mut seeds,
            &manifest,
            &user_with("license = \"MIT\"\nci = true\n"),
        );

        assert_eq!(seeds.get("license"), Some(&Value::String("MIT".into())));
        assert_eq!(seeds.get("ci"), Some(&Value::Bool(true)));
    }

    #[test]
    fn a_status_with_nothing_outstanding_is_not_pending() {
        let status = Status {
            source: "../tpl".into(),
            id: TemplateId::explicit("tpl").unwrap(),
            ref_name: "refs/tpl/tpl".into(),
            tip: Some(Oid::from_bytes([1; 20])),
            recorded: None,
            available_reference_description: None,
            available_commit: None,
            template_moved: false,
            available_composed: Some(Vec::new()),
            composed_moved: false,
            merged: true,
            remote: None,
            worktree_clean: true,
            rendering_count: 1,
            ignored: Vec::new(),
        };
        assert!(!status.is_pending());
    }

    /// `git tpl status --quiet` is meant to be usable as a CI drift check, so
    /// the pending condition has to cover both ways of being out of date.
    #[test]
    fn a_moved_template_or_an_unmerged_rendering_is_pending() {
        let base = Status {
            source: "../tpl".into(),
            id: TemplateId::explicit("tpl").unwrap(),
            ref_name: "refs/tpl/tpl".into(),
            tip: Some(Oid::from_bytes([1; 20])),
            recorded: None,
            available_reference_description: None,
            available_commit: None,
            template_moved: false,
            available_composed: Some(Vec::new()),
            composed_moved: false,
            merged: true,
            remote: None,
            worktree_clean: true,
            rendering_count: 1,
            ignored: Vec::new(),
        };

        assert!(
            Status {
                template_moved: true,
                ..base
            }
            .is_pending()
        );
    }
}
