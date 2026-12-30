//! How a failure looks in a terminal, asserted on the binary's own output.
//!
//! The layout itself belongs to `miette-console`. These tests hold the options
//! git-tpl passes to it, and what a user must be able to read in a report.

mod common;

use common::{World, tpl, tpl_colored, tpl_with_env};

/// A template whose only file fails to render, with the reason in a cause.
fn failing() -> World {
    World::with_template(
        "name = \"demo\"\n",
        &[("a.txt.jinja", "{{ x | nosuchfilter }}")],
    )
}

fn init(world: &World, extra: &[&str], colored: bool) -> common::Output {
    let source = world.template.source();
    let mut args = vec!["init", source.as_str(), "--defaults"];
    args.extend_from_slice(extra);
    let run = if colored { tpl_colored } else { tpl };
    run(&world.project, &args).failure()
}

#[test]
fn a_cause_keeps_its_own_code_and_help() {
    let output = init(&failing(), &[], false);
    output
        .says("tpl::render::content\n\n  x failed to render `a.txt.jinja`\n")
        .says("  `-> tpl::eval::expression\n")
        .says("        x failed to evaluate `a.txt.jinja`\n")
        // Each authored line stays on its own line, under the help text.
        .says("        help: expression: {{ x | nosuchfilter }}\n              reason: ");
}

#[test]
fn colour_replaces_backticks_and_selects_unicode_drawings() {
    let world = failing();
    let colored = init(&world, &[], true);
    colored
        .says("\x1b[36ma.txt.jinja\x1b[0m")
        .says("╰─▶ ")
        .silent_about("`a.txt.jinja`");
    let plain = init(&world, &[], false);
    assert!(!plain.stderr.contains('\x1b'), "{}", plain.stderr);
}

/// `--verbose` makes codes clickable, which takes escape sequences.
#[test]
fn verbose_links_are_only_written_with_colour() {
    let world = World::with_template(
        "name = \"demo\"\n[data.x]\nsource = \"https://example.invalid/x.toml\"\n",
        &[("a.txt.jinja", "{{ data.x }}")],
    );
    init(&world, &["--verbose"], true).says("\x1b]8;;https://");
    let plain = init(&world, &["--verbose"], false).says("tpl::data::untrusted (https://");
    assert!(!plain.stderr.contains('\x1b'), "{}", plain.stderr);
}

/// A template is untrusted input, and its text ends up in our messages.
#[test]
fn a_template_cannot_send_escape_sequences_through_an_error() {
    let world = World::with_template(
        "name = \"demo\"\n[data.x]\nsource = \"\\u001b[31mred.toml\"\n",
        &[("a.txt.jinja", "{{ data.x }}")],
    );
    let plain = init(&world, &[], false).says("source: red.toml");
    assert!(!plain.stderr.contains('\x1b'), "{}", plain.stderr);
}

/// Without its backticks, the report would name a file that does not exist.
#[test]
fn a_file_name_with_backticks_is_shown_as_it_is() {
    let world = World::with_template(
        "name = \"demo\"\n",
        &[("a`b`c.txt.jinja", "{{ x | nosuchfilter }}")],
    );
    init(&world, &[], true).says("failed to render `a`b`c.txt.jinja`\n");
}

/// Screen reader users set this, and the reason is often only in a cause.
#[test]
fn a_report_without_drawings_keeps_the_code_and_help_of_a_cause() {
    let world = failing();
    let args = ["init", &world.template.source(), "--defaults"];
    tpl_with_env(&world.project, &args, &[("NO_GRAPHICS", "1")])
        .failure()
        .says("Caused by: failed to evaluate `a.txt.jinja`\n")
        .says("cause help: expression: {{ x | nosuchfilter }}\n")
        .says("cause code: tpl::eval::expression\n")
        .silent_about("`->");
}

/// A path cut in the middle can be neither copied, clicked nor searched for.
/// macOS shows this first: its temporary directories have very long paths.
#[test]
fn a_path_longer_than_a_line_is_not_split() {
    let world = World::new();
    let missing = format!("/{}/absent.toml", "long".repeat(20));
    world
        .init(&["--answers-from", &missing])
        .failure()
        .says(&missing);
}
