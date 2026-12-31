//! The git-tpl binary.

#![allow(clippy::result_large_err)]

use std::process::ExitCode;

use clap::Parser;
use miette_console::ConsoleHandler;

mod cli;

use cli::{Cli, Command};

fn main() -> ExitCode {
    let args = Cli::parse();
    let verbose = args.verbose > 0 || std::env::var_os("RUST_BACKTRACE").is_some();
    install_diagnostic_handler(verbose);

    let result = match args.command {
        Command::Run => git_tpl::run(),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // Rendered here rather than returned as `miette::Result`, so the
            // exit code is chosen explicitly instead of inherited from
            // whatever the report wrapper decides.
            eprintln!("{:?}", miette::Report::new(error));
            ExitCode::FAILURE
        }
    }
}

/// Install the handler that renders miette's diagnostics.
///
/// `--verbose` (or `RUST_BACKTRACE`, so a bug report already carries it)
/// prints the full cause chain; otherwise only the primary diagnostic
/// shows, since a source error the user did not ask for is noise more
/// often than it is the answer. Colour is left to the handler's
/// auto-detection so `NO_COLOR`/`TERM=dumb` still produce plain output.
fn install_diagnostic_handler(verbose: bool) {
    // Installing only fails when a handler already exists, and `main` calls
    // this once, before any report is created.
    let _ = ConsoleHandler::builder().causes(verbose).build().install();
}
