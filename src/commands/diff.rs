//! `git tpl diff`

use std::process::Command;

use tpl::git::GitBackend;
use tpl::ops::{self, OpError};

use super::{Session, answering, report_ignored, report_ignored_paths, supplied, trust, write_out};
use crate::cli::{ColorChoice, DiffArgs, GlobalArgs};
use crate::prompt::{Confirmer, Interactive};
use crate::theme::{muted, warning};

/// Announce the paths a merge could not resolve on its own.
///
/// Chrome, not data: it goes to stderr, so a piped patch stays a patch. It is
/// a warning all the same, so `--quiet` keeps it.
/// The exit code stays zero — a conflicting preview is a correct answer to the
/// question asked, and the whole point of looking before merging.
fn report_conflicts(ctx: &Session, conflicts: &[String]) {
    if conflicts.is_empty() {
        return;
    }
    let files = if conflicts.len() == 1 {
        "file"
    } else {
        "files"
    };
    ctx.out.alert(warning(
        &ctx.out.theme,
        &format!(
            "{} {files} would conflict; shown with conflict markers",
            conflicts.len()
        ),
    ));
    for path in conflicts {
        ctx.out
            .alert(muted(&ctx.out.theme, &format!("         {path}")));
    }
    ctx.out.blank();
}

pub fn run(args: DiffArgs, global: &GlobalArgs) -> Result<u8, OpError> {
    let ctx = Session::discover(global)?;
    let rendered = preview(&ctx, args.dirty, &args.answers)?;
    let against = rendered.as_ref().map(|preview| preview.commit);

    // `--exit-code` reports *difference*, in Git's own convention, so that CI
    // can assert "the template output has not drifted" without parsing
    // anything. Deliberately not conflict: a conflicting preview is a correct
    // answer to the question asked, and turning it into a failure would make
    // the flag useless on exactly the repositories that need it.
    let code = |changed: bool| {
        if changed && args.exit_code {
            crate::exit::FAILURE
        } else {
            crate::exit::SUCCESS
        }
    };

    // JSON first: it subsumes every other mode, and it is the one that carries
    // the conflicts as *data*. In text output they are chrome on stderr, which
    // is right for a human reading a patch and useless to a caller — and
    // "which files would conflict" is the single most valuable thing to know
    // before merging.
    if global.json {
        let preview = ops::diff_stat(&ctx.repo, &ctx.root, &args.paths, args.reverse, against)?;
        let stats = &preview.changes;
        println!(
            "{}",
            crate::report::success(serde_json::json!({
                "conflicts": preview.conflicts,
                "ignoredAnswers": rendered.as_ref().map(|preview| preview.ignored_answers.as_slice()).unwrap_or_default(),
                "changes": stats.iter().map(|s| serde_json::json!({
                    "path": s.path,
                    "kind": s.kind.as_str(),
                    "insertions": s.insertions,
                    "deletions": s.deletions,
                    "binary": s.binary,
                })).collect::<Vec<_>>(),
                "insertions": stats.iter().map(|s| s.insertions).sum::<usize>(),
                "deletions": stats.iter().map(|s| s.deletions).sum::<usize>(),
            }))
        );
        return Ok(code(!stats.is_empty()));
    }

    // `--name-only` wins when both are given: it is the machine-readable mode,
    // and a caller piping it should never receive a summary.
    if args.name_only {
        let preview = ops::diff_changes(&ctx.repo, &ctx.root, &args.paths, args.reverse, against)?;
        if preview.changes.is_empty() {
            ctx.out.say(muted(&ctx.out.theme, "No differences."));
            return Ok(code(false));
        }
        report_conflicts(&ctx, &preview.conflicts);
        // Paths go to stdout: `git tpl diff --name-only | xargs` is an
        // obvious thing to do, and it must not receive decoration.
        let paths: String = preview
            .changes
            .iter()
            .map(|c| format!("{}\n", c.path))
            .collect();
        write_out(paths.as_bytes())?;
        return Ok(code(true));
    }

    let preview = ops::diff_preview(&ctx.repo, &ctx.root, args.reverse, against)?;
    // Difference is a property of the trees, not of a pager or diff driver's
    // output/status. In particular, quitting a pager must not change CI's answer.
    let changed = !ctx
        .repo
        .diff_trees(Some(preview.from), preview.to, &args.paths)?
        .is_empty();
    if changed {
        report_conflicts(&ctx, &preview.conflicts);
        display(&ctx, &preview, &args, global.color)?;
    } else {
        ctx.out.say(muted(&ctx.out.theme, "No differences."));
    }
    Ok(code(changed))
}

/// Git owns presentation, including pager precedence and terminal detection.
fn display(
    ctx: &Session,
    preview: &ops::DiffEndpoints,
    args: &DiffArgs,
    color: ColorChoice,
) -> Result<(), OpError> {
    let mut command = Command::new("git");
    // Presentation must use the same repository as the completed preview,
    // even when invoked from a Git hook with repository-selection variables.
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
    command
        .current_dir(&ctx.root)
        .arg("--git-dir")
        .arg(ctx.repo.git_dir())
        .arg("--work-tree")
        .arg(&ctx.root)
        .arg("diff");
    if args.stat {
        command.arg("--stat");
    }
    // Passing --color=auto would override color.diff=always/never. Only an
    // explicit policy should supersede the user's native Git configuration.
    match color {
        ColorChoice::Always => {
            command.arg("--color=always");
        }
        ColorChoice::Never => {
            command.arg("--color=never");
        }
        ColorChoice::Auto => {}
    }
    command
        .arg(preview.from.to_string())
        .arg(preview.to.to_string())
        .arg("--")
        .args(&args.paths);
    // Inherited stdout is essential: capturing then printing would make Git
    // see a pipe and bypass delta (and every other configured pager).
    let status = command.status().map_err(|error| OpError::DiffDisplay {
        reason: error.to_string(),
    })?;
    if status.success() {
        return Ok(());
    }
    // Git normally handles a pager closing its pipe itself. On Unix it may
    // instead terminate with SIGPIPE when the user quits a long diff early.
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if status.signal() == Some(13) {
            return Ok(());
        }
    }
    Err(OpError::DiffDisplay {
        reason: status.to_string(),
    })
}

/// Render the template now, when `--dirty` asks for a preview of it.
///
/// The result is a commit no ref points at, so nothing is written that a later
/// `update` would have to reconcile with.
fn preview(
    ctx: &Session,
    dirty: bool,
    answers: &crate::cli::AnswerArgs,
) -> Result<Option<ops::Preview>, OpError> {
    if !dirty {
        return Ok(None);
    }
    let preferences = tpl::gitconfig::Preferences::load(&ctx.repo)?;
    let mut prompter = Interactive;
    let mut confirmer = Confirmer(ctx.out.theme.clone());
    ops::render_preview(
        &ctx.repo,
        &ctx.root,
        supplied(answers)?,
        true,
        answers.strict_answers,
        &ctx.user,
        &ctx.access,
        answering(answers, preferences.interactive, &mut prompter),
        trust(answers, false, preferences.interactive, &mut confirmer),
    )
    .map(|preview| {
        // Warned here rather than swallowed: a `--dirty` diff that quietly
        // omitted the files a `.gitignore` removed would understate the change.
        report_ignored_paths(&ctx.out, &preview.ignored);
        report_ignored(&ctx.out, &preview.ignored_answers);
        Some(preview)
    })
}
