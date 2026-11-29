//! Rendering a template tree into a Git tree.
//!
//! The output is written straight into Git objects, never to the filesystem.
//! That is what makes "`update` never writes rendered worktree files" structural
//! rather than a promise: there is no code path here that opens a file for
//! writing in the project.
//!
//! Rendering is deterministic — see `docs/architecture/determinism.md` for the
//! full list of hazards and how each is handled.

use std::{collections::BTreeMap, sync::Arc};

use miette::Diagnostic;
use thiserror::Error;

use crate::context::Context;
use crate::eval::{EvalError, Partials, Undefined, render_string_with};
use crate::git::{FileMode, GitBackend, Oid, TreeEntry};

/// The suffix marking a file as a template.
pub const TEMPLATE_SUFFIX: &str = ".jinja";

/// How much of a file to inspect when deciding whether it is binary.
///
/// A NUL in the first 8 KiB is the same heuristic Git uses. Rendering a PNG
/// would corrupt it, and the corruption would be silent.
const BINARY_SNIFF_LEN: usize = 8192;

/// Errors from rendering.
#[derive(Debug, Error, Diagnostic)]
pub enum RenderError {
    /// Declaration keys are exact output paths, not normalizable source expressions.
    #[error("invalid [files] path `{path}`: {reason}")]
    #[diagnostic(
        code(tpl::render::file_path),
        help(
            "use a relative output path without empty, '.', '..', '.git', backslash, NUL, or drive-prefix components; omit the source root and keep the final filename suffix"
        )
    )]
    FilePath {
        /// The evaluated declaration key.
        path: String,
        /// Why it cannot name an output file.
        reason: String,
    },
    /// Data acquisition keeps its own actionable diagnostic instead of becoming a syntax error.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Evaluation(#[from] EvalError),
    /// A file's contents failed to render.
    #[error("failed to render `{path}`")]
    #[diagnostic(code(tpl::render::content))]
    Content {
        /// The template path.
        path: String,
        /// Why.
        #[source]
        #[diagnostic_source]
        source: EvalError,
    },

    /// A path segment failed to render.
    #[error("failed to render the path `{path}`")]
    #[diagnostic(code(tpl::render::path))]
    Path {
        /// The template path.
        path: String,
        /// Why.
        #[source]
        #[diagnostic_source]
        source: EvalError,
    },

    /// A rendered path would escape the tree.
    #[error("`{path}` renders to `{rendered}`, which escapes the tree")]
    #[diagnostic(
        code(tpl::render::escapes_tree),
        help(
            "a rendered path may not contain `..`, `.git` (any case), NUL, backslashes or drive prefixes. \
             A segment may render `/`-separated pieces, or `.`: empty and dot pieces are dropped \
             in place, except at the file's own name, which has no \"above\" to promote its \
             content to and so still rejects both."
        )
    )]
    EscapesTree {
        /// The template path.
        path: String,
        /// What it rendered to.
        rendered: String,
    },

    /// Two template paths rendered to the same output path.
    #[error("`{first}` and `{second}` both render to `{rendered}`")]
    #[diagnostic(
        code(tpl::render::collision),
        help("two template files cannot produce the same output file")
    )]
    Collision {
        /// The path that got there first.
        first: String,
        /// The path that collided with it.
        second: String,
        /// The output path they share.
        rendered: String,
    },

    /// A Git operation failed.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Git(#[from] crate::git::GitError),

    /// A partial's bytes are not valid UTF-8.
    #[error("the partial `{path}` is not valid UTF-8")]
    #[diagnostic(
        code(tpl::render::partial_not_utf8),
        help(
            "a `{TEMPLATE_SUFFIX}` file outside the render root is a partial, and a partial \
             must be text. Move it inside the render root if it is meant to be rendered and \
             copied as-is."
        )
    )]
    PartialNotUtf8 {
        /// The path in the template repository.
        path: String,
    },
}

/// Collect the partials a template makes importable.
///
/// A partial is any `TEMPLATE_SUFFIX` blob **outside** the render root, named
/// by its repository-root-relative path. Outside the root is what makes it a
/// partial: the tree walk only ever sees the root subtree, so a macro
/// definition cannot leak into the rendered project and no skip rule is needed
/// to keep it out. Restricting to `.jinja` bounds what is read eagerly and
/// keeps data files the business of `[data]`, which knows how to parse them.
///
/// Lossy decoding is deliberately not used. A binary `.jinja` outside the root
/// is an authoring mistake, and silently importing replacement characters would
/// surface later as an incomprehensible parse error.
pub fn collect_partials(
    template: &dyn GitBackend,
    tree: Oid,
    root: &str,
) -> Result<Partials, RenderError> {
    let root = root.trim_end_matches('/');
    // Whole-repository roots have no outside files; output must never gain a second meaning as a partial.
    if root.is_empty() || root == "." {
        return Ok(Partials::new(Vec::new()));
    }
    // `list_tree` is already in Git-canonical sorted order, and `Partials` is a
    // `BTreeMap`, so the resulting name order does not vary between runs.
    let entries = template.list_tree(tree)?;

    let prefix = format!("{root}/");
    let mut out = Vec::new();

    for entry in entries {
        if !entry.mode.is_blob() || entry.mode == FileMode::Link {
            continue;
        }
        if entry.path.starts_with(&prefix) || entry.path == root {
            continue;
        }
        if !entry.path.ends_with(TEMPLATE_SUFFIX) {
            continue;
        }

        let bytes = template.read_blob(entry.oid)?;
        let source = String::from_utf8(bytes).map_err(|_| RenderError::PartialNotUtf8 {
            path: entry.path.clone(),
        })?;
        out.push((entry.path, source));
    }

    Ok(Partials::new(out))
}

/// Repository ownership, independent of a source path that multiple repositories may share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// The directly requested repository owns the source.
    Leaf,
    /// An ancestor owns it; the index is relative to the resolved inheritance chain.
    Inherited(usize),
    /// A separately rendered module owns it, regardless of its own inheritance.
    Composed(String),
    /// Initialized output retained from history, with no current upstream ownership.
    Retained,
}

/// A rendered file, before it becomes a tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    /// The output path.
    pub path: String,
    /// The template entry this was rendered from, `.jinja` suffix intact.
    ///
    /// The only inverse of [`render_path_with`] there can be. It cannot be
    /// recovered by recomputation: a path segment that renders empty erases
    /// its whole subtree, and a piece rendering to `.` or fanning out across
    /// `/` vanishes from — or reshapes — the output without erasing anything
    /// — either way the mapping is not onto, and inverting it means guessing
    /// which source a name came from. `backport` needs to name the `.jinja`
    /// its patch edits, so the mapping is kept rather than rediscovered.
    pub source: String,
    /// Source ownership cannot be recovered from a path shared by multiple repositories.
    pub origin: Origin,
    /// The output bytes.
    pub content: Vec<u8>,
    /// Git file kind and executable bit, including opaque symbolic links.
    pub mode: FileMode,
    /// Whether the file went through MiniJinja, or was copied byte-for-byte.
    ///
    /// Reported because it is the one thing about a rendering an author cannot
    /// see in the output: a workflow full of `${{ }}` that survived intact and
    /// one that was never rendered look identical, and only the second is
    /// correct by construction.
    pub templated: bool,
}

/// Render a template tree against a context, producing a Git tree.
///
/// `entries` must be the flattened template subtree, in Git tree order. The
/// caller supplies it rather than a directory, because reading from a Git tree
/// is what pins the template revision and gives a deterministic traversal
/// order — `readdir` order varies by filesystem.
///
/// The source and destination repositories are separate parameters because they
/// genuinely are separate: the template's blobs live in the template
/// repository — often a leased source cache — while the rendered tree must be
/// written into the project, which is where the ref will point.
pub fn render_tree(
    template: &dyn GitBackend,
    project: &dyn GitBackend,
    entries: &[TreeEntry],
    context: &Context,
    partials: &Arc<Partials>,
    undefined: Undefined,
) -> Result<Oid, RenderError> {
    let rendered = render_entries(template, entries, context, partials, undefined)?;
    write_tree(project, &rendered)
}

/// Write already-rendered files into `project` as a tree.
///
/// Split from [`render_tree`] because it is the only part of a rendering that
/// needs a repository to write into: `git tpl render --output` produces the
/// same `Rendered` values and writes them to a directory instead.
pub fn write_tree(project: &dyn GitBackend, rendered: &[Rendered]) -> Result<Oid, RenderError> {
    // Public callers can supply files without going through the renderer.
    validate_paths(rendered)?;
    let mut tree_entries = Vec::with_capacity(rendered.len());
    for file in rendered {
        let oid = project.write_blob(&file.content)?;
        tree_entries.push(TreeEntry {
            path: file.path.clone(),
            oid,
            mode: file.mode,
        });
    }

    Ok(project.build_tree(&tree_entries)?)
}

/// Render every entry, resolving paths and contents.
///
/// Reads blobs from `template`; produces bytes, not Git objects.
pub fn render_entries(
    template: &dyn GitBackend,
    entries: &[TreeEntry],
    context: &Context,
    partials: &Arc<Partials>,
    undefined: Undefined,
) -> Result<Vec<Rendered>, RenderError> {
    render_entries_evaluating(
        template,
        entries,
        &BTreeMap::new(),
        &mut |text, location| render_string_with(text, context, location, partials, undefined),
    )
}

pub(crate) fn render_entries_evaluating(
    template: &dyn GitBackend,
    entries: &[TreeEntry],
    retained: &BTreeMap<String, Rendered>,
    evaluate: &mut dyn FnMut(&str, &str) -> Result<String, EvalError>,
) -> Result<Vec<Rendered>, RenderError> {
    render_indexed(
        entries.iter().map(|entry| (entry, 0)).collect(),
        |_origin, oid| template.read_blob(oid),
        retained,
        evaluate,
    )
}

/// One entry in an `[extends]` chain's merged, pre-render file layering.
///
/// Produced by [`crate::ops::Resolved::entries`], which has already resolved
/// the override across layers: for a given pre-render path, only the nearest
/// layer's entry survives. What is left here is exactly what `render_entries`
/// would have seen for a single-layer template, plus which repository each
/// entry's blob has to be read from.
pub struct LayeredEntry {
    /// The entry, from whichever layer's tree contributed it.
    pub entry: TreeEntry,
    /// Which of `render_layered_entries`'s `repos` holds `entry.oid` — `0` is
    /// the template actually resolved, `1` its parent, and so on up the
    /// chain.
    pub origin: usize,
}

/// [`render_entries`], for a merged `[extends]` chain.
///
/// One collision map across every layer, not one per layer: two *different*
/// pre-render paths — one from the leaf, one from an ancestor — landing on the
/// same *rendered* path is a genuine collision, exactly as it would be within
/// a single layer, and must be caught even though the two paths never shared a
/// layer to be checked together in.
pub fn render_layered_entries(
    repos: &[&dyn GitBackend],
    entries: &[LayeredEntry],
    context: &Context,
    partials: &Arc<Partials>,
    undefined: Undefined,
) -> Result<Vec<Rendered>, RenderError> {
    render_layered_evaluating(repos, entries, &BTreeMap::new(), &mut |text, location| {
        render_string_with(text, context, location, partials, undefined)
    })
}

pub(crate) fn render_layered_evaluating(
    repos: &[&dyn GitBackend],
    entries: &[LayeredEntry],
    retained: &BTreeMap<String, Rendered>,
    evaluate: &mut dyn FnMut(&str, &str) -> Result<String, EvalError>,
) -> Result<Vec<Rendered>, RenderError> {
    render_indexed(
        entries
            .iter()
            .map(|layered| (&layered.entry, layered.origin))
            .collect(),
        |origin, oid| repos[origin].read_blob(oid),
        retained,
        evaluate,
    )
}

/// The shared body of [`render_entries`] and [`render_layered_entries`].
///
/// Reading a blob is abstracted behind `read_blob(origin, oid)` so the single-
/// repository and layered-chain cases can share one collision map and one
/// path-rendering pass, rather than the layered case duplicating logic that
/// must stay in lockstep with it.
fn render_indexed(
    mut entries: Vec<(&TreeEntry, usize)>,
    read_blob: impl Fn(usize, Oid) -> Result<Vec<u8>, crate::git::GitError>,
    retained: &BTreeMap<String, Rendered>,
    evaluate: &mut dyn FnMut(&str, &str) -> Result<String, EvalError>,
) -> Result<Vec<Rendered>, RenderError> {
    // Sorted input in, sorted output out. Rendering can reorder paths — a
    // templated segment may render to anything — so the result is re-sorted
    // below rather than assumed.
    entries.sort_by(|a, b| a.0.path.cmp(&b.0.path));

    let mut out: Vec<Rendered> = Vec::with_capacity(entries.len());
    let mut seen: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();

    for (entry, origin) in entries {
        // Symlinks are copied as-is: their content is the target path, and
        // rendering it would silently repoint the link.
        if !entry.mode.is_blob() && entry.mode != FileMode::Link {
            continue;
        }

        let Some(path) = render_path_with(&entry.path, evaluate)? else {
            // A segment rendered empty, so this entry — and, for a directory,
            // everything beneath it — is skipped. That is how a template makes
            // a whole subtree conditional.
            continue;
        };

        if let Some(initialized) = retained.get(&path) {
            if let Some(first) = seen.insert(path.clone(), entry.path.clone()) {
                return Err(RenderError::Collision {
                    first,
                    second: entry.path.clone(),
                    rendered: path,
                });
            }
            // A replaced body may now be invalid; user-owned output must not evaluate it at all.
            out.push(initialized.clone());
            continue;
        }

        let source = read_blob(origin, entry.oid)?;
        // A binary blob is copied even when it is named `.jinja`, so
        // "was it rendered" is not the same question as "is it named like a
        // template". This is the answer to the first.
        let templated = entry.mode != FileMode::Link
            && entry.path.ends_with(TEMPLATE_SUFFIX)
            && !is_binary(&source);

        let content = if templated {
            let text = String::from_utf8_lossy(&source);
            evaluate(&text, &entry.path)
                .map_err(|source| {
                    if matches!(source, EvalError::Data(_)) {
                        RenderError::Evaluation(source)
                    } else {
                        RenderError::Content {
                            path: entry.path.clone(),
                            source,
                        }
                    }
                })?
                .into_bytes()
        } else {
            // Copied byte-for-byte. No line-ending translation, ever: a `\r\n`
            // in the template stays `\r\n` on every platform, or the same
            // inputs would produce different trees on Windows and Linux.
            source
        };

        // Preserve ordinary rendering's error priority: body acquisition can fail before a collision.
        if let Some(first) = seen.insert(path.clone(), entry.path.clone()) {
            return Err(RenderError::Collision {
                first,
                second: entry.path.clone(),
                rendered: path,
            });
        }

        out.push(Rendered {
            path,
            source: entry.path.clone(),
            origin: if origin == 0 {
                Origin::Leaf
            } else {
                Origin::Inherited(origin)
            },
            content,
            templated,
            mode: entry.mode,
        });
    }

    out.sort_by(|a, b| a.path.cmp(&b.path));
    validate_paths(&out)?;
    Ok(out)
}

/// A tree cannot contain a file (especially a link) and a descendant of that file.
pub fn validate_paths(files: &[Rendered]) -> Result<(), RenderError> {
    let mut paths = std::collections::BTreeMap::new();
    for file in files {
        if !is_output_path(&file.path) {
            return Err(RenderError::EscapesTree {
                path: file.source.clone(),
                rendered: file.path.clone(),
            });
        }
        // Collecting into a map would silently discard exact duplicate evidence.
        if let Some(first) = paths.insert(file.path.as_str(), file.source.as_str()) {
            return Err(RenderError::Collision {
                first: first.to_string(),
                second: file.source.clone(),
                rendered: file.path.clone(),
            });
        }
    }
    for file in files {
        for (index, _) in file.path.match_indices('/') {
            if let Some(first) = paths.get(&file.path[..index]) {
                return Err(RenderError::Collision {
                    first: (*first).to_string(),
                    second: file.source.clone(),
                    rendered: file.path.clone(),
                });
            }
        }
    }
    Ok(())
}

/// Validate exact declaration keys without source-path normalization or suffix stripping.
pub(crate) fn validate_file_path(path: &str) -> Result<(), RenderError> {
    if !is_output_path(path) {
        return Err(RenderError::FilePath {
            path: path.into(),
            reason: "expected a canonical, relative Git output path".into(),
        });
    }
    Ok(())
}

/// Shared lexical boundary for rendered trees and standalone filesystem output.
pub(crate) fn is_output_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains(['\\', '\0'])
        && path.split('/').all(|part| {
            !part.is_empty()
                && !matches!(part, "." | "..")
                && !part.eq_ignore_ascii_case(".git")
                // Reject drive-relative components even on Unix, before output reaches Windows.
                && part.as_bytes().get(1) != Some(&b':')
        })
}

/// Render a path, stripping `.jinja` and evaluating each segment.
///
/// Each raw segment renders to one of three outcomes:
///
/// - Empty: the whole entry — and, for a directory, everything beneath it —
///   is skipped. `Ok(None)`.
/// - Anything else: the rendered value may itself contain `/`. It is split
///   again, and each resulting *piece* is validated exactly as if it were its
///   own segment — this is what lets one expression build a variable-depth
///   path (`"src/pkg"`, `"pkg"`, ...) instead of forcing one `{% if %}` per
///   level. Within that split, a piece that is empty (a leading, trailing, or
///   doubled separator) or `.` contributes nothing and is dropped — the
///   *transparent* case — except at the very last piece of the very last
///   segment, the file's own basename, which has no "above" to promote its
///   content to and so still falls through to the escape check below.
///
/// The actual danger was never `/` — it is `..` (a request to write outside
/// the render root) and `\` (a separator Git itself treats differently
/// across platforms). Both are rejected unconditionally, at any position.
fn render_path_with(
    path: &str,
    evaluate: &mut dyn FnMut(&str, &str) -> Result<String, EvalError>,
) -> Result<Option<String>, RenderError> {
    // Strip the suffix before rendering, so a templated directory name ending
    // in `.jinja` is not mistaken for a template file.
    let stripped = path.strip_suffix(TEMPLATE_SUFFIX).unwrap_or(path);

    let raw: Vec<&str> = stripped.split('/').collect();
    // `split` never returns an empty vector, so this cannot underflow.
    let last_raw = raw.len() - 1;

    let mut segments = Vec::new();
    for (raw_index, segment) in raw.into_iter().enumerate() {
        let rendered = evaluate(segment, path).map_err(|source| {
            if matches!(source, EvalError::Data(_)) {
                RenderError::Evaluation(source)
            } else {
                RenderError::Path {
                    path: path.to_string(),
                    source,
                }
            }
        })?;
        let rendered = rendered.trim().to_string();

        if rendered.is_empty() {
            return Ok(None);
        }

        // A rendered value may itself contain `/`: split again, and validate
        // each piece as if it were its own segment.
        let pieces: Vec<&str> = rendered.split('/').collect();
        let last_piece = pieces.len() - 1;

        for (piece_index, piece) in pieces.into_iter().enumerate() {
            // The file's own name — the very last piece of the very last raw
            // segment — has no "above" to promote its content to.
            let is_basename = raw_index == last_raw && piece_index == last_piece;

            // Empty (a leading, trailing, or doubled separator — `"src/"`,
            // `"/etc"`, `"a//b"`) and `.` both mean "nothing here": dropped,
            // not an error — except at the basename, where either would make
            // the file's own name vanish.
            if (piece.is_empty() || piece == ".") && !is_basename {
                continue;
            }

            // Rejected rather than resolved. A template repository is
            // untrusted input, and `..` here is a request to write outside
            // the tree. The tree builder would reject it too, but the error
            // would name a libgit2 internal rather than the template file
            // that caused it.
            if piece.is_empty() || piece == "." || piece == ".." || piece.contains('\\') {
                return Err(RenderError::EscapesTree {
                    path: path.to_string(),
                    // The whole segment's value, not just the offending
                    // piece — `a/../b` is clearer than a lone `..`, and an
                    // empty piece on its own would show nothing at all.
                    rendered: rendered.clone(),
                });
            }

            segments.push(piece.to_string());
        }
    }

    if segments.is_empty() {
        return Ok(None);
    }

    let rendered = segments.join("/");
    // Validate after transparent directory pieces have been normalized.
    if !is_output_path(&rendered) {
        return Err(RenderError::EscapesTree {
            path: path.to_string(),
            rendered,
        });
    }
    Ok(Some(rendered))
}

/// Whether content should be treated as binary.
fn is_binary(content: &[u8]) -> bool {
    content.iter().take(BINARY_SNIFF_LEN).any(|byte| *byte == 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::no_partials;
    use crate::git::libgit2::LibGit2;
    use crate::template::Value;

    struct Fixture {
        _dir: tempfile::TempDir,
        repo: LibGit2,
    }

    impl Fixture {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let repo = LibGit2::init(dir.path()).unwrap();
            Self { _dir: dir, repo }
        }

        fn entry(&self, path: &str, content: &[u8]) -> TreeEntry {
            TreeEntry {
                path: path.to_string(),
                oid: self.repo.write_blob(content).unwrap(),
                mode: FileMode::Blob,
            }
        }

        fn executable(&self, path: &str, content: &[u8]) -> TreeEntry {
            TreeEntry {
                mode: FileMode::BlobExecutable,
                ..self.entry(path, content)
            }
        }

        fn render(&self, entries: &[TreeEntry], context: &Context) -> Vec<Rendered> {
            render_entries(
                &self.repo,
                entries,
                context,
                no_partials(),
                Undefined::Lenient,
            )
            .unwrap()
        }

        fn tree(&self, entries: &[TreeEntry], context: &Context) -> Oid {
            render_tree(
                &self.repo,
                &self.repo,
                entries,
                context,
                no_partials(),
                Undefined::Lenient,
            )
            .unwrap()
        }
    }

    fn context() -> Context {
        let mut context = Context::new();
        context.set_answer("project_name", Value::String("Demo".into()));
        context.set_answer("ci", Value::Bool(true));
        context.set_computed("package_name", Value::String("demo".into()));
        context
    }

    #[test]
    fn public_tree_writes_reject_unsafe_and_duplicate_paths() {
        let f = Fixture::new();
        let mut files = f.render(&[f.entry("safe", b"bytes")], &context());
        for path in [
            ".git/config",
            "nested/.GIT/config",
            "bad\0name",
            "C:drive/file",
        ] {
            files[0].path = path.into();
            assert!(matches!(
                write_tree(&f.repo, &files),
                Err(RenderError::EscapesTree { .. })
            ));
        }
        files[0].path = "safe".into();
        files.push(files[0].clone());
        assert!(matches!(
            write_tree(&f.repo, &files),
            Err(RenderError::Collision { .. })
        ));
    }

    #[test]
    fn a_jinja_file_is_rendered_and_loses_its_suffix() {
        let f = Fixture::new();
        let entries = [f.entry("README.md.jinja", b"# {{ project_name }}\n")];

        let rendered = f.render(&entries, &context());

        assert_eq!(rendered.len(), 1);
        assert_eq!(rendered[0].path, "README.md");
        assert_eq!(rendered[0].content, b"# Demo\n");
    }

    /// GitHub Actions files are full of `${{ }}`. A tool that rendered every
    /// file would mangle them, which is why only `.jinja` is rendered.
    #[test]
    fn a_non_jinja_file_is_copied_byte_for_byte() {
        let f = Fixture::new();
        let workflow = b"run: echo ${{ github.sha }}\n";
        let entries = [f.entry(".github/workflows/ci.yml", workflow)];

        let rendered = f.render(&entries, &context());

        assert_eq!(rendered[0].path, ".github/workflows/ci.yml");
        assert_eq!(rendered[0].content, workflow);
    }

    #[test]
    fn only_the_final_jinja_suffix_is_stripped() {
        let f = Fixture::new();
        let entries = [f.entry("a.jinja.jinja", b"x")];
        assert_eq!(f.render(&entries, &context())[0].path, "a.jinja");
    }

    #[test]
    fn a_templated_path_segment_is_rendered() {
        let f = Fixture::new();
        let entries = [f.entry(
            "src/{{ package_name }}/mod.rs.jinja",
            b"// {{ project_name }}",
        )];

        let rendered = f.render(&entries, &context());

        assert_eq!(rendered[0].path, "src/demo/mod.rs");
        assert_eq!(rendered[0].content, b"// Demo");
    }

    /// A segment rendering empty is how a template makes a whole subtree
    /// conditional.
    #[test]
    fn a_segment_rendering_empty_skips_the_entry() {
        let f = Fixture::new();
        let mut context = context();
        context.set_answer("ci", Value::Bool(false));

        let entries = [
            f.entry("{% if ci %}.github{% endif %}/workflows/ci.yml", b"jobs:"),
            f.entry("README.md", b"keep"),
        ];

        let rendered = f.render(&entries, &context);

        assert_eq!(rendered.len(), 1);
        assert_eq!(rendered[0].path, "README.md");
    }

    #[test]
    fn a_conditional_subtree_is_kept_when_the_condition_holds() {
        let f = Fixture::new();
        let entries = [f.entry("{% if ci %}.github{% endif %}/workflows/ci.yml", b"jobs:")];

        let rendered = f.render(&entries, &context());

        assert_eq!(rendered[0].path, ".github/workflows/ci.yml");
    }

    /// A directory segment rendering to `.` is transparent: dropped, but
    /// unlike an empty segment it does not skip anything beneath it — this is
    /// what lets one subtree serve a variable-depth layout.
    #[test]
    fn a_transparent_segment_flattens_into_its_parent() {
        let f = Fixture::new();
        let mut context = Context::new();
        context.set_answer("use_mid", Value::Bool(false));

        let entries = [f.entry(
            "{% if use_mid %}mid{% else %}.{% endif %}/leaf.txt",
            b"hello",
        )];

        let rendered = f.render(&entries, &context);

        assert_eq!(rendered[0].path, "leaf.txt");
    }

    #[test]
    fn the_same_segment_keeps_the_directory_when_its_condition_holds() {
        let f = Fixture::new();
        let mut context = Context::new();
        context.set_answer("use_mid", Value::Bool(true));

        let entries = [f.entry(
            "{% if use_mid %}mid{% else %}.{% endif %}/leaf.txt",
            b"hello",
        )];

        let rendered = f.render(&entries, &context);

        assert_eq!(rendered[0].path, "mid/leaf.txt");
    }

    /// A file's own name has no "above" to promote to — allowing `.` there
    /// would let a file's name vanish and land at the path of what should
    /// have been its own parent directory.
    #[test]
    fn a_transparent_marker_on_the_files_own_name_still_escapes_the_tree() {
        let f = Fixture::new();
        let mut context = Context::new();
        context.set_answer("named", Value::Bool(false));

        let error = render_entries(
            &f.repo,
            &[f.entry("dir/{% if named %}name{% else %}.{% endif %}", b"x")],
            &context,
            no_partials(),
            Undefined::Lenient,
        )
        .unwrap_err();

        std::assert_matches!(error, RenderError::EscapesTree { .. }, "{error:?}");
    }

    /// Two differently-named transparent directories flattening onto the same
    /// leaf name still collide — transparency changes where a file lands, not
    /// whether two files can land in the same place.
    #[test]
    fn two_entries_flattened_to_the_same_path_still_collide() {
        let f = Fixture::new();
        let mut context = Context::new();
        context.set_answer("use_a", Value::Bool(false));
        context.set_answer("use_b", Value::Bool(false));

        let error = render_entries(
            &f.repo,
            &[
                f.entry("{% if use_a %}a{% else %}.{% endif %}/leaf.txt", b"x"),
                f.entry("{% if use_b %}b{% else %}.{% endif %}/leaf.txt", b"y"),
            ],
            &context,
            no_partials(),
            Undefined::Lenient,
        )
        .unwrap_err();

        std::assert_matches!(error, RenderError::Collision { .. }, "{error:?}");
    }

    /// A template repository is untrusted input, and `..` in a rendered path is
    /// a request to write outside the tree.
    #[test]
    fn a_path_that_would_escape_the_tree_is_refused() {
        let f = Fixture::new();
        let mut context = Context::new();
        context.set_answer("evil", Value::String("..".into()));

        let error = render_entries(
            &f.repo,
            &[f.entry("{{ evil }}/x", b"x")],
            &context,
            no_partials(),
            Undefined::Lenient,
        )
        .unwrap_err();

        std::assert_matches!(error, RenderError::EscapesTree { .. }, "{error:?}");
    }

    /// The real danger was never `/` — it's `..` and a backslash. Once those
    /// are checked per resulting piece, a rendered value fanning out across
    /// `/` is exactly as safe as a literal directory of the same name.
    #[test]
    fn a_segment_rendering_multiple_pieces_fans_out_into_real_directories() {
        let f = Fixture::new();
        let mut context = Context::new();
        context.set_answer("value", Value::String("a/b".into()));

        let rendered = f.render(&[f.entry("{{ value }}/x", b"x")], &context);

        assert_eq!(rendered[0].path, "a/b/x");
    }

    /// A fanned-out piece is validated exactly like any other segment — `..`
    /// still escapes the tree no matter where in the split it lands.
    #[test]
    fn a_fanned_out_piece_equal_to_parent_dir_still_escapes_the_tree() {
        let f = Fixture::new();
        let mut context = Context::new();
        context.set_answer("evil", Value::String("a/../b".into()));

        let error = render_entries(
            &f.repo,
            &[f.entry("{{ evil }}/x", b"x")],
            &context,
            no_partials(),
            Undefined::Lenient,
        )
        .unwrap_err();

        std::assert_matches!(error, RenderError::EscapesTree { .. }, "{error:?}");
    }

    /// A trailing separator on a directory segment is an artifact, not a
    /// signal — dropped like any other empty piece, not an escape.
    #[test]
    fn a_trailing_separator_on_a_directory_segment_is_dropped() {
        let f = Fixture::new();
        let mut context = Context::new();
        context.set_answer("value", Value::String("a/".into()));

        let rendered = f.render(&[f.entry("{{ value }}/x", b"x")], &context);

        assert_eq!(rendered[0].path, "a/x");
    }

    /// The same trailing separator on the file's own name is different: the
    /// basename has no "above" to promote its content to, so it still
    /// escapes the tree there.
    #[test]
    fn a_trailing_separator_on_the_files_own_name_still_escapes_the_tree() {
        let f = Fixture::new();
        let mut context = Context::new();
        context.set_answer("value", Value::String("name/".into()));

        let error = render_entries(
            &f.repo,
            &[f.entry("dir/{{ value }}", b"x")],
            &context,
            no_partials(),
            Undefined::Lenient,
        )
        .unwrap_err();

        std::assert_matches!(error, RenderError::EscapesTree { .. }, "{error:?}");
    }

    /// `.` is transparent wherever it lands in a fanned-out value, not only
    /// when it is the whole segment.
    #[test]
    fn a_dot_piece_in_the_middle_of_a_fanned_out_value_is_dropped() {
        let f = Fixture::new();
        let mut context = Context::new();
        context.set_answer("value", Value::String("a/./b".into()));

        let rendered = f.render(&[f.entry("{{ value }}/x", b"x")], &context);

        assert_eq!(rendered[0].path, "a/b/x");
    }

    /// Rendering a PNG would corrupt it, and the corruption would be silent.
    #[test]
    fn a_binary_file_is_copied_even_when_named_jinja() {
        let f = Fixture::new();
        let png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0d{{ project_name }}";
        let entries = [f.entry("logo.png.jinja", png)];

        let rendered = f.render(&entries, &context());

        assert_eq!(rendered[0].path, "logo.png");
        assert_eq!(rendered[0].content, png, "binary content must be untouched");
    }

    #[test]
    fn the_executable_bit_is_preserved() {
        let f = Fixture::new();
        let entries = [
            f.executable(
                "scripts/build.sh.jinja",
                b"#!/bin/sh\necho {{ project_name }}\n",
            ),
            f.entry("README.md", b"x"),
        ];

        let rendered = f.render(&entries, &context());

        let script = rendered
            .iter()
            .find(|r| r.path == "scripts/build.sh")
            .unwrap();
        let readme = rendered.iter().find(|r| r.path == "README.md").unwrap();
        assert_eq!(script.mode, FileMode::BlobExecutable);
        assert_eq!(readme.mode, FileMode::Blob);
    }

    /// A tool that normalised line endings would produce different trees on
    /// Windows and Linux from the same template.
    #[test]
    fn line_endings_are_never_translated() {
        let f = Fixture::new();
        let entries = [
            f.entry("crlf.txt", b"a\r\nb\r\n"),
            f.entry("crlf.txt.jinja", b"{{ project_name }}\r\nx\r\n"),
        ];

        let rendered = render_entries(
            &f.repo,
            &entries[..1],
            &context(),
            no_partials(),
            Undefined::Lenient,
        );
        assert_eq!(rendered.unwrap()[0].content, b"a\r\nb\r\n");

        let rendered = render_entries(
            &f.repo,
            &entries[1..],
            &context(),
            no_partials(),
            Undefined::Lenient,
        );
        assert_eq!(rendered.unwrap()[0].content, b"Demo\r\nx\r\n");
    }

    #[test]
    fn output_is_ordered_by_path_regardless_of_input_order() {
        let f = Fixture::new();
        let entries = [
            f.entry("z.txt", b"z"),
            f.entry("a.txt", b"a"),
            f.entry("m/b.txt", b"b"),
        ];

        let paths: Vec<_> = f
            .render(&entries, &context())
            .into_iter()
            .map(|r| r.path)
            .collect();

        assert_eq!(paths, ["a.txt", "m/b.txt", "z.txt"]);
    }

    #[test]
    fn two_templates_rendering_to_one_path_is_an_error() {
        let f = Fixture::new();
        let mut context = Context::new();
        context.set_answer("name", Value::String("same".into()));

        let error = render_entries(
            &f.repo,
            &[f.entry("{{ name }}.txt", b"a"), f.entry("same.txt", b"b")],
            &context,
            no_partials(),
            Undefined::Lenient,
        )
        .unwrap_err();

        std::assert_matches!(error, RenderError::Collision { .. }, "{error:?}");
    }

    #[test]
    fn a_failing_template_names_the_file_it_came_from() {
        let f = Fixture::new();
        let error = render_entries(
            &f.repo,
            &[f.entry("bad.md.jinja", b"{{ 'x' | no_such_filter }}")],
            &context(),
            no_partials(),
            Undefined::Lenient,
        )
        .unwrap_err();

        match error {
            RenderError::Content { path, .. } => assert_eq!(path, "bad.md.jinja"),
            other => panic!("expected a content error, got {other:?}"),
        }
    }

    /// The guarantee the whole ref model rests on: identical inputs, identical
    /// tree. A rendering that varied would commit on every run.
    #[test]
    fn rendering_the_same_inputs_twice_produces_the_same_tree() {
        let f = Fixture::new();
        let entries = [
            f.entry("README.md.jinja", b"# {{ project_name }}\n"),
            f.entry(
                "src/{{ package_name }}/mod.rs.jinja",
                b"// {{ package_name }}",
            ),
            f.executable("run.sh", b"#!/bin/sh\n"),
            f.entry("logo.png", b"\x89PNG\x00\x01\x02"),
        ];

        let first = f.tree(&entries, &context());
        let second = f.tree(&entries, &context());

        assert_eq!(first, second);
    }

    #[test]
    fn a_different_answer_produces_a_different_tree() {
        let f = Fixture::new();
        let entries = [f.entry("README.md.jinja", b"# {{ project_name }}\n")];

        let first = f.tree(&entries, &context());

        let mut other = context();
        other.set_answer("project_name", Value::String("Other".into()));
        let second = f.tree(&entries, &other);

        assert_ne!(first, second);
    }

    #[test]
    fn an_empty_template_renders_to_an_empty_tree() {
        let f = Fixture::new();
        let tree = f.tree(&[], &context());
        assert!(f.repo.list_tree(tree).unwrap().is_empty());
    }

    #[test]
    fn binary_detection_only_looks_at_the_start_of_a_file() {
        assert!(!is_binary(b"plain text"));
        assert!(is_binary(b"text\x00more"));
        // A NUL beyond the sniff window is not detected, which matches Git and
        // keeps the check bounded on large files.
        let mut late = vec![b'a'; BINARY_SNIFF_LEN + 10];
        late.push(0);
        assert!(!is_binary(&late));
    }

    /// Fixture helpers for the loader: a template tree with files both inside
    /// and outside the render root.
    impl Fixture {
        /// Build a tree from `path -> content` pairs and collect its partials.
        fn partials(&self, root: &str, files: &[(&str, &[u8])]) -> Partials {
            let entries: Vec<TreeEntry> = files
                .iter()
                .map(|(path, content)| self.entry(path, content))
                .collect();
            let tree = self.repo.build_tree(&entries).unwrap();
            collect_partials(&self.repo, tree, root).unwrap()
        }

        fn render_with(
            &self,
            entries: &[TreeEntry],
            context: &Context,
            partials: &Arc<Partials>,
        ) -> Result<Vec<Rendered>, RenderError> {
            render_entries(&self.repo, entries, context, partials, Undefined::Lenient)
        }
    }

    #[test]
    fn a_macro_imported_from_outside_the_root_is_expanded() {
        let f = Fixture::new();
        let partials = Arc::new(f.partials(
            "template",
            &[
                (
                    "macros.jinja",
                    b"{% macro title(name) %}# {{ name }}{% endmacro %}",
                ),
                ("template/README.md.jinja", b"unused"),
            ],
        ));

        let rendered = f
            .render_with(
                &[f.entry(
                    "README.md.jinja",
                    b"{% import 'macros.jinja' as m %}{{ m.title(project_name) }}\n",
                )],
                &context(),
                &partials,
            )
            .unwrap();

        assert_eq!(rendered[0].path, "README.md");
        assert_eq!(rendered[0].content, b"# Demo\n");
    }

    #[test]
    fn a_partial_in_a_subdirectory_is_named_by_its_full_path() {
        let f = Fixture::new();
        let partials = Arc::new(f.partials(
            "template",
            &[(
                "macros/rust.jinja",
                b"{% macro crate_name(n) %}{{ n }}-rs{% endmacro %}",
            )],
        ));

        let rendered = f
            .render_with(
                &[f.entry(
                    "Cargo.toml.jinja",
                    b"{% import 'macros/rust.jinja' as m %}{{ m.crate_name(package_name) }}",
                )],
                &context(),
                &partials,
            )
            .unwrap();

        assert_eq!(rendered[0].content, b"demo-rs");
    }

    /// Partials live outside the render root, so the tree walk — which only
    /// ever sees the root subtree — cannot emit one. This pins the property
    /// that makes the whole design need no skip rule.
    #[test]
    fn a_partial_is_not_written_into_the_rendered_tree() {
        let f = Fixture::new();
        let partials = Arc::new(f.partials(
            "template",
            &[
                ("macros.jinja", b"{% macro x() %}x{% endmacro %}"),
                ("template/README.md.jinja", b"hello"),
            ],
        ));
        assert_eq!(partials.names().collect::<Vec<_>>(), ["macros.jinja"]);

        // The entries the walk is given are the *root subtree*, already
        // relative to the root — `macros.jinja` is simply not among them.
        let rendered = f
            .render_with(
                &[f.entry("README.md.jinja", b"hello")],
                &context(),
                &partials,
            )
            .unwrap();

        assert_eq!(
            rendered.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(),
            ["README.md"]
        );
    }

    #[test]
    fn a_jinja_file_inside_the_root_is_not_a_partial() {
        let f = Fixture::new();
        let partials = f.partials(
            "template",
            &[
                ("macros.jinja", b"outside"),
                ("template/nested.jinja", b"inside"),
                ("template/deep/nested.jinja", b"inside"),
            ],
        );

        assert_eq!(partials.names().collect::<Vec<_>>(), ["macros.jinja"]);
    }

    /// A non-`.jinja` file outside the root is not loadable. Reading data files
    /// is what `[data]` is for, and it knows how to parse them.
    #[test]
    fn a_non_jinja_file_outside_the_root_is_not_a_partial() {
        let f = Fixture::new();
        let partials = f.partials(
            "template",
            &[
                ("template.toml", b"name = 'demo'"),
                ("data/licenses.toml", b"ids = []"),
                ("README.md", b"the template's own readme"),
            ],
        );

        assert!(partials.is_empty());
    }

    /// What the author does not already know is which names *do* exist —
    /// nearly always a typo, or a path written relative to the render root.
    #[test]
    fn an_unknown_import_names_the_partials_that_do_exist() {
        let f = Fixture::new();
        let partials = Arc::new(f.partials(
            "template",
            &[("macros.jinja", b"x"), ("macros/rust.jinja", b"y")],
        ));

        let error = f
            .render_with(
                &[f.entry("README.md.jinja", b"{% import 'marcos.jinja' as m %}")],
                &context(),
                &partials,
            )
            .unwrap_err();

        let message = format!("{:?}", miette::Report::new(error));
        assert!(message.contains("marcos.jinja"), "{message}");
        assert!(
            message.contains("macros.jinja, macros/rust.jinja"),
            "{message}"
        );
    }

    #[test]
    fn importing_from_a_template_with_no_partials_says_so() {
        let f = Fixture::new();
        let error = f
            .render_with(
                &[f.entry("README.md.jinja", b"{% import 'macros.jinja' as m %}")],
                &context(),
                no_partials(),
            )
            .unwrap_err();

        let message = format!("{:?}", miette::Report::new(error));
        assert!(message.contains("defines no partials"), "{message}");
    }

    #[test]
    fn a_partial_that_is_not_utf8_is_rejected_by_name() {
        let f = Fixture::new();
        let entries = [f.entry("macros.jinja", b"\xff\xfe not text")];
        let tree = f.repo.build_tree(&entries).unwrap();

        let error = collect_partials(&f.repo, tree, "template").unwrap_err();

        std::assert_matches!(
            error,
            RenderError::PartialNotUtf8 { ref path } if path == "macros.jinja"
        );
    }

    /// Invariant 2. A loader is a new source of inputs, so it gets its own
    /// determinism test rather than relying on the one above.
    #[test]
    fn rendering_with_the_same_partials_twice_produces_the_same_tree() {
        let f = Fixture::new();
        let partials = Arc::new(f.partials(
            "template",
            &[(
                "macros.jinja",
                b"{% macro title(name) %}# {{ name }}{% endmacro %}",
            )],
        ));
        let entries = [f.entry(
            "README.md.jinja",
            b"{% import 'macros.jinja' as m %}{{ m.title(project_name) }}\n",
        )];

        let first = render_tree(
            &f.repo,
            &f.repo,
            &entries,
            &context(),
            &partials,
            Undefined::Lenient,
        )
        .unwrap();
        let second = render_tree(
            &f.repo,
            &f.repo,
            &entries,
            &context(),
            &partials,
            Undefined::Lenient,
        )
        .unwrap();

        assert_eq!(first, second);
    }

    /// Changing a partial must change the tree, or `update` would produce no
    /// commit for a real change to the template.
    #[test]
    fn changing_a_partial_changes_the_rendered_tree() {
        let f = Fixture::new();
        let entries = [f.entry(
            "README.md.jinja",
            b"{% import 'macros.jinja' as m %}{{ m.title(project_name) }}\n",
        )];

        let before = Arc::new(f.partials(
            "template",
            &[(
                "macros.jinja",
                b"{% macro title(name) %}# {{ name }}{% endmacro %}",
            )],
        ));
        let after = Arc::new(f.partials(
            "template",
            &[(
                "macros.jinja",
                b"{% macro title(name) %}## {{ name }}{% endmacro %}",
            )],
        ));

        assert_ne!(
            render_tree(
                &f.repo,
                &f.repo,
                &entries,
                &context(),
                &before,
                Undefined::Lenient
            )
            .unwrap(),
            render_tree(
                &f.repo,
                &f.repo,
                &entries,
                &context(),
                &after,
                Undefined::Lenient
            )
            .unwrap(),
        );
    }

    /// `{% include %}` shares the loader with `{% import %}`, so it resolves
    /// against the same set and needs no separate machinery.
    #[test]
    fn include_resolves_against_the_same_partials_as_import() {
        let f = Fixture::new();
        let partials =
            Arc::new(f.partials("template", &[("header.jinja", b"# {{ project_name }}")]));

        let rendered = f
            .render_with(
                &[f.entry("README.md.jinja", b"{% include 'header.jinja' %}\n")],
                &context(),
                &partials,
            )
            .unwrap();

        assert_eq!(rendered[0].content, b"# Demo\n");
    }
}
