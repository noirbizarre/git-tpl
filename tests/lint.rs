//! `git tpl lint` — the checks that need no project, no network and no render.
//!
//! Each test asserts a diagnostic **code**, never a message. The codes are the
//! stable surface; pinning prose is how error messages stop improving.

mod common;

use common::{Template, World, tpl_outside};
use rstest::rstest;

struct Scratch {
    dir: tempfile::TempDir,
    config: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().expect("tempdir"),
            config: tempfile::tempdir().expect("config dir"),
        }
    }

    fn lint(&self, source: &str, extra: &[&str]) -> common::Output {
        let mut args = vec!["--json", "lint", source];
        args.extend_from_slice(extra);
        tpl_outside(self.dir.path(), self.config.path(), &args)
    }

    /// The same, without `--json` — the report a person reads.
    ///
    /// Prose is asserted here and nowhere else, and only the parts that are a
    /// contract: the code, the path and the counts. The wording of a message
    /// stays free to improve.
    fn lint_text(&self, source: &str, extra: &[&str]) -> common::Output {
        let mut args = vec!["lint", source];
        args.extend_from_slice(extra);
        tpl_outside(self.dir.path(), self.config.path(), &args)
    }
}

/// Every diagnostic code reported, in order.
fn codes(output: &common::Output) -> Vec<String> {
    output.json()["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .map(|d| d["code"].as_str().expect("code").to_string())
        .collect()
}

#[test]
fn syntax_lint_compiles_unimported_and_unreachable_partial_declarations() {
    let dir = tempfile::tempdir().unwrap();
    let template = Template::with_shared(
        dir.path(),
        "name = 'partials'",
        &[(
            "out.jinja",
            "{% if false %}{% include 'unreachable.jinja' %}{% endif %}",
        )],
        &[
            ("unimported.jinja", "{% if %}"),
            ("unreachable.jinja", "{% for %}"),
        ],
    );
    let scratch = Scratch::new();
    let json = scratch.lint(&template.source(), &[]).code(1).json();
    let paths: Vec<_> = json["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["code"] == "tpl::lint::syntax")
        .map(|finding| finding["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["unimported.jinja", "unreachable.jinja"]);
    assert_eq!(json, scratch.lint(&template.source(), &[]).code(1).json());
}

#[test]
fn inherited_syntax_uses_effective_output_but_retains_shadowed_partials() {
    let base = common::Repo::init("base");
    base.write("template.toml", "name = 'base'")
        .write("template/inherited.jinja", "{% if %}")
        .write("template/overridden.jinja", "{% if %}")
        .write("template/removed.jinja", "{% if %}")
        .write("template/binary.jinja", "\0{% if %}")
        .write("macro.jinja", "{% if %}")
        .write("removed.jinja", "{% if %}")
        .commit_all("malformed ancestor declarations");
    let leaf = common::Repo::init("leaf");
    leaf.write("template.toml", &format!("name = 'leaf'\n[extends]\nsource = '{}'\nrev = '{}'\nremove = ['template/removed.jinja', 'removed.jinja']", base.path.display(), base.git(&["rev-parse", "HEAD"])))
        .write("template/overridden.jinja", "valid")
        .write("template/leaf.jinja", "{% if %}")
        .write("macro.jinja", "valid")
        .commit_all("effective leaf");
    let scratch = Scratch::new();
    let json = scratch
        .lint(leaf.path.to_str().unwrap(), &[])
        .code(1)
        .json();
    let paths: Vec<_> = json["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["code"] == "tpl::lint::syntax")
        .map(|finding| finding["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        paths,
        ["leaf.jinja", "inherited.jinja", "parent:macro.jinja"]
    );
    assert_eq!(
        json,
        scratch
            .lint(leaf.path.to_str().unwrap(), &[])
            .code(1)
            .json()
    );
}

#[test]
fn a_sound_template_reports_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let template = Template::standard(dir.path());
    let scratch = Scratch::new();

    let output = scratch.lint(&template.source(), &[]).success();
    assert!(codes(&output).is_empty(), "{:?}", codes(&output));
}

#[test]
fn linting_needs_no_repository_of_its_own() {
    let dir = tempfile::tempdir().expect("tempdir");
    let template = Template::standard(dir.path());
    let scratch = Scratch::new();

    scratch.lint(&template.source(), &[]).success();
    assert!(!scratch.dir.path().join(".git").exists());
}

/// The failure that motivated the command. One gated file, so there is no
/// collision to catch it: the renderer would write a file called `.yaml` and
/// say nothing.
#[test]
fn a_conditional_segment_that_leaves_its_suffix_outside_is_an_error() {
    let world = World::with_template(
        r#"
name = "gated"

[questions.msrv]
type = "boolean"
default = true
"#,
        &[(
            ".github/workflows/{% if msrv %}msrv{% endif %}.yaml",
            "name: msrv\n",
        )],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).failure();
    assert_eq!(codes(&output), ["tpl::lint::degenerate_path"]);
    assert_eq!(output.json()["errors"], 1);
}

/// The same shape written correctly. A check that flagged this would be
/// unusable, because it is the only way to make a whole file conditional.
#[test]
fn the_correct_conditional_form_is_not_flagged() {
    let world = World::with_template(
        r#"
name = "gated"

[questions.msrv]
type = "boolean"
default = true

[questions.docs]
type = "boolean"
default = true
"#,
        &[
            (
                ".github/workflows/{% if msrv %}msrv.yaml{% endif %}",
                "name: msrv\n",
            ),
            // A `.jinja` file keeps its suffix outside the block, because the
            // suffix is stripped before the segments are rendered.
            (
                "{% if docs %}zensical.toml{% endif %}.jinja",
                "name = \"{{ template.name }}\"\n",
            ),
            ("{% if docs %}docs{% endif %}/index.md", "# docs\n"),
        ],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert!(codes(&output).is_empty(), "{:?}", codes(&output));
}

/// The whole failure in one manifest: `note_file` below `[computed]` is a
/// computed value, so the note never appears and nothing says so. Invisible
/// after deserialisation — `note_file` is simply `None` — which is why the
/// rule reads the manifest source.
#[test]
fn a_top_level_key_written_after_a_table_is_a_warning() {
    let world = World::with_shared_template(
        r#"
name = "probe"

[computed]
x = "{{ 'y' }}"
note_file = "NOTE.md"
"#,
        &[("file.txt", "hello\n")],
        &[("NOTE.md", "NOTE BODY\n")],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert_eq!(codes(&output), ["tpl::lint::absorbed_key"]);
    assert_eq!(output.json()["warnings"], 1);
}

/// The other half of the report: below `[remotes]` the same line adds a Git
/// remote called `note_file` at `init`.
#[test]
fn a_top_level_key_written_after_remotes_is_a_warning() {
    let world = World::with_shared_template(
        r#"
name = "probe"

[remotes]
origin = "git@example.com:a/b.git"
note_file = "NOTE.md"
"#,
        &[("file.txt", "hello\n")],
        &[("NOTE.md", "NOTE BODY\n")],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert_eq!(codes(&output), ["tpl::lint::absorbed_key"]);
}

/// The control: written above the first table header, the same manifest is
/// what its author meant and reports nothing.
#[test]
fn a_top_level_key_above_the_first_table_is_not_flagged() {
    let world = World::with_shared_template(
        r#"
name = "probe"
note_file = "NOTE.md"

[computed]
x = "{{ 'y' }}"
"#,
        &[("file.txt", "hello\n")],
        &[("NOTE.md", "NOTE BODY\n")],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert!(codes(&output).is_empty(), "{:?}", codes(&output));
}

/// A syntax error in a branch no answer set reaches is still a syntax error.
/// Rendering only ever proves the branch it took.
#[test]
fn a_syntax_error_is_found_without_rendering() {
    let world = World::with_template(
        r#"name = "broken""#,
        &[("file.txt.jinja", "{% if true %}unterminated\n")],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).failure();
    assert_eq!(codes(&output), ["tpl::lint::syntax"]);
}

/// `${{ }}` is inside MiniJinja's syntax. It renders to `$`, the YAML stays
/// valid, and nothing fails until the workflow runs.
#[test]
fn a_github_expression_in_a_rendered_file_is_a_warning() {
    let world = World::with_template(
        r#"name = "leaky""#,
        &[("ci.yaml.jinja", "runs-on: ${{ matrix.os }}\n")],
    );
    let scratch = Scratch::new();

    // A warning, not an error: a template may legitimately mean it, and a lint
    // that fails on warnings is a lint people stop running.
    let output = scratch.lint(&world.template.source(), &[]).success();
    assert_eq!(codes(&output), ["tpl::lint::foreign_expression"]);
    assert_eq!(output.json()["warnings"], 1);
}

#[test]
fn a_raw_block_makes_a_github_expression_fine() {
    let world = World::with_template(
        r#"name = "escaped""#,
        &[(
            "ci.yaml.jinja",
            "{% raw %}runs-on: ${{ matrix.os }}{% endraw %}\n",
        )],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert!(codes(&output).is_empty(), "{:?}", codes(&output));
}

/// #81: `{%- raw -%}` trims whitespace on both sides of the opening tag,
/// which is the natural form for a workflow — it is what removes the blank
/// line `{%- raw %}\nname: ...` leaves behind. A scanner that missed the
/// trailing dash would report the block's contents as leaked.
#[test]
fn a_raw_block_with_full_whitespace_control_makes_a_github_expression_fine() {
    let world = World::with_template(
        r#"name = "escaped""#,
        &[(
            "w.yaml.jinja",
            "{%- raw -%}\nx: ${{ github.ref }}\n{%- endraw %}\n",
        )],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert!(codes(&output).is_empty(), "{:?}", codes(&output));
}

/// A file not named `.jinja` is copied byte-for-byte, so its `${{ }}` is never
/// at risk and reporting it would be noise.
#[test]
fn a_verbatim_file_is_not_checked_for_expressions() {
    let world = World::with_template(
        r#"name = "verbatim""#,
        &[("ci.yaml", "runs-on: ${{ matrix.os }}\n")],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert!(codes(&output).is_empty(), "{:?}", codes(&output));
}

/// The renderer catches this only for the answer set it was given. Here it is
/// structural: both paths collapse to the same literal, so *some* answer set
/// will collide, and finding out which is not the author's job.
#[test]
fn two_conditional_paths_collapsing_to_one_name_collide() {
    let world = World::with_template(
        r#"
name = "colliding"

[questions.msrv]
type = "boolean"
default = true

[questions.docs]
type = "boolean"
default = true
"#,
        &[
            (
                ".github/workflows/{% if msrv %}msrv{% endif %}.yaml",
                "name: msrv\n",
            ),
            (
                ".github/workflows/{% if docs %}docs{% endif %}.yaml",
                "name: docs\n",
            ),
        ],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).failure();
    let found = codes(&output);
    assert!(
        found.contains(&"tpl::lint::collision".to_string()),
        "{found:?}"
    );
}

/// An unknown name in a manifest expression already fails the graph build.
/// Lint surfaces it without a project, which is the new part.
#[test]
fn an_unknown_reference_in_the_manifest_fails_the_lint() {
    let world = World::with_template(
        r#"
name = "typo"

[questions.project_name]
type = "string"
default = "demo"

[computed]
slug = "{{ projct_name }}"
"#,
        &[("file.txt.jinja", "{{ slug }}\n")],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).failure();
    assert_eq!(output.error_code(), "tpl::graph::unknown_reference");
}

/// The edit-and-see loop: an author must be able to check a change before
/// committing it, or the check is one they run after the mistake is history.
#[test]
fn dirty_lints_the_uncommitted_template() {
    let dir = tempfile::tempdir().expect("tempdir");
    let template = Template::standard(dir.path());
    let scratch = Scratch::new();

    template
        .repo
        .write("template/broken.txt.jinja", "{% if true %}unterminated\n");

    scratch.lint(&template.source(), &[]).success();
    let output = scratch.lint(&template.source(), &["--dirty"]).failure();
    assert_eq!(codes(&output), ["tpl::lint::syntax"]);
}

// ---------------------------------------------------------------------------
// The text report.
//
// Everything above goes through `--json`, which is the right default for a
// test: codes are stable, prose is not. But the report a person actually reads
// is a different code path, and until these existed it had never run.
// ---------------------------------------------------------------------------

#[test]
fn a_sound_template_says_it_found_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let template = Template::standard(dir.path());
    let scratch = Scratch::new();

    scratch
        .lint_text(&template.source(), &[])
        .success()
        .says("No problems found.");
}

/// A finding is only actionable if it says which file, what the rule was, and
/// what to do — so the report is asserted to carry all three, plus the code a
/// reader will grep the diagnostics reference for.
#[test]
fn the_text_report_names_the_code_the_path_and_the_help() {
    let world = World::with_template(
        r#"
name = "gated"

[questions.msrv]
type = "boolean"
default = true
"#,
        &[(
            ".github/workflows/{% if msrv %}msrv{% endif %}.yaml",
            "name: msrv\n",
        )],
    );
    let scratch = Scratch::new();

    let output = scratch.lint_text(&world.template.source(), &[]).failure();

    output
        .says("error[tpl::lint::degenerate_path]")
        .says(".github/workflows/")
        .says("help:")
        .says("1 error(s), 0 warning(s)");
}

/// Warnings are counted separately and, on their own, are not a failure: a
/// lint that fails on them is a lint people stop running.
#[test]
fn the_text_report_counts_warnings_apart_from_errors() {
    let world = World::with_template(
        r#"name = "leaky""#,
        &[("ci.yaml.jinja", "runs-on: ${{ matrix.os }}\n")],
    );
    let scratch = Scratch::new();

    scratch
        .lint_text(&world.template.source(), &[])
        .success()
        .says("warning[tpl::lint::foreign_expression]")
        .says("0 error(s), 1 warning(s)");
}

/// A binary file that happens to end in `.jinja` is copied, not rendered, so
/// parsing it would report a syntax error in something that never runs. A PNG
/// named `logo.png.jinja` is a mistake, but it is not a syntax error.
#[test]
fn a_binary_jinja_file_is_not_parsed() {
    let world = World::with_template(
        r#"name = "binary""#,
        &[(
            // NUL bytes in the first 8 KiB are the binary test, and the rest
            // would be a syntax error if it were ever parsed.
            "logo.png.jinja",
            "\u{0}\u{0}\u{0}PNG{% if unterminated\u{0}",
        )],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert!(
        codes(&output).is_empty(),
        "a binary file was parsed as a template: {:?}",
        codes(&output)
    );
}

/// An unbalanced `{% if %}` in a *path* is not a conditional segment at all.
/// The degenerate-path check has to decline to analyse it rather than guess at
/// what it collapses to — the syntax check is what reports it.
#[test]
fn an_unbalanced_conditional_in_a_path_is_not_analysed_as_one() {
    let world = World::with_template(
        r#"
name = "unbalanced"

[questions.msrv]
type = "boolean"
default = true
"#,
        &[("{% if msrv %}never-closed.yaml", "name: x\n")],
    );
    let scratch = Scratch::new();

    // Whatever else is reported, it must not be a degenerate path: the segment
    // was never established to be conditional.
    let output = scratch.lint(&world.template.source(), &[]);
    assert!(
        !codes(&output).contains(&"tpl::lint::degenerate_path".to_string()),
        "an unbalanced conditional was analysed as one: {:?}",
        codes(&output)
    );
}

/// The asymmetry this closes: the same typo in a `computed` expression is a
/// hard error before the first prompt, with a suggestion. In a file body it
/// rendered to an empty string and exited zero — leaving a `Cargo.toml` with
/// `name = ""`, which parses.
#[test]
fn an_undeclared_name_in_a_file_body_is_reported_with_a_suggestion() {
    let world = World::with_template(
        r#"
name = "typo"

[questions.project_name]
type = "string"
default = "demo"
"#,
        &[("Cargo.toml.jinja", "name = \"{{ projct_name }}\"\n")],
    );
    let scratch = Scratch::new();

    // A warning, not an error: the renderer is still lenient by default, and
    // failing on something that renders today would be the flag day this
    // staging exists to avoid.
    let output = scratch.lint(&world.template.source(), &[]).success();
    assert_eq!(codes(&output), ["tpl::lint::undeclared"]);

    let json = output.json();
    let help = json["diagnostics"][0]["help"].as_str().expect("help");
    assert!(help.contains("project_name"), "no suggestion in: {help}");

    let args = ["lint", &world.template.source()];
    let plain = common::tpl(&world.template.repo, &args).success();
    let colored = common::tpl_colored(&world.template.repo, &args).success();
    assert!(plain.stderr.contains("`projct_name`"), "{}", plain.stderr);
    assert!(
        colored.stderr.contains("\x1b[36mprojct_name\x1b[0m"),
        "{}",
        colored.stderr
    );
    assert!(
        !colored.stderr.contains("`projct_name`"),
        "{}",
        colored.stderr
    );
}

/// The gap #88 closes: `docs_accent` is declared, so `undeclared` has nothing
/// to say, but it has no value at all when `docs` is false — reading it
/// unguarded renders fine today and fails once `strict` becomes the default,
/// with nobody warned beforehand.
#[test]
fn a_when_gated_question_read_outside_its_guard_is_reported() {
    let world = World::with_template(
        r#"
name = "probe"

[questions.docs]
type = "boolean"
default = true

[questions.docs_accent]
type = "string"
when = "{{ docs }}"
default = "blue"
"#,
        &[("mkdocs.yml.jinja", "accent: {{ docs_accent }}\n")],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert_eq!(codes(&output), ["tpl::lint::unguarded_gate"]);

    let json = output.json();
    let message = json["diagnostics"][0]["message"].as_str().expect("message");
    assert!(message.contains("docs_accent"), "no name in: {message}");
}

/// The opt-in ADR-025 adds (issue #117): a question that always has a value,
/// `when` or not, is nothing to guard against.
#[test]
fn a_default_when_skipped_question_read_bare_is_not_reported() {
    let world = World::with_template(
        r#"
name = "probe"

[questions.docs]
type = "boolean"
default = true

[questions.docs_accent]
type = "string"
when = "{{ docs }}"
default = "blue"
default_when_skipped = true
"#,
        &[("mkdocs.yml.jinja", "accent: {{ docs_accent }}\n")],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert!(codes(&output).is_empty(), "{:?}", codes(&output));
}

/// The three forms the docs recommend, all accepted.
#[rstest]
#[case("{% if docs_accent is defined %}accent: {{ docs_accent }}{% endif %}\n")]
#[case(
    "{% if docs_accent is not defined %}accent: none{% else %}accent: {{ docs_accent }}{% endif %}\n"
)]
#[case("accent: {{ docs_accent | default('blue') }}\n")]
fn a_guarded_read_of_a_gated_question_is_not_reported(#[case] body: &str) {
    let world = World::with_template(
        r#"
name = "probe"

[questions.docs]
type = "boolean"
default = true

[questions.docs_accent]
type = "string"
when = "{{ docs }}"
default = "blue"
"#,
        &[("mkdocs.yml.jinja", body)],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert!(codes(&output).is_empty(), "{:?}", codes(&output));
}

/// A question with no `when` at all is never absent, so reading it bare is
/// unremarkable — this is what every other lint test already relies on.
#[test]
fn an_ungated_question_read_bare_is_not_reported() {
    let world = World::with_template(
        r#"
name = "probe"

[questions.project_name]
type = "string"
default = "demo"
"#,
        &[("Cargo.toml.jinja", "name = \"{{ project_name }}\"\n")],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert!(codes(&output).is_empty(), "{:?}", codes(&output));
}

/// The bug report itself: an `{% import %}` alias binds `stack` in the same
/// namespace as the `stack` question. `{% if stack == "b" %}` then compares a
/// module with a string. That is never true, never an error, and `strict = true`
/// does not help because nothing is undefined.
#[test]
fn an_import_alias_matching_a_question_is_reported() {
    let world = World::with_shared_template(
        r#"
name = "probe"
strict = true

[questions.stack]
type = "choice"
choices = ["a", "b"]
default = "b"
"#,
        &[(
            "a.txt.jinja",
            "{%- import \"macros/m.jinja\" as stack -%}\n\
             stack is b: {% if stack == \"b\" %}YES{% else %}NO{% endif %}\n",
        )],
        &[("macros/m.jinja", "{% macro noop() %}{% endmacro %}")],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert_eq!(codes(&output), ["tpl::lint::shadowed_name"]);

    let json = output.json();
    let message = json["diagnostics"][0]["message"].as_str().expect("message");
    assert!(message.contains("stack"), "no name in: {message}");
}

/// An alias that names nothing the manifest declares is unremarkable.
#[test]
fn an_import_alias_matching_nothing_declared_is_not_reported() {
    let world = World::with_shared_template(
        r#"
name = "fine"

[questions.project_name]
type = "string"
default = "demo"
"#,
        &[(
            "a.txt.jinja",
            "{% import \"macros/m.jinja\" as helpers %}{{ helpers.noop() }}\n",
        )],
        &[("macros/m.jinja", "{% macro noop() %}{% endmacro %}")],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert!(codes(&output).is_empty(), "{:?}", codes(&output));
}

/// The bug report itself (#115): `namespace` is one of the four global functions
/// MiniJinja registers, and the question is absent, not undefined, whenever
/// `kind != "lib"`. Neither `strict = true` nor the manifest catches it, but this
/// does.
#[test]
fn a_gated_question_named_after_a_builtin_is_reported() {
    let world = World::with_template(
        r#"
name = "probe"
strict = true

[questions.kind]
type = "string"
default = "python"

[questions.namespace]
type = "string"
when = "{{ kind == 'lib' }}"
default = ""
"#,
        &[("keep.txt", "kept\n")],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert_eq!(codes(&output), ["tpl::lint::shadowed_builtin"]);

    let json = output.json();
    let message = json["diagnostics"][0]["message"].as_str().expect("message");
    assert!(message.contains("namespace"), "no name in: {message}");
}

#[test]
fn a_declared_name_and_a_builtin_are_not_reported() {
    let world = World::with_template(
        r#"
name = "fine"

[questions.project_name]
type = "string"
default = "demo"

[computed]
slug = "{{ project_name | lower }}"
"#,
        &[(
            "out.txt.jinja",
            // `loop` is MiniJinja's; `data` and `template` are namespaces.
            "{{ project_name }} {{ slug }} {{ template.name }}\n\
             {% for x in [1, 2] %}{{ loop.index }}{% endfor %}\n",
        )],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert!(codes(&output).is_empty(), "{:?}", codes(&output));
}

/// `matrix` belongs to GitHub Actions, not to the template. Reporting it as
/// undeclared would advise declaring a name the author must not declare — so
/// the leaked-expression finding suppresses it.
#[test]
fn a_github_expression_is_not_also_reported_as_undeclared() {
    let world = World::with_template(
        r#"name = "leaky""#,
        &[("ci.yaml.jinja", "runs-on: ${{ matrix.os }}\n")],
    );
    let scratch = Scratch::new();

    let output = scratch.lint(&world.template.source(), &[]).success();
    assert_eq!(codes(&output), ["tpl::lint::foreign_expression"]);
}

// --- `--deny` and `--allow` -------------------------------------------------
//
// A template that has decided a warning must never ship needs a way to say so
// without a second lint run and a JSON round-trip. See issue #46.

/// Two warnings and one error, so that a whole-severity rule and a per-code
/// rule can be told apart.
fn mixed() -> World {
    World::with_template(
        r#"
name = "mixed"

[questions]
project_name = { type = "string", default = "demo" }
"#,
        &[
            ("ci.yaml.jinja", "runs-on: ${{ matrix.os }}\n"),
            ("README.md.jinja", "# {{ typo }}\n"),
        ],
    )
}

#[test]
fn quiet_lint_keeps_findings_visible_but_json_does_not_duplicate_them() {
    let world = mixed();
    let scratch = Scratch::new();
    for deny in [false, true] {
        let mut args = vec!["--quiet"];
        if deny {
            args.extend(["--deny", "warnings"]);
        }
        let output = scratch
            .lint_text(&world.template.source(), &args)
            .code(i32::from(deny));
        assert!(output.stderr.contains("tpl::lint::foreign_expression"));
        assert!(output.stderr.contains("ci.yaml.jinja"));
        if deny {
            assert!(output.stderr.contains("denied"));
        }
        let json = scratch
            .lint(&world.template.source(), &args)
            .code(i32::from(deny));
        assert!(json.stderr.is_empty(), "{}", json.stderr);
        assert_eq!(json.json()["warnings"], 2);
    }
    world
        .template
        .repo
        .write("template/broken.jinja", "{% if %}")
        .commit_all("broken syntax");
    scratch
        .lint_text(&world.template.source(), &["--quiet"])
        .failure()
        .says("tpl::lint::syntax");
}

#[test]
fn denying_warnings_makes_a_warning_fail_the_lint() {
    let world = mixed();
    let scratch = Scratch::new();

    let output = scratch
        .lint(&world.template.source(), &["-D", "warnings"])
        .failure();

    let json = output.json();
    assert_eq!(
        json["errors"], 0,
        "no rule was broken that is fatal by nature"
    );
    assert_eq!(json["warnings"], 2);
    assert_eq!(json["denied"], 2);
}

/// The severity is the template's; `denied` is this run's policy. Collapsing
/// the two would lose the difference a caller needs.
#[test]
fn a_denied_warning_keeps_its_severity_in_json() {
    let world = mixed();
    let scratch = Scratch::new();

    let output = scratch
        .lint(
            &world.template.source(),
            &["-D", "tpl::lint::foreign_expression"],
        )
        .failure();

    let json = output.json();
    let foreign = json["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .find(|d| d["code"] == "tpl::lint::foreign_expression")
        .expect("the foreign expression finding")
        .clone();
    assert_eq!(foreign["severity"], "warning");
    assert_eq!(foreign["denied"], true);
    assert_eq!(json["denied"], 1);
}

#[test]
fn denying_one_code_leaves_the_other_warnings_passing() {
    let world = mixed();
    let scratch = Scratch::new();

    let output = scratch
        .lint(&world.template.source(), &["-D", "tpl::lint::undeclared"])
        .failure();

    let json = output.json();
    assert_eq!(json["denied"], 1);
    assert_eq!(json["warnings"], 2, "both are still reported");
}

#[test]
fn an_allowed_code_disappears_from_the_report_and_the_counts() {
    let world = mixed();
    let scratch = Scratch::new();

    let output = scratch
        .lint(&world.template.source(), &["-A", "tpl::lint::undeclared"])
        .success();

    assert_eq!(codes(&output), ["tpl::lint::foreign_expression"]);
    assert_eq!(output.json()["warnings"], 1);
}

/// The composition the flag pair exists for: everything fatal, except the one
/// code a template is still migrating away from.
#[test]
fn a_named_allow_makes_an_exception_to_denied_warnings() {
    let world = mixed();
    let scratch = Scratch::new();

    let output = scratch
        .lint(
            &world.template.source(),
            &["-D", "warnings", "-A", "tpl::lint::undeclared"],
        )
        .failure();

    let json = output.json();
    assert_eq!(codes(&output), ["tpl::lint::foreign_expression"]);
    assert_eq!(json["denied"], 1);
}

/// Precedence is by specificity, not by position. A CI fragment that reorders
/// its arguments must not change what the build means.
#[test]
fn the_order_of_deny_and_allow_does_not_matter() {
    let world = mixed();
    let scratch = Scratch::new();

    let first = scratch
        .lint(
            &world.template.source(),
            &["-D", "warnings", "-A", "tpl::lint::undeclared"],
        )
        .failure();
    let second = scratch
        .lint(
            &world.template.source(),
            &["-A", "tpl::lint::undeclared", "-D", "warnings"],
        )
        .failure();

    assert_eq!(first.json(), second.json());
}

#[test]
fn denying_warnings_still_succeeds_when_there_are_none() {
    let world = World::with_template(r#"name = "sound""#, &[("README.md", "hello\n")]);
    let scratch = Scratch::new();

    scratch
        .lint(&world.template.source(), &["-D", "warnings"])
        .success();
}

/// A misspelled code that was accepted would deny nothing, and the failure
/// would be a green CI run — the one outcome nobody checks.
#[test]
fn an_unknown_denied_code_is_rejected() {
    let world = mixed();
    let scratch = Scratch::new();

    let output = scratch
        .lint(&world.template.source(), &["-D", "tpl::lint::undeclare"])
        .failure();

    assert_eq!(output.error_code(), "tpl::lint::unknown_code");
}

#[test]
fn denying_and_allowing_the_same_code_is_rejected() {
    let world = mixed();
    let scratch = Scratch::new();

    let output = scratch
        .lint(
            &world.template.source(),
            &["-D", "tpl::lint::undeclared", "-A", "tpl::lint::undeclared"],
        )
        .failure();

    assert_eq!(output.error_code(), "tpl::lint::conflicting_level");
}

#[test]
fn the_text_report_marks_a_denied_warning() {
    let world = mixed();
    let scratch = Scratch::new();

    scratch
        .lint_text(&world.template.source(), &["-D", "warnings"])
        .failure()
        .says("warning[tpl::lint::foreign_expression] (denied)")
        .says("0 error(s), 2 warning(s)")
        .says("2 warning(s) denied, which fails the lint");
}

// --- migrations --------------------------------------------------------
//
// See `docs/architecture/adr/024-template-migrations.md`. What `lint` can check about a
// migration file is only its shape — it has no project, and so no previous
// rendered tree to validate a move's `from`/`to` against.

#[test]
fn a_sound_migration_is_not_flagged() {
    let dir = tempfile::tempdir().expect("tempdir");
    let template = Template::standard(dir.path());
    template.repo.write(
        "migrations/000-move.toml",
        "message = \"moved a file\"\n[[moves]]\nfrom = \"a\"\nto = \"b\"\n",
    );
    template.repo.commit_all("feat: add a migration");
    let scratch = Scratch::new();

    let output = scratch.lint(&template.source(), &[]).success();
    assert!(codes(&output).is_empty(), "{:?}", codes(&output));
}

#[test]
fn a_migration_that_is_not_valid_toml_is_an_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let template = Template::standard(dir.path());
    template
        .repo
        .write("migrations/000-broken.toml", "this is not [ valid toml");
    template.repo.commit_all("feat: add a broken migration");
    let scratch = Scratch::new();

    let output = scratch.lint(&template.source(), &[]).failure();
    assert!(
        codes(&output).contains(&"tpl::lint::invalid_migration".to_string()),
        "{:?}",
        codes(&output)
    );
}

#[test]
fn a_migration_with_both_message_and_message_file_is_an_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let template = Template::standard(dir.path());
    template.repo.write(
        "migrations/000-conflicting.toml",
        "message = \"a\"\nmessage_file = \"NOTE.md\"\n",
    );
    template
        .repo
        .commit_all("feat: add a conflicting migration");
    let scratch = Scratch::new();

    let output = scratch.lint(&template.source(), &[]).failure();
    assert!(
        codes(&output).contains(&"tpl::lint::invalid_migration".to_string()),
        "{:?}",
        codes(&output)
    );
}

#[test]
fn a_migration_message_file_that_does_not_exist_is_an_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let template = Template::standard(dir.path());
    template
        .repo
        .write("migrations/000-note.toml", "message_file = \"NEXT.md\"\n");
    template.repo.commit_all("feat: add a migration");
    let scratch = Scratch::new();

    let output = scratch.lint(&template.source(), &[]).failure();
    assert!(
        codes(&output).contains(&"tpl::lint::missing_migration_file".to_string()),
        "{:?}",
        codes(&output)
    );
}

#[test]
fn a_migration_message_file_the_template_contains_is_accepted() {
    let dir = tempfile::tempdir().expect("tempdir");
    let template = Template::standard(dir.path());
    template
        .repo
        .write("migrations/000-note.toml", "message_file = \"NEXT.md\"\n");
    template.repo.write("NEXT.md", "read this\n");
    template.repo.commit_all("feat: add a migration");
    let scratch = Scratch::new();

    let output = scratch.lint(&template.source(), &[]).success();
    assert!(codes(&output).is_empty(), "{:?}", codes(&output));
}

/// An expression depends on answers a lint has none of — the same exception
/// `check_note_file` makes for `note_file`.
#[test]
fn a_migration_message_file_that_is_an_expression_is_not_checked() {
    let dir = tempfile::tempdir().expect("tempdir");
    let template = Template::standard(dir.path());
    template.repo.write(
        "migrations/000-note.toml",
        "message_file = \"{% if ci %}CI.md{% endif %}\"\n",
    );
    template.repo.commit_all("feat: add a migration");
    let scratch = Scratch::new();

    let output = scratch.lint(&template.source(), &[]).success();
    assert!(codes(&output).is_empty(), "{:?}", codes(&output));
}

/// Something a lint run has no way to check: whether `from` exists in some
/// project's previously rendered tree. Not flagged here — refused at
/// `update` time instead, where a previous tree actually exists.
#[test]
fn a_move_naming_a_path_that_may_not_exist_anywhere_is_not_a_lint_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let template = Template::standard(dir.path());
    template.repo.write(
        "migrations/000-move.toml",
        "[[moves]]\nfrom = \"anything\"\nto = \"anywhere\"\n",
    );
    template.repo.commit_all("feat: add a migration");
    let scratch = Scratch::new();

    let output = scratch.lint(&template.source(), &[]).success();
    assert!(codes(&output).is_empty(), "{:?}", codes(&output));
}

/// Every path a template names is relative to its repository, so `./` is
/// accepted for a note and a migration message as it is for data.
#[test]
fn a_leading_current_directory_is_accepted_in_note_and_message_paths() {
    let world = common::World::with_shared_template(
        "name = 'demo'\nnote_file = './NEXT.md'\n",
        &[("a.txt", "one\n")],
        &[("NEXT.md", "Read the guide.\n")],
    );
    let source = world.template.source();
    common::tpl(&world.project, &["lint", &source]).success();
    world.init(&[]).success().says("Read the guide.");

    world.add_migration("001-note.toml", "message_file = './NEXT.md'\n");
    common::tpl(&world.project, &["lint", &source]).success();
    let update = common::tpl(&world.project, &["--json", "update", "--defaults"])
        .success()
        .json();
    assert_eq!(update["migrations"][0]["message"], "Read the guide.\n");
}
