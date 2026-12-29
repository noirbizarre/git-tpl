//! The diagnostic codes are a public surface.
//!
//! `--json` reports `error.code`, and callers branch on it. That makes the set
//! something we promise rather than something that happens, so this pins it:
//! adding a code without documenting it fails here, and so does renaming one
//! without noticing that it is a breaking change.
//!
//! Messages are deliberately *not* pinned anywhere. Pinning prose is how error
//! messages stop improving.

use std::collections::BTreeSet;
use std::path::Path;

/// Every code the crate defines, gathered from the source.
///
/// Read from the tree rather than a registry, because a registry is a second
/// place to forget. Two shapes count, and nothing else does — a `tpl::x::y`
/// path in a doc comment is a link, not a code:
///
/// - `code(tpl::area::kind)` inside a `#[diagnostic]`
/// - `"tpl::lint::kind"` string literals, which `lint` uses for findings that
///   are not errors and so have no `#[diagnostic]` to carry them
fn defined_codes() -> BTreeSet<String> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut out = BTreeSet::new();
    collect(&src, &mut out);
    out
}

fn collect(dir: &Path, out: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(dir).expect("read src") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            collect(&path, out);
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read source");
        for opener in ["code(", "\""] {
            for (index, _) in text.match_indices(opener) {
                let rest = &text[index + opener.len()..];
                if !rest.starts_with("tpl::") {
                    continue;
                }
                let end = rest
                    .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'))
                    .unwrap_or(rest.len());
                if let Some(code) = valid_code(&rest[..end]) {
                    out.insert(code);
                }
            }
        }
    }
}

/// `tpl::area::kind`, with a lowercase final segment and no test fixtures.
fn valid_code(candidate: &str) -> Option<String> {
    let parts: Vec<&str> = candidate.split("::").collect();
    if parts.len() != 3 || parts[1] == "test" {
        return None;
    }
    let kind = parts[2];
    let ok = !kind.is_empty()
        && kind
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    ok.then(|| candidate.to_string())
}

/// The documented set. Sorted, one per line, so a diff reads as one addition.
///
/// When this fails: add the code to `docs/reference/diagnostics.md` with a
/// sentence about what a caller should do when it appears, then add it here.
const DOCUMENTED: &[&str] = &[
    "tpl::answers::parse",
    "tpl::answers::read",
    "tpl::answers::shape",
    "tpl::answers::unknown_key",
    "tpl::backport::binary",
    "tpl::backport::cancelled",
    "tpl::backport::history",
    "tpl::backport::hunk_refused",
    "tpl::backport::multiple_owners",
    "tpl::backport::non_leaf",
    "tpl::backport::not_interactive",
    "tpl::backport::one_shot",
    "tpl::backport::output_write",
    "tpl::backport::round_trip",
    "tpl::backport::shared_source",
    "tpl::backport::source_conflict",
    "tpl::backport::stale_rendering",
    "tpl::backport::substituted_region",
    "tpl::backport::symlink",
    "tpl::backport::unknown_hunk",
    "tpl::backport::unknown_path",
    "tpl::cache::corrupt",
    "tpl::cache::http_corrupt",
    "tpl::cache::http_digest",
    "tpl::cache::io",
    "tpl::cache::location",
    "tpl::cache::offline",
    "tpl::cache::offline_miss",
    "tpl::cache::offline_reference",
    "tpl::cache::unpinned",
    "tpl::compose::child_failed",
    "tpl::compose::collision",
    "tpl::compose::invalid",
    "tpl::compose::nested",
    "tpl::compose::untrusted",
    "tpl::config::changed",
    "tpl::config::io",
    "tpl::config::missing",
    "tpl::config::null_answer",
    "tpl::config::parse",
    "tpl::config::serialise",
    "tpl::data::cancelled",
    "tpl::data::checksum",
    "tpl::data::escapes_root",
    "tpl::data::invalid_git_source",
    "tpl::data::load",
    "tpl::data::needs_project",
    "tpl::data::offline",
    "tpl::data::offline_miss",
    "tpl::data::parse",
    "tpl::data::undeclared_remote",
    "tpl::data::unknown_setting",
    "tpl::data::untrusted",
    "tpl::eval::bad_choices",
    "tpl::eval::cancelled",
    "tpl::eval::choice_count",
    "tpl::eval::expression",
    "tpl::eval::invalid_choice",
    "tpl::eval::invalid_list",
    "tpl::eval::item_count",
    "tpl::eval::legacy_source_offered",
    "tpl::eval::numeric_bound",
    "tpl::eval::pattern_mismatch",
    "tpl::eval::string_length",
    "tpl::eval::unanswered",
    "tpl::eval::wrong_type",
    "tpl::extends::cancelled",
    "tpl::extends::cycle",
    "tpl::extends::depth",
    "tpl::extends::remove_missing",
    "tpl::extends::unpinned",
    "tpl::extends::untrusted",
    "tpl::git::abort_failed",
    "tpl::git::auth",
    "tpl::git::backend",
    "tpl::git::clone",
    "tpl::git::dirty_index",
    "tpl::git::dirty_worktree",
    "tpl::git::diverged",
    "tpl::git::jj_not_colocated",
    "tpl::git::merge_failed",
    "tpl::git::network",
    "tpl::git::no_identity",
    "tpl::git::no_merge",
    "tpl::git::no_such_revision",
    "tpl::git::not_a_repository",
    "tpl::git::object_format",
    "tpl::git::open_repository",
    "tpl::git::push_rejected",
    "tpl::git::remote_exists",
    "tpl::git::repository_busy",
    "tpl::git::stale_ref",
    "tpl::graph::cycle",
    "tpl::graph::invalid_expression",
    "tpl::graph::unknown_reference",
    "tpl::lint::absorbed_key",
    "tpl::lint::collision",
    "tpl::lint::conflicting_level",
    "tpl::lint::degenerate_path",
    "tpl::lint::foreign_expression",
    "tpl::lint::invalid_migration",
    "tpl::lint::missing_migration_file",
    "tpl::lint::missing_note_file",
    "tpl::lint::shadowed_builtin",
    "tpl::lint::shadowed_name",
    "tpl::lint::syntax",
    "tpl::lint::undeclared",
    "tpl::lint::unguarded_gate",
    "tpl::lint::unknown_code",
    "tpl::log::dirty",
    "tpl::log::invalid_range",
    "tpl::log::missing_commit",
    "tpl::log::not_applied",
    "tpl::log::provenance",
    "tpl::manifest::conflicting_note",
    "tpl::manifest::extends_kind_collision",
    "tpl::manifest::invalid_compose",
    "tpl::manifest::invalid_extends",
    "tpl::manifest::invalid_question",
    "tpl::manifest::invalid_remote",
    "tpl::manifest::missing",
    "tpl::manifest::name_collision",
    "tpl::manifest::parse",
    "tpl::migration::conflicting_message",
    "tpl::migration::duplicate_target",
    "tpl::migration::invalid_move",
    "tpl::migration::move_source_missing",
    "tpl::migration::move_target_exists",
    "tpl::migration::parse",
    "tpl::ops::already_initialised",
    "tpl::ops::diff_display",
    "tpl::ops::invalid_argument",
    "tpl::ops::manifest_exists",
    "tpl::ops::migration_file_not_utf8",
    "tpl::ops::migration_message_file_not_utf8",
    "tpl::ops::missing_migration_message_file",
    "tpl::ops::missing_note_file",
    "tpl::ops::missing_template_revision",
    "tpl::ops::no_rendered_ref",
    "tpl::ops::no_such_directory",
    "tpl::ops::no_such_path",
    "tpl::ops::note_file_not_utf8",
    "tpl::ops::once_missing",
    "tpl::ops::once_move",
    "tpl::ops::stdout_failed",
    "tpl::ops::template_name_unavailable",
    "tpl::ops::write_failed",
    "tpl::refs::invalid",
    "tpl::refs::underivable",
    "tpl::render::collision",
    "tpl::render::content",
    "tpl::render::escapes_tree",
    "tpl::render::file_path",
    "tpl::render::partial_not_utf8",
    "tpl::render::path",
    "tpl::resolve::cache",
    "tpl::resolve::dirty_needs_local",
    "tpl::resolve::minimum_version",
    "tpl::resolve::missing_root",
    "tpl::testing::case_parse",
    "tpl::testing::case_shape",
    "tpl::testing::durations_read",
    "tpl::testing::durations_write",
    "tpl::testing::empty_shard",
    "tpl::testing::malformed_shard",
    "tpl::testing::no_such_case",
    "tpl::testing::no_tests",
    "tpl::testing::remote_not_supported",
    "tpl::testing::sandbox_failed",
    "tpl::testing::sandbox_write",
    "tpl::testing::snapshot_read",
    "tpl::testing::snapshot_write",
    "tpl::userconfig::io",
    "tpl::userconfig::parse",
    "tpl::userconfig::shortcut",
    "tpl::value::parse",
    "tpl::value::type_mismatch",
];

#[test]
fn every_diagnostic_code_is_documented() {
    let defined = defined_codes();
    let documented: BTreeSet<String> = DOCUMENTED.iter().map(|s| s.to_string()).collect();

    let undocumented: Vec<&String> = defined.difference(&documented).collect();
    assert!(
        undocumented.is_empty(),
        "these codes exist but are not documented — add them to \
         docs/reference/diagnostics.md and to DOCUMENTED in this file:\n{undocumented:#?}"
    );

    let stale: Vec<&String> = documented.difference(&defined).collect();
    assert!(
        stale.is_empty(),
        "these codes are documented but no longer exist. Removing a code is a \
         breaking change for anyone branching on it:\n{stale:#?}"
    );
}

/// The docs page has to actually mention each one, or the list above is just a
/// second copy of the source with no reader.
#[test]
fn the_reference_page_lists_every_code() {
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/reference/diagnostics.md");
    let text = std::fs::read_to_string(&page).expect("read the diagnostics reference");

    let missing: Vec<&&str> = DOCUMENTED
        .iter()
        .filter(|code| !text.contains(**code))
        .collect();
    assert!(
        missing.is_empty(),
        "not mentioned in docs/reference/diagnostics.md:\n{missing:#?}"
    );
}

/// A finding code `--deny` does not accept is a rule nobody can enforce, and
/// `lint::every_rule_code_is_denyable` cannot see one that was never registered
/// — it iterates `CODES`, so an omission is invisible to it. This compares the
/// codes the rules actually emit against the list the flag validates against.
///
/// Written after `tpl::lint::missing_note_file` shipped with a working rule and
/// no way to deny it.
#[test]
fn every_lint_finding_code_is_denyable() {
    // `LintError` diagnostics, not findings. They can never be produced by a
    // rule, so denying one would name something that cannot be reported.
    const NOT_FINDINGS: &[&str] = &["tpl::lint::conflicting_level", "tpl::lint::unknown_code"];

    let emitted: BTreeSet<String> = defined_codes()
        .into_iter()
        .filter(|code| code.starts_with("tpl::lint::"))
        .filter(|code| !NOT_FINDINGS.contains(&code.as_str()))
        .collect();
    let denyable: BTreeSet<String> = tpl::lint::CODES.iter().map(|s| s.to_string()).collect();

    let unregistered: Vec<&String> = emitted.difference(&denyable).collect();
    assert!(
        unregistered.is_empty(),
        "these lint rules emit a code that `--deny` rejects as unknown — add          them to `lint::CODES`:\n{unregistered:#?}"
    );

    let phantom: Vec<&String> = denyable.difference(&emitted).collect();
    assert!(
        phantom.is_empty(),
        "these codes are denyable but no rule emits them:\n{phantom:#?}"
    );
}

/// Sorted, so that adding one is a one-line diff rather than a reshuffle.
#[test]
fn the_documented_list_is_sorted() {
    let mut sorted = DOCUMENTED.to_vec();
    sorted.sort_unstable();
    assert_eq!(DOCUMENTED, sorted.as_slice());
}
