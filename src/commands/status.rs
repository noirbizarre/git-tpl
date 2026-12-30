//! `git tpl status`

use tpl::gitconfig::Preferences;
use tpl::ops::{self, OpError};

use super::{Session, report_ignored_paths};
use crate::cli::{GlobalArgs, StatusArgs};
use crate::theme::{command, field, transition};

pub fn run(args: StatusArgs, global: &GlobalArgs) -> Result<u8, OpError> {
    let ctx = Session::discover(global)?;
    // No overrides: `status` reports against the configured remote on purpose.
    // It prompts for nothing and pushes nothing, and a `--remote` that changed
    // only which remote a report compared against would be a flag whose effect
    // is invisible in the output it produces.
    let preferences = Preferences::load(&ctx.repo)?;
    let status = ops::status(
        &ctx.repo,
        &ctx.root,
        &preferences,
        &ctx.user,
        &ctx.access,
        args.dirty,
    )?;
    report_ignored_paths(&ctx.out, &status.ignored);

    if global.json {
        println!("{}", crate::report::success(json(&status)));
    } else {
        print_text(&ctx, &status);
    }

    Ok(if status.is_pending() {
        crate::exit::PENDING
    } else {
        crate::exit::SUCCESS
    })
}

fn print_text(ctx: &Session, status: &ops::Status) {
    ctx.out.blank();
    ctx.out
        .say(field(&ctx.out.theme, "Template", &status.source));
    ctx.out.say(field(&ctx.out.theme, "Ref", &status.ref_name));
    ctx.out.blank();

    let rendered = status
        .recorded
        .as_ref()
        .map(|r| r.describe_revision())
        .unwrap_or_else(|| "never rendered".into());

    let revision_line = match (
        &status.available_reference_description,
        status.template_moved,
    ) {
        (Some(available), true) => transition(
            &ctx.out.theme,
            &rendered,
            available,
            Some("template has moved"),
        ),
        (Some(available), false) if status.tip.is_none() => available.clone(),
        (_, _) => rendered.clone(),
    };
    ctx.out
        .say(field(&ctx.out.theme, "Revision", &revision_line));

    ctx.out.say(field(
        &ctx.out.theme,
        "Rendered",
        &match status.rendering_count {
            0 => "nothing yet".to_string(),
            1 => "1 rendering".to_string(),
            n => format!("{n} renderings"),
        },
    ));

    // Only shown when the rendering actually extended something -- an empty
    // "Extends:" line would ask every reader of an ordinary template to work
    // out why it says nothing.
    if let Some(chain) = status.recorded.as_ref().map(|r| &r.extends)
        && !chain.is_empty()
    {
        let described = chain
            .iter()
            .map(|(source, revision)| format!("{source}@{revision}"))
            .collect::<Vec<_>>()
            .join(", ");
        ctx.out.say(field(&ctx.out.theme, "Extends", &described));
    }

    if let Some(recorded) = &status.recorded {
        for child in &recorded.composed {
            let current = status
                .available_composed
                .as_ref()
                .and_then(|available| available.iter().find(|item| item.from == child.from));
            let rendered = format!(
                "{} at {} ({})",
                child.source,
                child.reference,
                child.revision.short()
            );
            let line = match current {
                Some(latest) if latest.revision != child.revision => transition(
                    &ctx.out.theme,
                    &rendered,
                    &format!(
                        "{} at {} ({})",
                        latest.source,
                        latest.reference,
                        latest.revision.short()
                    ),
                    Some("child has moved"),
                ),
                _ => rendered,
            };
            ctx.out.say(field(
                &ctx.out.theme,
                &format!("Compose {}", child.from),
                &line,
            ));
        }
    }

    ctx.out.say(field(
        &ctx.out.theme,
        "Merged",
        if status.tip.is_none() {
            "n/a"
        } else if status.merged {
            "yes"
        } else {
            "no — there is a rendering you have not taken"
        },
    ));

    if let Some((remote_ref, relation)) = &status.remote {
        ctx.out.say(field(
            &ctx.out.theme,
            "Remote",
            &format!("{remote_ref} — {}", relation.describe()),
        ));
    }

    ctx.out.say(field(
        &ctx.out.theme,
        "Worktree",
        if status.worktree_clean {
            "clean"
        } else {
            "dirty"
        },
    ));

    // Say what to do next, rather than leaving the reader to infer it.
    if status.template_moved || status.composed_moved {
        ctx.out.blank();
        ctx.out.say(if status.composed_moved {
            "A composed child has moved. Run:"
        } else {
            "The template has moved. Run:"
        });
        ctx.out.say(command(&ctx.out.theme, "git tpl update"));
    } else if status.tip.is_some() && !status.merged {
        ctx.out.blank();
        ctx.out
            .say("There is a rendering you have not merged. Run:");
        ctx.out.say(command(&ctx.out.theme, "git tpl diff"));
        ctx.out.say(command(&ctx.out.theme, "git tpl merge"));
    }
}

/// The machine-readable form.
///
/// camelCase keys, and `ref` rather than `refName`: this is consumed by
/// scripts and CI, where JSON is conventionally camelCase, and the names
/// follow the vocabulary of the text output rather than the field names of
/// `Status`. Renaming a key here is a breaking change.
fn json(status: &ops::Status) -> serde_json::Value {
    let recorded = status.recorded.as_ref();
    let mut result = serde_json::json!({
        "source": status.source,
        "id": status.id.as_str(),
        "ref": status.ref_name,
        "tip": status.tip.map(|o| o.to_hex()),
        "renderedReference": recorded.and_then(|r| r.reference.clone()),
        "renderedCommit": recorded.and_then(|r| r.revision.map(|c| c.to_hex())),
        "dirty": recorded.map(|r| r.dirty).unwrap_or(false),
        // Always an array, `[]` for a template with no `[extends]` -- a
        // script should not have to check for `null` before iterating, the
        // same rule every other field on this object already follows. What
        // was actually *rendered*, read from the trailers, not what the
        // configured `[extends]` resolves to now -- the same distinction
        // `renderedReference` draws against `availableReferenceDescription`.
        "renderedExtends": extends_json(recorded),
        "availableReferenceDescription": status.available_reference_description,
        "availableCommit": status.available_commit.map(|c| c.to_hex()),
        "templateMoved": status.template_moved,
        "merged": status.merged,
        "renderingCount": status.rendering_count,
        "remote": status.remote.as_ref().map(|(name, relation)| serde_json::json!({
            "ref": name,
            "ahead": relation.ahead,
            "behind": relation.behind,
        })),
        "worktreeClean": status.worktree_clean,
        "pending": status.is_pending(),
    });
    let previous = recorded.map(|r| r.composed.as_slice()).unwrap_or(&[]);
    if !previous.is_empty()
        || status
            .available_composed
            .as_ref()
            .is_some_and(|items| !items.is_empty())
    {
        result["renderedComposed"] = crate::report::composed(previous);
        result["availableComposed"] = status
            .available_composed
            .as_ref()
            .map(|items| crate::report::composed(items))
            .unwrap_or(serde_json::Value::Null);
        result["composedMoved"] = status.composed_moved.into();
    }
    result
}

/// The ancestor chain the last rendering recorded, nearest parent first.
///
/// Built from the raw trailer text (`Recorded::extends`), not re-resolved --
/// `status` already treats resolving the template as best-effort (a network
/// failure degrades `available*` to `null` rather than failing the whole
/// report), and this is what was actually rendered regardless of whether the
/// template can be reached right now.
fn extends_json(recorded: Option<&tpl::provenance::Recorded>) -> serde_json::Value {
    let chain = recorded.map(|r| r.extends.as_slice()).unwrap_or_default();
    serde_json::Value::Array(
        chain
            .iter()
            .map(|(source, revision)| serde_json::json!({ "source": source, "revision": revision }))
            .collect(),
    )
}
