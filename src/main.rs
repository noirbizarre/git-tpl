//! The `git-tpl` binary.
//!
//! A thin frontend over the `tpl` library. Everything of substance lives
//! there, so that `gh-tpl` — or any other frontend — reuses it rather than
//! reimplementing it.

// The same waiver as the library: several error enums carry miette diagnostic
// payloads, which makes them large. See src/lib.rs.
#![allow(clippy::result_large_err)]

mod cli;
mod commands;
mod exit;
mod prompt;
mod report;
mod theme;

use std::ffi::OsString;
use std::process::ExitCode;

use clap::{Arg, ArgAction, CommandFactory, Parser};
use console_colors::{Stream, detect_stream, set_color_choice};
use miette::Report;
use miette_console::{Backticks, ConsoleHandler};

use cli::{Cli, Command};

fn main() -> ExitCode {
    let cli = parse_cli();

    // Before any detection: choisir and indicatif follow `console`, whose own
    // detection reads fewer variables and knows nothing about `--color`.
    set_color_choice(cli.global.color.into());
    console::set_colors_enabled(detect_stream(Stream::Stdout).has_color());
    console::set_colors_enabled_stderr(detect_stream(Stream::Stderr).has_color());

    install_diagnostic_hook(&cli);

    let result = match cli.command {
        Command::New => commands::new(&cli.global),
        Command::Cache(args) => commands::cache(args, &cli.global),
        // Every command returns its own exit code. Most only return SUCCESS,
        // but deciding some codes here and others in `status`, `lint`, `test`
        // and `diff` is how the two would come to disagree.
        Command::Init(args) => commands::init(args, &cli.global),
        Command::Update(args) => commands::update(args, &cli.global),
        Command::Switch(args) => commands::switch(args, &cli.global),
        Command::Pull(args) => commands::pull(args, &cli.global),
        Command::Render(args) => commands::render(args, &cli.global),
        Command::Lint(args) => commands::lint(args, &cli.global),
        Command::Test(args) => commands::test(args, &cli.global),
        Command::Questions(args) => commands::questions(args, &cli.global),
        Command::Context(args) => commands::context(args, &cli.global),
        Command::Status(args) => commands::status(args, &cli.global),
        Command::Log(args) => commands::log(args, &cli.global),
        Command::Diff(args) => commands::diff(args, &cli.global),
        Command::Show(args) => commands::show(args, &cli.global),
        Command::Merge(args) => commands::merge(args, &cli.global),
        Command::Backport(args) => commands::backport(args, &cli.global),
        Command::Fetch(args) => commands::fetch(args, &cli.global),
        Command::Push(args) => commands::push(args, &cli.global),
        Command::Completion(args) => commands::completion(args, &cli.global),
        Command::Man(args) => commands::man(args, &cli.global),
    };

    match result {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            if cli.global.json {
                // Stdout, and still a non-zero exit. A caller reads the code
                // to branch and the exit status to fail; neither substitutes
                // for the other.
                // Nothing is left to tell about a stdout that cannot be
                // written: the exit status below already says it failed.
                let _ = commands::write_json(&report::error(&error));
            } else {
                // `{:?}` is miette's rendered diagnostic — the code, the help,
                // the source snippet — not the derive output. `{}` would print
                // only the one-line message and throw away everything that
                // makes the error useful.
                eprintln!("{:?}", Report::new(error));
            }
            ExitCode::from(exit::FAILURE)
        }
    }
}

/// Parse the arguments, or print what clap has to say about them and exit.
fn parse_cli() -> Cli {
    let argv: Vec<_> = std::env::args_os().collect();
    Cli::try_parse_from(&argv).unwrap_or_else(|message| {
        set_color_choice(requested_color(&argv).into());
        // Clap has one color setting for both streams. Help goes to stdout and
        // errors go to stderr: asking the wrong one puts escape codes in a file
        // when only the other is a terminal.
        let stream = if message.use_stderr() {
            Stream::Stderr
        } else {
            Stream::Stdout
        };
        let color = if detect_stream(stream).has_color() {
            clap::ColorChoice::Always
        } else {
            clap::ColorChoice::Never
        };
        // Parsed again, because a message keeps the color setting of the command that produced it.
        match Cli::command().color(color).try_get_matches_from(&argv) {
            Err(message) => message.exit(),
            Ok(_) => message.exit(),
        }
    })
}

/// The value of `--color` in arguments that did not produce a [`Cli`].
fn requested_color(argv: &[OsString]) -> cli::ColorChoice {
    // Probe the actual grammar rather than scanning argv: option values and
    // tokens after `--` must never become accidental color instructions.
    // Help/version actions must be inert because ignore_errors only suppresses
    // failures, not the successful early exits used to display help and version.
    Cli::command()
        .ignore_errors(true)
        .disable_help_subcommand(true)
        .disable_help_flag(true)
        .disable_version_flag(true)
        .arg(
            Arg::new("probe_help")
                .short('h')
                .long("help")
                .global(true)
                .action(ArgAction::Count),
        )
        .arg(
            Arg::new("probe_version")
                .short('V')
                .long("version")
                .action(ArgAction::Count),
        )
        .get_matches_from(argv)
        .get_one("color")
        .copied()
        .unwrap_or(cli::ColorChoice::Auto)
}

/// Configure how diagnostics are rendered.
fn install_diagnostic_hook(cli: &Cli) {
    // Under `--json` nothing reaches miette's renderer, so installing a hook
    // would only decide the appearance of output that is never produced.
    if cli.global.json {
        return;
    }

    let colored = detect_stream(Stream::Stderr).has_color();
    let verbose = cli.global.verbose > 0;

    // Ignored deliberately: the hook can only fail if one is already
    // installed, which cannot happen this early. Refusing to start over
    // terminal formatting would be absurd.
    let _ = ConsoleHandler::builder()
        // Plain output is ASCII too, so that a log stays readable anywhere.
        .unicode(colored)
        // Links are escape sequences too: plain output must not have them.
        .links(verbose && colored)
        .context_lines(2)
        // A path longer than a line stays whole, for the terminal to wrap: cut
        // by us, it could not be copied.
        .break_words(false)
        .formatter(Backticks)
        .build()
        .install();
}
