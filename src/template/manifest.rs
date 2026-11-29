//! The `template.toml` manifest.

use std::collections::BTreeMap;

use indexmap::IndexMap;
use miette::{Diagnostic, NamedSource, SourceSpan};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{Question, Value, is_expression};

/// The manifest's filename, at the template repository root.
pub const MANIFEST_NAME: &str = "template.toml";

/// The subdirectory rendered when the manifest does not say otherwise.
///
/// Only this subtree is rendered, so a template repository can carry its own
/// README, LICENSE and CI without them being rendered into every project.
pub const DEFAULT_ROOT: &str = "template";

/// Every key `template.toml` accepts at the top level, sorted.
///
/// Exists so `lint` can name the keys a table header can silently absorb —
/// in TOML a bare key written after `[computed]` belongs to it — without
/// keeping a second copy of the schema. Pinned to [`Manifest`] by
/// `the_top_level_key_list_matches_the_schema`, so a new field fails a test
/// rather than quietly leaving the rule half blind.
pub const TOP_LEVEL_KEYS: &[&str] = &[
    "compose",
    "computed",
    "data",
    "description",
    "extends",
    "files",
    "minimum_version",
    "name",
    "note",
    "note_file",
    "questions",
    "remotes",
    "root",
    "strict",
];

/// Errors from loading a manifest.
#[derive(Debug, Error, Diagnostic)]
pub enum ManifestError {
    /// The template repository has no manifest.
    #[error("`{origin}` has no {MANIFEST_NAME}")]
    #[diagnostic(
        code(tpl::manifest::missing),
        help("a template is a Git repository with a `template.toml` at its root")
    )]
    Missing {
        /// The template source.
        // Not named `source`: thiserror reserves that name for `#[source]`.
        origin: String,
    },

    /// The manifest is not valid TOML, or does not match the schema.
    #[error("invalid {MANIFEST_NAME}: {message}")]
    #[diagnostic(code(tpl::manifest::parse))]
    Parse {
        /// The parser's message.
        message: String,
        #[source_code]
        /// The manifest, for the diagnostic snippet.
        src: NamedSource<String>,
        #[label("here")]
        /// Where in it the parser gave up.
        span: SourceSpan,
    },

    /// A question and a computed value share a name.
    #[error("`{name}` is declared both as a question and as a computed value")]
    #[diagnostic(
        code(tpl::manifest::name_collision),
        help(
            "answers and computed values share one namespace, so a template cannot tell them apart. Rename one."
        )
    )]
    NameCollision {
        /// The colliding name.
        name: String,
    },

    /// A choice question has neither `choices` nor `choices_from`, or has both.
    #[error("question `{name}`: {reason}")]
    #[diagnostic(code(tpl::manifest::invalid_question))]
    InvalidQuestion {
        /// The question's name.
        name: String,
        /// What is wrong with it.
        reason: String,
    },

    /// Both note forms are declared.
    #[error("`note` and `note_file` are mutually exclusive")]
    #[diagnostic(
        code(tpl::manifest::conflicting_note),
        help(
            "keep one. `note_file` names a path in the template repository, \
             read once and shown after `init`; `note` is a literal, and is \
             better for a single line."
        )
    )]
    ConflictingNote,

    /// A declared remote is unusable.
    #[error("remote `{name}`: {reason}")]
    #[diagnostic(
        code(tpl::manifest::invalid_remote),
        help("a remote is `<name> = \"<url>\"` under `[remotes]`; the URL may be an expression")
    )]
    InvalidRemote {
        /// The remote's name, as written.
        name: String,
        /// What is wrong with it.
        reason: String,
    },

    /// An `[extends]` declaration is unusable.
    #[error("`[extends]`: {reason}")]
    #[diagnostic(
        code(tpl::manifest::invalid_extends),
        help(
            "`[extends]` needs `source` and `rev`; `rev` must name a tag or a commit, never a branch (ADR-034)"
        )
    )]
    InvalidExtends {
        /// What is wrong with it.
        reason: String,
    },

    /// A sibling template declaration cannot be resolved from a recorded answer.
    #[error("`[[compose]]`: {reason}")]
    #[diagnostic(
        code(tpl::manifest::invalid_compose),
        help("supply a source, ref and a `from` naming a list question")
    )]
    InvalidCompose {
        /// The malformed declaration.
        reason: String,
    },

    /// A name is declared as different kinds by different layers of a chain.
    #[error("`{name}` is declared as a {this} here and a {other} by another layer in the chain")]
    #[diagnostic(
        code(tpl::manifest::extends_kind_collision),
        help(
            "answers, computed values and data sources share one namespace across the whole `[extends]` chain"
        )
    )]
    ExtendsKindCollision {
        /// The colliding name.
        name: String,
        /// The kind this layer declares it as.
        this: String,
        /// The kind another layer in the chain declares it as.
        other: String,
    },
}

/// A declared data source.
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DataSourceDecl {
    /// Where the data comes from. May be an expression.
    pub source: String,

    /// `template`, `local`, `remote` or `git`. Inferred from `source` when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,

    /// The reference a `git` source is read at — branch, tag or SHA. May be an
    /// expression.
    //
    // `reference`, not `ref`: `ref` is a Rust keyword, and the one-name-per-
    // concept rule reserves `revision` for the resolved `Oid`. The TOML key
    // stays `ref`, because that is what a template author writes.
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,

    /// The path inside a `git` source's repository. May be an expression.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,

    /// `toml`, `json`, `yaml` or `yml`. Inferred from the extension when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,

    /// The expected sha256 of the raw bytes, as 64 hexadecimal characters.
    /// Uppercase hex and surrounding whitespace are accepted and normalized.
    ///
    /// A mismatch is an error, never a warning: the point of a pin is that the
    /// render stops rather than producing a plausible tree from content the
    /// template did not vouch for. Chiefly for remote sources, but accepted on
    /// any kind — a rule that applied to only one kind would cost more to
    /// explain than the check costs to run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

impl DataSourceDecl {
    /// The location this declaration names, before anything is evaluated.
    ///
    /// `repo@ref:path` when the explicit triple is used, and the bare `source`
    /// otherwise. One producer, so the confirmation prompt, the cache key, the
    /// provenance trailer and every error's `location:` cannot come to
    /// disagree about what a source is.
    pub fn declared_location(&self) -> String {
        match (&self.reference, &self.path) {
            (Some(reference), Some(path)) => format!("{}@{reference}:{path}", self.source),
            // A half-declared triple is refused at load time; showing what was
            // actually written is more use here than inventing the missing half.
            _ => self.source.clone(),
        }
    }
}

/// A declared parent template. See `docs/architecture/adr/034-template-inheritance.md`.
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtendsDecl {
    /// Any Git URL, or a path on this machine — the same shape as the
    /// top-level `--source`.
    pub source: String,

    /// The revision the parent is pinned to. Required: there is no default
    /// meaning "the parent's default branch", because that default branch is
    /// itself unpinned, and an unpinned parent breaks invariant 2. Must
    /// resolve to a tag or a commit; a branch is rejected at resolve time,
    /// once the parent repository can actually be asked which kind it is.
    pub rev: String,

    /// Paths to drop from the merge, relative to the *parent's own repository
    /// root* — not the render root, so a partial (which lives outside it) can
    /// be removed too.
    ///
    /// Checked against the parent's own tree at resolve time: removing a path
    /// the parent does not have is an error, or a rename upstream would
    /// silently resurrect a file the child spent a release removing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remove: Vec<String>,
}

/// Render a child template once per ID in an ordered list answer.
///
/// Unlike `[extends]`, composition adds independent module trees; it never overrides parent files or shares their
/// question namespace. Each instance receives `module_name` and `module_path` explicitly and is rendered with its
/// own defaults, so source and integration skeletons remain independently usable.
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComposeDecl {
    /// Template repository URL or local path.
    pub source: String,
    /// A branch, tag or commit; its resolved SHA is recorded with the project at each rendering.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Name of a list question containing module IDs; an empty list renders no children.
    pub from: String,
    /// Repository-relative directory under which each child ID is rendered; defaults to `modules`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

fn valid_compose_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 240
        && path.split('/').all(|segment| {
            !segment.is_empty()
                && !matches!(segment, "." | "..")
                && !segment.eq_ignore_ascii_case(".git")
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        })
}

impl ExtendsDecl {
    /// Checks that do not need the parent repository.
    fn validate(&self) -> Result<(), ManifestError> {
        if self.source.trim().is_empty() {
            return Err(ManifestError::InvalidExtends {
                reason: "`source` is empty".into(),
            });
        }
        if self.rev.trim().is_empty() {
            return Err(ManifestError::InvalidExtends {
                reason: "`rev` is empty".into(),
            });
        }
        if self.remove.iter().any(|path| path.trim().is_empty()) {
            return Err(ManifestError::InvalidExtends {
                reason: "`remove` contains an empty path".into(),
            });
        }
        Ok(())
    }
}

/// Per-output-file policy, separate from source discovery.
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileDecl {
    /// Capture this output path once, then preserve its initialized Git entry.
    #[serde(default)]
    pub once: bool,
}

/// The parsed `template.toml`.
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    /// The template's name.
    pub name: String,

    /// The oldest engine that can interpret this layer, checked before evaluation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_version: Option<semver::Version>,

    /// One-line summary shown by `questions` and exposed as `template.description`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    /// The subdirectory that gets rendered.
    #[serde(default = "default_root")]
    pub root: String,

    /// Fail on an undeclared name in a rendered file, rather than rendering it
    /// to an empty string.
    ///
    /// MiniJinja is lenient by default, which means `{{ typo }}` produces
    /// nothing and the command succeeds — leaving a `Cargo.toml` with
    /// `name = ""` that parses, or a workflow with `runs-on: ` that is valid
    /// YAML. A manifest expression with the same typo is a hard error before
    /// the first prompt; a file body was not, and the asymmetry is not
    /// defensible once noticed.
    ///
    /// Opt-in for now: `git tpl lint` reports the same names as warnings, so
    /// that the default flipping in a later release is a change template
    /// authors have already been told about. See ADR-014.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strict: Option<bool>,

    /// Declared data sources, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub data: BTreeMap<String, DataSourceDecl>,

    /// The questions, in declaration order.
    ///
    /// Order is preserved because it breaks ties in the dependency sort — two
    /// questions that do not depend on each other are asked in the order they
    /// were written, which is the only ordering a template author controls.
    #[serde(default)]
    pub questions: IndexMap<String, Question>,

    /// Computed values, by name. Each is an expression or a literal value.
    ///
    /// A `Value` rather than a `String` so that a constant shared between files
    /// — `line_length = 100` — is written as itself. The same rule as a
    /// question's `default`, and for the same reason: forcing `"{{ 100 }}"`
    /// reads as a workaround because it is one. See [`computed_expression`].
    ///
    /// `IndexMap`, not `BTreeMap`: declaration order breaks ties in the
    /// dependency sort.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub computed: IndexMap<String, Value>,

    /// A note shown to the user once, after `init`. May be an expression.
    ///
    /// The one thing a template could not previously do: say anything at all.
    /// A template that renders a `scripts/bootstrap.sh` had no way to mention
    /// it, which is most of what motivated the post-render tasks declined in
    /// ADR-019.
    ///
    /// A literal, and so bounded by what fits comfortably in a TOML string.
    /// [`Self::note_file`] is the choice for anything longer.
    ///
    /// Not named `message`: `message` is already a *question's* key, the one
    /// that explains its `pattern`. TOML being what it is, a top-level
    /// `message =` written after any table would silently become that
    /// question's, which is a mistake nothing could diagnose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,

    /// A path in the *template repository* whose content is shown after `init`.
    ///
    /// Repository-root-relative, like a partial and unlike a rendered file —
    /// the note is read from the template, never written into the project. A
    /// note is guidance, and a template that wants a durable file renders one
    /// and says so in the note.
    ///
    /// Rendered if and only if the path ends in `.jinja`, which is the same
    /// rule the renderer applies to files. The path itself may be an
    /// expression, so a template can choose its note by the answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note_file: Option<String>,

    /// Git remotes to add on `init`, by name. URLs may be expressions.
    ///
    /// Not to be confused with a `remote` *data source*, which is an HTTP URL
    /// the loader reads. These are Git remotes, added through `GitBackend` —
    /// never fetched and never pushed.
    ///
    /// An `IndexMap`, so the order they are added and reported in is the order
    /// they were written: the only ordering a template author controls, and one
    /// a `BTreeMap` would silently replace with alphabetical.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub remotes: IndexMap<String, String>,

    /// A parent template this one extends. See ADR-034.
    ///
    /// `minimum_version` is checked independently for every layer.
    /// `name`, `description`, `root`, `strict`, `note` and `note_file` are
    /// never inherited — each layer's own manifest is authoritative for them.
    /// `questions`, `computed`, `data` and `remotes` merge with the parent's,
    /// by name; an entry a child redeclares replaces the parent's entirely.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extends: Option<ExtendsDecl>,
    /// Pinned sibling templates to render below this project's root.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub compose: Vec<ComposeDecl>,
    /// Policies keyed by final output path expressions, independent of the source root.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, FileDecl>,
}

fn default_root() -> String {
    DEFAULT_ROOT.to_string()
}

impl Manifest {
    /// Parse a manifest and validate what can be validated without a context.
    pub fn parse(text: &str, name: &str) -> Result<Self, ManifestError> {
        let manifest: Self = toml::from_str(text).map_err(|error| {
            let span = error
                .span()
                .map(|s| SourceSpan::from(s.start..s.end))
                .unwrap_or_else(|| SourceSpan::from(0..0));
            ManifestError::Parse {
                message: error.message().to_string(),
                src: NamedSource::new(name, text.to_string()),
                span,
            }
        })?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Checks that do not need a resolved context.
    ///
    /// Run at load time so a broken manifest fails before any prompt appears,
    /// rather than after the user has answered six questions.
    fn validate(&self) -> Result<(), ManifestError> {
        // One note, or none. A manifest declaring both is not ambiguous by
        // accident — it is a `note` that was moved into a file and left
        // behind, and picking one silently would show the stale half.
        if self.note.is_some() && self.note_file.is_some() {
            return Err(ManifestError::ConflictingNote);
        }

        for (name, url) in &self.remotes {
            // Checked at load time because the failure is otherwise discovered
            // after the render, after the merge, at the very last step of an
            // `init` that has already written to the user's repository.
            if name.trim().is_empty() {
                return Err(ManifestError::InvalidRemote {
                    name: name.clone(),
                    reason: "a remote needs a name".into(),
                });
            }
            if url.trim().is_empty() {
                return Err(ManifestError::InvalidRemote {
                    name: name.clone(),
                    reason: "the URL is empty".into(),
                });
            }
            // Git's own restriction, applied here so that the diagnostic names
            // the manifest rather than surfacing from libgit2 at the end of an
            // `init`.
            if name.contains(['/', ' ', '\t']) {
                return Err(ManifestError::InvalidRemote {
                    name: name.clone(),
                    reason: "a remote name may not contain a slash or whitespace".into(),
                });
            }
        }

        for name in self.computed.keys() {
            if self.questions.contains_key(name) {
                return Err(ManifestError::NameCollision { name: name.clone() });
            }
        }

        if let Some(extends) = &self.extends {
            extends.validate()?;
        }

        let mut composed = std::collections::HashSet::new();
        for entry in &self.compose {
            if entry.source.trim().is_empty()
                || entry.reference.trim().is_empty()
                || entry.from.trim().is_empty()
            {
                return Err(ManifestError::InvalidCompose {
                    reason: "a `[[compose]]` entry needs source, ref and from".into(),
                });
            }
            if !composed.insert(&entry.from) {
                return Err(ManifestError::InvalidCompose {
                    reason: format!(
                        "`[[compose]]` lists `{}` twice; use a separate list question for each child",
                        entry.from
                    ),
                });
            }
            if entry
                .path
                .as_deref()
                .is_some_and(|path| !valid_compose_path(path))
            {
                return Err(ManifestError::InvalidCompose {
                    reason: format!(
                        "`path` for `{}` must be a safe relative directory without empty, `.` or `..` segments",
                        entry.from
                    ),
                });
            }
            if self
                .questions
                .get(&entry.from)
                .is_some_and(|question| question.kind != super::QuestionKind::List)
                || (self.extends.is_none() && !self.questions.contains_key(&entry.from))
            {
                return Err(ManifestError::InvalidCompose {
                    reason: format!("`[[compose]]` requires a list question `{}`", entry.from),
                });
            }
        }

        for (name, question) in &self.questions {
            use super::{NumericBound, QuestionKind};
            let invalid = |reason: String| ManifestError::InvalidQuestion {
                name: name.clone(),
                reason,
            };
            // An empty-only string question cannot meaningfully collect text.
            if question.max_length == Some(0) {
                return Err(invalid("`max_length` must be greater than zero".into()));
            }
            for (lower_name, upper_name, lower, upper, kind) in [
                (
                    "min_length",
                    "max_length",
                    question.min_length,
                    question.max_length,
                    QuestionKind::String,
                ),
                (
                    "min_items",
                    "max_items",
                    question.min_items,
                    question.max_items,
                    QuestionKind::List,
                ),
                (
                    "item_min_length",
                    "item_max_length",
                    question.item_min_length,
                    question.item_max_length,
                    QuestionKind::List,
                ),
            ] {
                if (lower.is_some() || upper.is_some()) && question.kind != kind {
                    return Err(invalid(format!(
                        "`{lower_name}` and `{upper_name}` only apply to `{}` questions",
                        kind.declared_name()
                    )));
                }
                if let (Some(lower), Some(upper)) = (lower, upper)
                    && lower > upper
                {
                    return Err(invalid(format!(
                        "`{lower_name}` must not exceed `{upper_name}`"
                    )));
                }
            }
            for (field, bound) in [("min", question.min), ("max", question.max)] {
                if let Some(bound) = bound {
                    if !matches!(question.kind, QuestionKind::Integer | QuestionKind::Float) {
                        return Err(invalid(format!(
                            "`{field}` only applies to integer or float questions"
                        )));
                    }
                    if question.kind == QuestionKind::Integer
                        && !matches!(bound, NumericBound::Integer(_))
                    {
                        return Err(invalid(format!(
                            "`{field}` must be an integer for an integer question"
                        )));
                    }
                    if !bound.as_f64().is_finite() {
                        return Err(invalid(format!("`{field}` must be finite")));
                    }
                }
            }
            if let (Some(min), Some(max)) = (question.min, question.max) {
                // Integer bounds must stay exact even beyond floating-point integer precision.
                let inverted = match (min, max) {
                    (NumericBound::Integer(min), NumericBound::Integer(max)) => min > max,
                    _ => min.as_f64() > max.as_f64(),
                };
                if inverted {
                    return Err(invalid("`min` must not exceed `max`".into()));
                }
            }
            if (question.min_choices.is_some() || question.max_choices.is_some())
                && question.kind != super::QuestionKind::MultiChoice
            {
                return Err(ManifestError::InvalidQuestion {
                    name: name.clone(),
                    reason:
                        "`min_choices` and `max_choices` only apply to `multi_choice` questions"
                            .into(),
                });
            }
            if let (Some(min), Some(max)) = (question.min_choices, question.max_choices)
                && min > max
            {
                return Err(ManifestError::InvalidQuestion {
                    name: name.clone(),
                    reason: "`min_choices` must not exceed `max_choices`".into(),
                });
            }
            if let (Some(min), Some(choices)) = (question.min_choices, &question.choices)
                && min
                    > choices
                        .iter()
                        .map(|choice| &choice.value)
                        .collect::<std::collections::BTreeSet<_>>()
                        .len()
            {
                return Err(ManifestError::InvalidQuestion {
                    name: name.clone(),
                    reason: "`min_choices` exceeds the number of distinct offered choices".into(),
                });
            }
            if question.fuzzy && !question.kind.is_choice() {
                return Err(ManifestError::InvalidQuestion {
                    name: name.clone(),
                    reason: "`fuzzy` only applies to `choice` and `multi_choice` questions".into(),
                });
            }
            let has_choices = question.choices.is_some();
            let has_choices_from = question.choices_from.is_some();

            if let Some(legacy) = &question.legacy {
                if !question.kind.is_choice() {
                    return Err(invalid(
                        "`legacy` only applies to `choice` and `multi_choice` questions".into(),
                    ));
                }
                for (source, target) in legacy {
                    // Direct targets make replay idempotent, including when users skip releases.
                    if legacy.contains_key(target) {
                        return Err(invalid(format!(
                            "`legacy` maps `{source}` to another legacy source `{target}`; map every old value directly to a current choice"
                        )));
                    }
                    if let Some(choices) = &question.choices {
                        if choices.iter().any(|choice| choice.value == *source) {
                            return Err(invalid(format!(
                                "legacy source `{source}` is still offered; remove it from `choices` or remove its `legacy` mapping"
                            )));
                        }
                        if !choices.iter().any(|choice| choice.value == *target) {
                            return Err(invalid(format!(
                                "legacy target `{target}` for `{source}` is not offered; map it to a current choice value"
                            )));
                        }
                    }
                }
            }

            if question.kind.is_choice() && !has_choices && !has_choices_from {
                return Err(ManifestError::InvalidQuestion {
                    name: name.clone(),
                    reason: format!(
                        "a `{}` question needs `choices` or `choices_from`",
                        match question.kind {
                            super::QuestionKind::MultiChoice => "multi_choice",
                            _ => "choice",
                        }
                    ),
                });
            }

            if has_choices && has_choices_from {
                return Err(ManifestError::InvalidQuestion {
                    name: name.clone(),
                    reason: "`choices` and `choices_from` are mutually exclusive".into(),
                });
            }

            // An empty list can never produce a prompt, and unlike an empty
            // list arriving from `choices_from` it is knowable now. A dynamic
            // list that resolves to nothing is a legitimate runtime state and
            // skips the question; a literal `choices = []` is a mistake.
            if question.choices.as_ref().is_some_and(Vec::is_empty) {
                return Err(ManifestError::InvalidQuestion {
                    name: name.clone(),
                    reason: "`choices` is empty, so the question could never be answered".into(),
                });
            }

            if !question.kind.is_choice() && (has_choices || has_choices_from) {
                return Err(ManifestError::InvalidQuestion {
                    name: name.clone(),
                    reason: format!(
                        "`choices` only applies to `choice` and `multi_choice` questions, not `{}`",
                        question.kind.type_name()
                    ),
                });
            }

            if question.default_when_skipped {
                // Both are checked here, at load time, rather than left to
                // silently do nothing: a flag with no `when` to skip or no
                // `default` to inject is a mistake, not a no-op a template
                // author would want.
                if question.when.is_none() {
                    return Err(ManifestError::InvalidQuestion {
                        name: name.clone(),
                        reason: "`default_when_skipped` has no `when` to skip".into(),
                    });
                }
                if question.default.is_none() {
                    return Err(ManifestError::InvalidQuestion {
                        name: name.clone(),
                        reason: "`default_when_skipped` has no `default` to inject".into(),
                    });
                }
            }

            if let Some(source) = &question.default_from {
                // Everything below is rejected here rather than at prompt time:
                // a template author who wrote `env:USER` must find out on the
                // first render, not on the machine of the user who has that
                // variable set.
                if let Some(key) = source.strip_prefix(super::question::GIT_PREFIX) {
                    if key.trim().is_empty() {
                        return Err(ManifestError::InvalidQuestion {
                            name: name.clone(),
                            reason: "`default_from` has no key after `git:`".into(),
                        });
                    }
                } else if is_expression(source) {
                    validate_seed_expression(name, source)?;
                } else {
                    return Err(ManifestError::InvalidQuestion {
                        name: name.clone(),
                        reason: format!(
                            "`default_from = \"{source}\"` names no known source; \
                             it is either `git:<key>`, as in `git:user.name`, \
                             or an expression over {}, as in \
                             `{{{{ remote.name | default(dir.name) | slugify }}}}`",
                            namespace_list()
                        ),
                    });
                }

                // A seed is text. Coercing it into a boolean or a choice would
                // fail at the prompt, on one machine, for one user — the worst
                // place to discover it.
                if question.kind != super::QuestionKind::String {
                    return Err(ManifestError::InvalidQuestion {
                        name: name.clone(),
                        reason: format!(
                            "`default_from` only applies to `string` questions, not `{}`",
                            question.kind.type_name()
                        ),
                    });
                }
            }

            if let Some(pattern) = &question.pattern {
                // A pattern is checked against text. On a boolean or a choice
                // it would either never fail or always fail, and the author
                // would have to render to find out which.
                if question.kind != super::QuestionKind::String {
                    return Err(ManifestError::InvalidQuestion {
                        name: name.clone(),
                        reason: format!(
                            "`pattern` only applies to `string` questions, not `{}`",
                            question.kind.type_name()
                        ),
                    });
                }

                // Compiled now and discarded. The cost is one compile per load;
                // the alternative is a template author learning their pattern
                // does not parse from a bug report by one of their users.
                if let Err(error) = regex_lite::Regex::new(pattern) {
                    return Err(ManifestError::InvalidQuestion {
                        name: name.clone(),
                        reason: format!("`pattern` is not a valid regular expression: {error}"),
                    });
                }
            } else if question.message.is_some() {
                // Almost always a `pattern` that was renamed or deleted and a
                // `message` left behind, which would then never be shown.
                return Err(ManifestError::InvalidQuestion {
                    name: name.clone(),
                    reason: "`message` has no `pattern` to explain".into(),
                });
            }
            if let Some(pattern) = &question.item_pattern {
                if question.kind != super::QuestionKind::List {
                    return Err(ManifestError::InvalidQuestion {
                        name: name.clone(),
                        reason: "`item_pattern` only applies to `list` questions".into(),
                    });
                }
                if let Err(error) = regex_lite::Regex::new(pattern) {
                    return Err(ManifestError::InvalidQuestion {
                        name: name.clone(),
                        reason: format!(
                            "`item_pattern` is not a valid regular expression: {error}"
                        ),
                    });
                }
            } else if question.item_message.is_some() {
                return Err(ManifestError::InvalidQuestion {
                    name: name.clone(),
                    reason: "`item_message` needs `item_pattern`".into(),
                });
            }
        }

        Ok(())
    }

    /// Template metadata, as exposed to expressions under `template`.
    ///
    /// Deliberately excludes the template's own revision: a file rendering its
    /// template's SHA would change on every template commit, which is exactly
    /// the non-determinism the design avoids. The revision goes in the commit
    /// trailers instead. See `docs/architecture/adr/006-no-runtime-context.md`.
    pub fn metadata(&self) -> Value {
        let mut map = BTreeMap::new();
        map.insert("name".to_string(), Value::String(self.name.clone()));
        if let Some(description) = &self.description {
            map.insert(
                "description".to_string(),
                Value::String(description.clone()),
            );
        }
        Value::Table(map)
    }
}

/// The expression source of a computed value, if it is one.
///
/// Only strings can be expressions; `line_length = 100` is a literal integer and
/// must not be run through the template engine. A free function rather than a
/// [`Value`] method because [`Value`] is also what a data source and an answer
/// hold, where "is this an expression" has no meaning.
pub fn computed_expression(value: &Value) -> Option<&str> {
    match value {
        Value::String(source) if is_expression(source) => Some(source),
        _ => None,
    }
}

/// The seed namespaces, as an English list for a diagnostic.
fn namespace_list() -> String {
    crate::seed::NAMESPACES
        .iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Check a `default_from` expression before anything can be prompted.
///
/// Two checks, both of which exist so that the author sees the mistake and not
/// their user:
///
/// 1. It parses, using the same engine that will evaluate it.
/// 2. Every root it names is a seed namespace. This is what stops
///    `{{ project_name }}` — a name from the *render* context, which the seed
///    context deliberately does not have — from silently seeding nothing. The
///    seed environment is chainable, so without this check the mistake would
///    produce an empty prompt and no message at all.
fn validate_seed_expression(name: &str, expression: &str) -> Result<(), ManifestError> {
    let env = crate::eval::seed_environment();
    let template =
        env.template_from_str(expression)
            .map_err(|error| ManifestError::InvalidQuestion {
                name: name.to_string(),
                reason: format!("`default_from` is not a valid expression: {error}"),
            })?;

    // `nested: false` yields roots only. A missing leaf under a real namespace
    // is the case `| default(...)` is for, and refusing it here would forbid
    // the idiom the feature exists to enable.
    for reference in template.undeclared_variables(false) {
        if crate::seed::NAMESPACES.contains(&reference.as_str()) {
            continue;
        }
        let suggestion = crate::suggest::closest(&reference, crate::seed::NAMESPACES)
            .map(|name| format!("; did you mean `{name}`?"))
            .unwrap_or_default();
        return Err(ManifestError::InvalidQuestion {
            name: name.to_string(),
            reason: format!(
                "`default_from` references `{reference}`, which is not a seed namespace; \
                 a seed may read only {}{suggestion}",
                namespace_list()
            ),
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::{Choice, QuestionKind};
    use rstest::rstest;

    const FULL: &str = r#"
        name = "rust-library"
        description = "A small Rust library"

        [data.licenses]
        source = "data/licenses.toml"

        [questions.project_name]
        type = "string"
        prompt = "Project name"

        [questions.license]
        type = "choice"
        prompt = "License"
        choices = ["MIT", "Apache-2.0"]
        default = "MIT"

        [questions.ci]
        type = "boolean"
        prompt = "Enable CI?"
        default = true

        [questions.cli]
        type = "boolean"
        prompt = "Create a CLI?"
        when = "{{ project_type == 'application' }}"

        [computed]
        package_name = "{{ project_name | lower | replace(' ', '-') }}"
    "#;

    #[test]
    fn a_full_manifest_parses() {
        let manifest = Manifest::parse(FULL, MANIFEST_NAME).unwrap();

        assert_eq!(manifest.name, "rust-library");
        assert_eq!(
            manifest.description.as_deref(),
            Some("A small Rust library")
        );
        assert_eq!(manifest.root, DEFAULT_ROOT);
        assert_eq!(manifest.questions.len(), 4);
        assert_eq!(manifest.data.len(), 1);
        assert_eq!(manifest.computed.len(), 1);

        let license = manifest.questions.get("license").unwrap();
        assert_eq!(license.kind, QuestionKind::Choice);
        assert_eq!(license.default, Some(Value::String("MIT".into())));
    }

    /// Declaration order breaks ties in the dependency sort, so it is the only
    /// ordering a template author controls and must survive parsing.
    #[test]
    fn questions_keep_their_declaration_order() {
        let manifest = Manifest::parse(FULL, MANIFEST_NAME).unwrap();
        let names: Vec<_> = manifest.questions.keys().cloned().collect();
        assert_eq!(names, ["project_name", "license", "ci", "cli"]);
    }

    /// `lint` reads the raw TOML to catch a top-level key absorbed by a table,
    /// and needs to know which names those are. This is what stops that list
    /// from drifting from the struct: a new field lands here first.
    #[test]
    fn the_top_level_key_list_matches_the_schema() {
        // Every optional field populated, because `skip_serializing_if` would
        // otherwise hide exactly the keys the list is meant to name.
        let manifest = Manifest {
            name: "x".into(),
            minimum_version: Some(semver::Version::new(0, 17, 0)),
            files: BTreeMap::from([("logo.svg".into(), FileDecl { once: true })]),
            description: Some("d".into()),
            root: "template".into(),
            strict: Some(true),
            data: BTreeMap::from([(
                "things".to_string(),
                DataSourceDecl {
                    source: "data/things.toml".into(),
                    kind: None,
                    reference: None,
                    path: None,
                    format: None,
                    sha256: None,
                },
            )]),
            questions: IndexMap::new(),
            computed: IndexMap::from([("c".to_string(), Value::String("{{ 1 }}".into()))]),
            note: Some("n".into()),
            note_file: None,
            remotes: IndexMap::from([(
                "origin".to_string(),
                "git@example.com:a/b.git".to_string(),
            )]),
            extends: Some(ExtendsDecl {
                source: "https://example.invalid/base.git".into(),
                rev: "v1.0.0".into(),
                remove: Vec::new(),
            }),
            compose: vec![ComposeDecl {
                source: "https://example.invalid/child.git".into(),
                reference: "v1.0.0".into(),
                from: "modules".into(),
                path: None,
            }],
        };

        let serialized =
            toml::Table::try_from(&manifest).expect("a manifest serializes to a table");
        let mut keys: Vec<&str> = serialized.keys().map(String::as_str).collect();
        // `note` and `note_file` are mutually exclusive, so no single value can
        // carry both; the absent one is added back rather than dropped.
        keys.push("note_file");
        keys.sort_unstable();

        assert_eq!(keys, TOP_LEVEL_KEYS);
    }

    #[test]
    fn file_attributes_are_typed_and_unknown_attributes_are_rejected() {
        for declaration in ["{ once = 'yes' }", "{ once = true, typo = true }"] {
            assert!(
                Manifest::parse(
                    &format!("name = 'x'\n[files]\n'logo' = {declaration}\n"),
                    "template.toml"
                )
                .is_err()
            );
        }
        let manifest = Manifest::parse(
            "name = 'x'\n[files]\n'logo' = { once = true }\n'other' = {}\n",
            "template.toml",
        )
        .unwrap();
        assert!(manifest.files["logo"].once);
        assert!(!manifest.files["other"].once);
    }

    #[test]
    fn the_rendered_root_defaults_to_template() {
        let manifest = Manifest::parse(r#"name = "x""#, MANIFEST_NAME).unwrap();
        assert_eq!(manifest.root, "template");
    }

    #[test]
    fn an_absent_minimum_version_stays_absent_when_serialized() {
        let manifest = Manifest::parse("name = 'x'", MANIFEST_NAME).unwrap();
        assert!(manifest.minimum_version.is_none());
        assert!(
            !toml::to_string(&manifest)
                .unwrap()
                .contains("minimum_version")
        );
    }

    #[test]
    fn minimum_versions_accept_complete_versions_and_reject_requirements() {
        for version in ["0.17.0", "1.0.0-rc.1+build.7"] {
            let text = format!("name = 'x'\nminimum_version = '{version}'\n");
            let manifest = Manifest::parse(&text, MANIFEST_NAME).unwrap();
            assert_eq!(manifest.minimum_version.unwrap().to_string(), version);
        }
        for value in [
            "''",
            "'0.17'",
            "'v0.17.0'",
            "'01.17.0'",
            "'>=0.17.0'",
            "'^0.17.0'",
            "'~0.17.0'",
            "'*'",
            "'0.17.0, <1.0.0'",
            "' 0.17.0'",
            "'invalid'",
            "17",
            "true",
            "[]",
        ] {
            let text = format!("name = 'x'\nminimum_version = {value}\n");
            assert!(
                matches!(
                    Manifest::parse(&text, MANIFEST_NAME),
                    Err(ManifestError::Parse { .. })
                ),
                "{value}"
            );
        }
    }

    #[test]
    fn the_rendered_root_can_be_overridden() {
        let manifest = Manifest::parse("name = \"x\"\nroot = \"src\"", MANIFEST_NAME).unwrap();
        assert_eq!(manifest.root, "src");
    }

    /// A constant shared between files is written as itself. Requiring
    /// `"{{ 100 }}"` for an integer read as a workaround because it was one.
    #[test]
    fn a_computed_value_may_be_a_literal() {
        let manifest = Manifest::parse(
            r#"
            name = "x"
            [computed]
            line_length = 100
            strict = true
            ratio = 1.5
            editors = ["vim", "helix"]
            title = "a plain string"
            derived = "{{ line_length + 1 }}"
            "#,
            MANIFEST_NAME,
        )
        .unwrap();

        assert_eq!(
            manifest.computed.get("line_length"),
            Some(&Value::Integer(100))
        );
        assert_eq!(manifest.computed.get("strict"), Some(&Value::Bool(true)));
        assert_eq!(manifest.computed.get("ratio"), Some(&Value::Float(1.5)));
        assert_eq!(
            manifest.computed.get("editors"),
            Some(&Value::Array(vec![
                Value::String("vim".into()),
                Value::String("helix".into()),
            ]))
        );

        // Only a string carrying MiniJinja syntax is an expression. Everything
        // else, a plain string included, is a literal kept as written.
        assert_eq!(computed_expression(&manifest.computed["line_length"]), None);
        assert_eq!(computed_expression(&manifest.computed["editors"]), None);
        assert_eq!(computed_expression(&manifest.computed["title"]), None);
        assert_eq!(
            computed_expression(&manifest.computed["derived"]),
            Some("{{ line_length + 1 }}")
        );
    }

    /// Answers and computed values share one namespace, so a collision would
    /// mean one silently shadowing the other depending on evaluation order.
    #[test]
    fn a_question_and_a_computed_value_may_not_share_a_name() {
        let error = Manifest::parse(
            r#"
            name = "x"
            [questions.package_name]
            type = "string"
            [computed]
            package_name = "{{ x }}"
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();

        std::assert_matches!(
            error,
            ManifestError::NameCollision { ref name } if name == "package_name"
        );
    }

    #[test]
    fn a_choice_question_without_choices_is_rejected() {
        let error = Manifest::parse(
            "name = \"x\"\n[questions.license]\ntype = \"choice\"",
            MANIFEST_NAME,
        )
        .unwrap_err();
        std::assert_matches!(error, ManifestError::InvalidQuestion { .. });
    }

    #[test]
    fn legacy_choices_require_direct_unambiguous_current_targets() {
        for kind in ["choice", "multi_choice"] {
            let manifest = Manifest::parse(
                &format!("name = 'x'\n[questions.pick]\ntype = '{kind}'\nchoices = ['current']\nlegacy = {{ old = 'current', older = 'current' }}"),
                MANIFEST_NAME,
            ).unwrap();
            let question = &manifest.questions["pick"];
            let encoded = toml::to_string(question).unwrap();
            assert_eq!(toml::from_str::<Question>(&encoded).unwrap(), *question);
        }
        for schema in [
            "type = 'string'\nlegacy = {}",
            "type = 'list'\nlegacy = { old = 'current' }",
            "type = 'boolean'\nlegacy = {}",
            "type = 'integer'\nlegacy = {}",
            "type = 'float'\nlegacy = {}",
            "type = 'choice'\nchoices = ['current']\nlegacy = { old = 'missing' }",
            "type = 'choice'\nchoices = ['current', 'old']\nlegacy = { old = 'current' }",
            "type = 'choice'\nchoices_from = 'available'\nlegacy = { old = 'older', older = 'current' }",
            "type = 'choice'\nchoices_from = 'available'\nlegacy = { old = 'old' }",
            "type = 'choice'\nchoices_from = 'available'\nlegacy = { old = 'older', older = 'old' }",
        ] {
            assert!(
                matches!(
                    Manifest::parse(
                        &format!("name = 'x'\n[questions.pick]\n{schema}"),
                        MANIFEST_NAME,
                    ),
                    Err(ManifestError::InvalidQuestion { .. })
                ),
                "{schema}"
            );
        }
        assert!(Manifest::parse(
            "name = 'x'\n[questions.pick]\ntype = 'choice'\nchoices = ['current']\nlegacy = { old = 1 }",
            MANIFEST_NAME,
        ).is_err());
    }

    #[test]
    fn fuzzy_search_is_a_choice_presentation_hint_that_survives_round_tripping() {
        for kind in ["choice", "multi_choice"] {
            for source in ["choices = ['alpha', 'beta']", "choices_from = 'available'"] {
                for setting in ["", "fuzzy = false", "fuzzy = true"] {
                    let manifest = Manifest::parse(
                        &format!(
                            "name = 'x'\n[questions.pick]\ntype = '{kind}'\n{source}\n{setting}\n"
                        ),
                        MANIFEST_NAME,
                    )
                    .unwrap();
                    let question = &manifest.questions["pick"];
                    assert_eq!(question.fuzzy, setting == "fuzzy = true");
                    let encoded = toml::to_string(question).unwrap();
                    assert_eq!(encoded.contains("fuzzy"), question.fuzzy);
                    assert_eq!(toml::from_str::<Question>(&encoded).unwrap(), *question);
                }
            }
        }
    }

    #[test]
    fn fuzzy_search_on_a_non_choice_question_is_rejected() {
        for kind in ["string", "boolean", "integer", "float", "list"] {
            let error = Manifest::parse(
                &format!("name = 'x'\n[questions.pick]\ntype = '{kind}'\nfuzzy = true\n"),
                MANIFEST_NAME,
            )
            .unwrap_err();
            std::assert_matches!(error, ManifestError::InvalidQuestion { ref reason, .. } if reason.contains("`fuzzy`"));
        }
    }

    #[test]
    fn a_question_with_both_choices_and_choices_from_is_rejected() {
        let error = Manifest::parse(
            r#"
            name = "x"
            [questions.license]
            type = "choice"
            choices = ["MIT"]
            choices_from = "data.licenses"
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();
        std::assert_matches!(error, ManifestError::InvalidQuestion { .. });
    }

    #[test]
    fn choices_on_a_non_choice_question_are_rejected() {
        let error = Manifest::parse(
            r#"
            name = "x"
            [questions.ci]
            type = "boolean"
            choices = ["yes", "no"]
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();
        std::assert_matches!(error, ManifestError::InvalidQuestion { .. });
    }

    /// A dynamic list that resolves to nothing skips the question, but a
    /// literal empty list is knowable at load time and can only be a mistake.
    #[test]
    fn an_empty_literal_choices_list_is_rejected() {
        let error = Manifest::parse(
            r#"
            name = "x"
            [questions.license]
            type = "choice"
            choices = []
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();
        std::assert_matches!(
            error,
            ManifestError::InvalidQuestion { ref reason, .. } if reason.contains("empty")
        );
    }

    #[test]
    fn a_labelled_choice_parses_inline() {
        let manifest = Manifest::parse(
            r#"
            name = "x"
            [questions.license]
            type = "choice"
            choices = [
              "Apache-2.0",
              { value = "MIT", label = "MIT License", help = "Permissive" },
            ]
            "#,
            MANIFEST_NAME,
        )
        .unwrap();

        let choices = manifest.questions["license"].choices.as_ref().unwrap();
        assert_eq!(choices[0], Choice::bare("Apache-2.0"));
        assert_eq!(choices[1].value, "MIT");
        assert_eq!(choices[1].label(), "MIT License");
        assert_eq!(choices[1].help.as_deref(), Some("Permissive"));
    }

    /// The combination that was thought to need a `multi_choice_from` key. It
    /// is `type` and the source being independent, and it already worked.
    #[test]
    fn a_multi_choice_may_draw_its_choices_from_a_reference() {
        let manifest = Manifest::parse(
            r#"
            name = "x"
            [data.features]
            source = "data/features.toml"
            [questions.features]
            type = "multi_choice"
            choices_from = "data.features.all"
            "#,
            MANIFEST_NAME,
        )
        .unwrap();

        assert_eq!(
            manifest.questions["features"].choices_from.as_deref(),
            Some("data.features.all")
        );
    }

    /// A choice value has to survive `--answer x=v`, which parses as a string.
    #[test]
    fn a_non_string_choice_value_is_rejected_at_load_time() {
        let error = Manifest::parse(
            r#"
            name = "x"
            [questions.port]
            type = "choice"
            choices = [8080, 9090]
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();
        std::assert_matches!(error, ManifestError::Parse { .. });
    }

    /// A prompt seed is read from the machine, so the only source is the one
    /// ADR-006 sanctions. `env:` and friends stay shut.
    #[rstest]
    #[case("env:USER", "names no known source")]
    #[case("git:", "no key after")]
    fn default_from_must_name_a_supported_source(#[case] source: &str, #[case] expected: &str) {
        let error = Manifest::parse(
            &format!(
                r#"
                name = "x"
                [questions.author]
                type = "string"
                default_from = "{source}"
                "#
            ),
            MANIFEST_NAME,
        )
        .unwrap_err();

        let ManifestError::InvalidQuestion { name, reason } = error else {
            panic!("expected an invalid question, got {error:?}");
        };
        assert_eq!(name, "author");
        assert!(reason.contains(expected), "reason was: {reason}");
    }

    /// Git configuration values are strings, and so is a rendered seed
    /// expression. Coercion would fail on one machine only, which is the worst
    /// place to find out. The rule predates expressions and must survive them.
    #[rstest]
    #[case("git:tpl.ci")]
    #[case("{{ remote.name }}")]
    fn default_from_is_rejected_on_a_non_string_question(#[case] source: &str) {
        let error = Manifest::parse(
            &format!(
                r#"
                name = "x"
                [questions.ci]
                type = "boolean"
                default_from = "{source}"
                "#
            ),
            MANIFEST_NAME,
        )
        .unwrap_err();

        let ManifestError::InvalidQuestion { name, reason } = error else {
            panic!("expected an invalid question, got {error:?}");
        };
        assert_eq!(name, "ci");
        assert!(reason.contains("only applies to `string` questions"));
    }

    /// The form every manifest written before expressions existed uses. It must
    /// keep loading, unchanged, or the feature is a breaking change.
    #[test]
    fn the_git_shorthand_is_still_accepted() {
        let manifest = Manifest::parse(
            r#"
            name = "x"
            [questions.author]
            type = "string"
            default_from = "git:user.name"
            "#,
            MANIFEST_NAME,
        )
        .unwrap();

        let question = &manifest.questions["author"];
        assert_eq!(question.git_config_key(), Some("user.name"));
        assert_eq!(question.default_from_expression(), None);
    }

    #[rstest::rstest]
    #[case("{{ remote.name | default(dir.name) | slugify }}")]
    #[case("{{ now.year }}")]
    #[case("{{ now.date }} {{ now.time }} {{ now.datetime }}")]
    fn a_seed_expression_is_accepted_and_is_not_a_config_key(#[case] expression: &str) {
        let manifest = Manifest::parse(
            &format!(
                r#"
            name = "x"
            [questions.slug]
            type = "string"
            default_from = "{expression}"
            "#
            ),
            MANIFEST_NAME,
        )
        .unwrap();

        let question = &manifest.questions["slug"];
        assert_eq!(question.git_config_key(), None);
        assert_eq!(question.default_from_expression(), Some(expression));
    }

    /// Parsed with the engine that will evaluate it, so a syntax error is the
    /// author's problem on their first render and never anybody else's.
    #[test]
    fn a_default_from_expression_is_parsed_at_load_time() {
        let error = Manifest::parse(
            r#"
            name = "x"
            [questions.slug]
            type = "string"
            default_from = "{{ remote.name | }}"
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();

        let ManifestError::InvalidQuestion { name, reason } = error else {
            panic!("expected an invalid question, got {error:?}");
        };
        assert_eq!(name, "slug");
        assert!(
            reason.contains("not a valid expression"),
            "reason was: {reason}"
        );
    }

    /// The seed context is not the render context. Without this check the
    /// mistake is invisible: a chainable environment renders the unknown name
    /// to nothing, and the author gets an empty prompt with no explanation.
    #[test]
    fn a_default_from_expression_may_only_reference_the_seed_namespaces() {
        let error = Manifest::parse(
            r#"
            name = "x"
            [questions.project_name]
            type = "string"
            [questions.slug]
            type = "string"
            default_from = "{{ project_name | slugify }}"
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();

        let ManifestError::InvalidQuestion { name, reason } = error else {
            panic!("expected an invalid question, got {error:?}");
        };
        assert_eq!(name, "slug");
        assert!(
            reason.contains("not a seed namespace"),
            "reason was: {reason}"
        );
    }

    #[test]
    fn a_misspelled_seed_namespace_is_suggested() {
        let error = Manifest::parse(
            r#"
            name = "x"
            [questions.slug]
            type = "string"
            default_from = "{{ remotes.name }}"
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();

        let ManifestError::InvalidQuestion { reason, .. } = error else {
            panic!("expected an invalid question");
        };
        assert!(
            reason.contains("did you mean `remote`?"),
            "reason was: {reason}"
        );
    }

    /// A missing *leaf* under a real namespace is the whole point of
    /// `| default(...)` and must not be confused with a missing namespace.
    #[test]
    fn an_unset_key_under_a_real_namespace_is_not_a_load_time_error() {
        Manifest::parse(
            r#"
            name = "x"
            [questions.author]
            type = "string"
            default_from = "{{ git.user.nickname | default(git.user.name) }}"
            "#,
            MANIFEST_NAME,
        )
        .unwrap();
    }

    #[test]
    fn the_os_login_name_is_a_valid_prompt_seed() {
        Manifest::parse(
            r#"
            name = "x"
            [questions.username]
            type = "string"
            default_from = "{{ user.name | default('developer') }}"
            "#,
            MANIFEST_NAME,
        )
        .unwrap();
    }

    /// A pattern is checked against text; on any other kind it would either
    /// never fail or always fail, and rendering is a poor way to find out.
    #[test]
    fn a_pattern_is_rejected_on_a_non_string_question() {
        let error = Manifest::parse(
            r#"
            name = "x"
            [questions.ci]
            type = "boolean"
            pattern = "^y"
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();

        let ManifestError::InvalidQuestion { name, reason } = error else {
            panic!("expected an invalid question, got {error:?}");
        };
        assert_eq!(name, "ci");
        assert!(reason.contains("`pattern` only applies to `string` questions"));
    }

    /// Compiled at load time so the author finds out, rather than a user of
    /// their template halfway through a questionnaire.
    #[test]
    fn an_uncompilable_pattern_is_rejected_at_load_time() {
        let error = Manifest::parse(
            r#"
            name = "x"
            [questions.slug]
            type = "string"
            pattern = "^[a-z"
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();

        let ManifestError::InvalidQuestion { name, reason } = error else {
            panic!("expected an invalid question, got {error:?}");
        };
        assert_eq!(name, "slug");
        assert!(
            reason.contains("not a valid regular expression"),
            "{reason}"
        );
    }

    /// Otherwise a deleted `pattern` leaves a message that is never shown.
    #[test]
    fn a_message_without_a_pattern_is_rejected() {
        let error = Manifest::parse(
            r#"
            name = "x"
            [questions.slug]
            type = "string"
            message = "lowercase only"
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();

        let ManifestError::InvalidQuestion { name, reason } = error else {
            panic!("expected an invalid question, got {error:?}");
        };
        assert_eq!(name, "slug");
        assert!(reason.contains("`message` has no `pattern`"), "{reason}");
    }

    /// Without `when` there is nothing for the flag to skip — it would be a
    /// silent no-op rather than the opt-in the name promises.
    #[test]
    fn default_when_skipped_without_when_is_rejected() {
        let error = Manifest::parse(
            r#"
            name = "x"
            [questions.docs_accent]
            type = "string"
            default = "blue"
            default_when_skipped = true
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();

        let ManifestError::InvalidQuestion { name, reason } = error else {
            panic!("expected an invalid question, got {error:?}");
        };
        assert_eq!(name, "docs_accent");
        assert!(
            reason.contains("`default_when_skipped` has no `when`"),
            "{reason}"
        );
    }

    /// Without `default` there is nothing for the flag to inject.
    #[test]
    fn default_when_skipped_without_a_default_is_rejected() {
        let error = Manifest::parse(
            r#"
            name = "x"
            [questions.docs]
            type = "boolean"
            default = true

            [questions.docs_accent]
            type = "string"
            when = "{{ docs }}"
            default_when_skipped = true
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();

        let ManifestError::InvalidQuestion { name, reason } = error else {
            panic!("expected an invalid question, got {error:?}");
        };
        assert_eq!(name, "docs_accent");
        assert!(
            reason.contains("`default_when_skipped` has no `default`"),
            "{reason}"
        );
    }

    /// The combination the flag exists for: `when` and `default` both set.
    #[test]
    fn default_when_skipped_with_when_and_default_is_accepted() {
        let manifest = Manifest::parse(
            r#"
            name = "x"
            [questions.docs]
            type = "boolean"
            default = true

            [questions.docs_accent]
            type = "string"
            when = "{{ docs }}"
            default = "blue"
            default_when_skipped = true
            "#,
            MANIFEST_NAME,
        )
        .expect("a fully-configured flag should parse");
        assert!(manifest.questions["docs_accent"].default_when_skipped);
    }

    #[test]
    fn a_missing_name_is_a_parse_error() {
        let error = Manifest::parse("description = \"x\"", MANIFEST_NAME).unwrap_err();
        std::assert_matches!(error, ManifestError::Parse { .. });
    }

    /// The template's revision is deliberately absent: a file rendering its own
    /// template's SHA would change on every template commit.
    #[test]
    fn template_metadata_exposes_only_name_and_description() {
        let manifest = Manifest::parse(FULL, MANIFEST_NAME).unwrap();
        let table = manifest.metadata();
        let table = table.as_table().unwrap();

        assert_eq!(table.len(), 2);
        assert!(table.contains_key("name"));
        assert!(table.contains_key("description"));
    }

    /// ADR-019. A template may address the user; the note is not in the
    /// render context and a rendered file cannot read it.
    #[test]
    fn a_note_is_not_exposed_to_the_render_context() {
        let manifest =
            Manifest::parse("name = \"x\"\nnote = \"run bootstrap.sh\"", MANIFEST_NAME).unwrap();
        let table = manifest.metadata();
        let table = table.as_table().unwrap();
        assert!(!table.contains_key("note"));
    }

    #[test]
    fn both_note_forms_at_once_are_rejected() {
        let error = Manifest::parse(
            r#"
            name = "x"
            note = "hi"
            note_file = "docs/NEXT.md"
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();
        std::assert_matches!(error, ManifestError::ConflictingNote);
    }

    #[test]
    fn either_note_form_alone_parses() {
        let inline = Manifest::parse("name = \"x\"\nnote = \"hi\"", MANIFEST_NAME).unwrap();
        assert_eq!(inline.note.as_deref(), Some("hi"));
        assert_eq!(inline.note_file, None);

        let from_file =
            Manifest::parse("name = \"x\"\nnote_file = \"docs/N.md\"", MANIFEST_NAME).unwrap();
        assert_eq!(from_file.note_file.as_deref(), Some("docs/N.md"));
        assert_eq!(from_file.note, None);
    }

    /// The rename exists because of exactly this: TOML would fold a top-level
    /// `message` written after a table into that question, silently.
    #[test]
    fn a_top_level_note_does_not_collide_with_a_questions_own_message() {
        let manifest = Manifest::parse(
            r#"
            name = "x"

            [questions.slug]
            type = "string"
            pattern = "^[a-z]+$"
            message = "lowercase only"

            [remotes]
            origin = "https://example.invalid/x.git"
            "#,
            MANIFEST_NAME,
        )
        .unwrap();

        assert_eq!(manifest.note, None);
        assert_eq!(
            manifest.questions["slug"].message.as_deref(),
            Some("lowercase only")
        );
    }

    /// Declaration order is the only ordering a template author controls, and
    /// it is the order the remotes are added and reported in.
    #[test]
    fn remotes_keep_their_declaration_order() {
        let manifest = Manifest::parse(
            r#"
            name = "x"
            [remotes]
            upstream = "https://example.invalid/up.git"
            origin = "https://example.invalid/origin.git"
            "#,
            MANIFEST_NAME,
        )
        .unwrap();
        let names: Vec<_> = manifest.remotes.keys().cloned().collect();
        assert_eq!(names, ["upstream", "origin"]);
    }

    /// Caught at load time, because the alternative is finding out after the
    /// render and after the merge, at the last step of an `init`.
    #[rstest]
    #[case("\"\"", "https://x.invalid/r.git", "needs a name")]
    #[case("origin", "", "URL is empty")]
    #[case("or/igin", "https://x.invalid/r.git", "slash or whitespace")]
    fn an_unusable_remote_is_rejected_at_load_time(
        #[case] name: &str,
        #[case] url: &str,
        #[case] expected: &str,
    ) {
        // The empty-name case has to be written as a quoted key.
        let key = if name == "\"\"" {
            name.to_string()
        } else {
            format!("\"{name}\"")
        };
        let error = Manifest::parse(
            &format!("name = \"x\"\n[remotes]\n{key} = \"{url}\""),
            MANIFEST_NAME,
        )
        .unwrap_err();

        let ManifestError::InvalidRemote { reason, .. } = error else {
            panic!("expected an invalid remote, got {error:?}");
        };
        assert!(reason.contains(expected), "reason was: {reason}");
    }

    /// The keys are additive: a manifest written before ADR-019 still parses,
    /// and declares neither.
    #[test]
    fn a_manifest_without_a_note_or_remotes_still_parses() {
        let manifest = Manifest::parse(FULL, MANIFEST_NAME).unwrap();
        assert_eq!(manifest.note, None);
        assert_eq!(manifest.note_file, None);
        assert!(manifest.remotes.is_empty());
    }

    /// The keys are additive here too: a manifest written before ADR-034
    /// still parses, and declares no parent.
    #[test]
    fn a_manifest_without_extends_still_parses() {
        let manifest = Manifest::parse(FULL, MANIFEST_NAME).unwrap();
        assert_eq!(manifest.extends, None);
    }

    #[test]
    fn an_extends_declaration_parses() {
        let manifest = Manifest::parse(
            r#"
            name = "x"
            [extends]
            source = "https://example.invalid/base.git"
            rev = "v1.0.0"
            remove = ["template/unwanted.txt"]
            "#,
            MANIFEST_NAME,
        )
        .unwrap();

        let extends = manifest.extends.unwrap();
        assert_eq!(extends.source, "https://example.invalid/base.git");
        assert_eq!(extends.rev, "v1.0.0");
        assert_eq!(extends.remove, ["template/unwanted.txt"]);
    }

    /// `rev` has no default: a default meaning "the parent's default branch"
    /// would itself be unpinned, defeating the whole point of requiring one.
    #[test]
    fn extends_without_a_rev_is_rejected() {
        let error = Manifest::parse(
            r#"
            name = "x"
            [extends]
            source = "https://example.invalid/base.git"
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();
        std::assert_matches!(error, ManifestError::Parse { .. });
    }

    #[rstest]
    #[case("", "v1.0.0", "`source` is empty")]
    #[case("https://example.invalid/base.git", "", "`rev` is empty")]
    fn an_unusable_extends_declaration_is_rejected_at_load_time(
        #[case] source: &str,
        #[case] rev: &str,
        #[case] expected: &str,
    ) {
        let error = Manifest::parse(
            &format!("name = \"x\"\n[extends]\nsource = \"{source}\"\nrev = \"{rev}\""),
            MANIFEST_NAME,
        )
        .unwrap_err();

        let ManifestError::InvalidExtends { reason } = error else {
            panic!("expected an invalid extends declaration, got {error:?}");
        };
        assert!(reason.contains(expected), "reason was: {reason}");
    }

    /// A rename upstream must not silently resurrect a file the child spent a
    /// release removing — caught later, once the parent's tree can be read,
    /// but an empty path is never valid regardless.
    #[test]
    fn an_empty_remove_path_is_rejected_at_load_time() {
        let error = Manifest::parse(
            r#"
            name = "x"
            [extends]
            source = "https://example.invalid/base.git"
            rev = "v1.0.0"
            remove = [""]
            "#,
            MANIFEST_NAME,
        )
        .unwrap_err();

        let ManifestError::InvalidExtends { reason } = error else {
            panic!("expected an invalid extends declaration, got {error:?}");
        };
        assert!(reason.contains("empty path"), "reason was: {reason}");
    }
}
