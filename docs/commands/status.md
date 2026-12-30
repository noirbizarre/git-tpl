# `git tpl status`

The rendering count excludes internal migration rename commits and other commits without rendering provenance.

What is attached, where it is, and whether anything is pending.

Use [`git tpl log`](log.md) to read source commits up to the applied version,
or `git tpl log ..main` to inspect available template changes.

```sh
git tpl status [--dirty]
```

```console
$ git tpl status

Template:  https://github.com/noirbizarre/rust-library-template
Ref:       refs/tpl/github-com-noirbizarre-rust-library-template

Revision:  v1.3.0 (8b3e7d1) → v1.4.0 (4f2c1a9)   template has moved
Rendered:  2 renderings
Merged:    yes
Remote:    refs/remotes/origin/tpl/github-com-noirbizarre-rust-library-template — in sync
Worktree:  clean

The template has moved. Run:
  git tpl update
```

For a template rendered through an [`[extends]`](../reference/templates/format.md#extends) chain, an `Extends` line follows
`Rendered`, naming each ancestor the way the trailers do:

```console
Extends:   https://github.com/org/base-template@a1b2c3d
```

Absent entirely for a template with no chain.

## What each line means

**Template** — `source` from `.config/git.tpl.toml`, exactly as it is written there.

**Ref** — `refs/tpl/<id>`, and whether it exists locally at all.

**Revision** — the revision the ref was last rendered from, and what the configured `ref` resolves to *now*.
When they differ, the template has moved and an `update` has something to do.
Both sides are written as the name asked for plus the commit it resolved to, so a branch that moved is visible
even though its name did not change.

**Rendered** — how many renderings are on the ref.
Read from the [commit trailers](../architecture/git-model.md#what-is-in-the-commit).

**Extends** — the [`[extends]`](../reference/templates/format.md#extends) chain the last rendering recorded, nearest parent
first. Shown only when there is one.

**Merged** — whether the ref tip is an ancestor of `HEAD`.
`no` means there is a rendering you have not taken yet, and `git tpl diff` will show it.
`n/a` when nothing has been rendered.

**Remote** — the remote-tracking ref, and how the local ref compares to it.
Only shown when a remote copy exists.
`ahead` means you have renderings to `git tpl push`; `behind` means the remote-tracking rendering is ahead.
Run `git tpl fetch` to refresh that copy, then review its provenance and ancestry before
[conditionally fast-forwarding the local rendered ref](fetch.md).
Fetching alone never advances your local rendered ref.

**Worktree** — clean or dirty.
`update` and `merge` accept unstaged edits, and `merge` refuses staged changes.
`update --merge` and `switch --merge` need a clean worktree.

## Options

| Option | Meaning |
|---|---|
| `--dirty` | Resolve the template's working tree and conservatively mark it as needing a re-render. Local templates only. |
| [`--json`](../reference/json.md) | A global flag. The report on stdout as one object, instead of the human-readable report. Warnings still go to stderr. |

`--dirty` conservatively reports `templateMoved: true` whenever dirty input resolves,
even if the working tree is clean or its rendered content would be unchanged.
Status does not compare the newly rendered tree with the previous rendering to decide this flag.
Use `git tpl diff --dirty` for a content-sensitive merge preview without committing the template first.

## Exit codes

| Code | Meaning |
|---|---|
| `0` | No pending changes detected; availability may be unknown. |
| `1` | An error. |
| `2` | Something is pending — the template or a composed child moved, or the ref is not merged. |

Invalid command-line arguments also exit with `2`, before the command runs and without a report.
In CI, use `--json` to tell them apart: only a report has `pending`.

`pending` is true when the template moved, a composed child moved, or an existing rendered ref is unmerged.
Unknown availability does not set either movement flag, so exit `0` alone does not verify freshness.
Resolution failures, including unavailable sources or missing trust, can leave availability unknown.
Retained one-shot output permits resolving a removed source root, just as it does during update;
removing that root alone does not make availability unknown.

For a best-effort CI check, `--quiet` suppresses the report and leaves only the exit code:

```sh
git tpl status --quiet || echo "template drift detected"
```

For a stricter check, require a successful report, a recorded rendering, known parent availability,
known child availability whenever the report includes composition, and no detected pending changes:

```sh
status=$(git tpl --json status) || exit "$?"
printf '%s\n' "$status" | jq -e '
  .ok == true
  and .tip != null
  and .renderedCommit != null
  and .availableCommit != null
  and .pending == false
  and (if has("availableComposed") then .availableComposed != null else true end)
' >/dev/null
```

This rejects reported unknown availability as well as pending changes.
Composition fields are omitted when no recorded or successfully resolved children exist;
their absence cannot prove that a failed composition probe would not have selected new children.
Use `git tpl update --dry-run --defaults` when CI must also require a successful render and composition probe.

## JSON

```sh
git tpl --json status
```

```json
{
  "ok": true,
  "source": "https://github.com/noirbizarre/rust-library-template",
  "id": "github-com-noirbizarre-rust-library-template",
  "ref": "refs/tpl/github-com-noirbizarre-rust-library-template",
  "tip": "15b50a532551dd7929e38db9c69f9ae1f22fc182",
  "renderedReference": "v1.3.0",
  "renderedCommit": "8b3e7d1f7eee32eed1f846ccc477af18b4e605d6",
  "dirty": false,
  "renderedExtends": [],
  "availableReferenceDescription": "v1.4.0 (4f2c1a9)",
  "availableCommit": "4f2c1a9d5e6b7c8f9a0b1c2d3e4f5a6b7c8d9e0f",
  "templateMoved": true,
  "merged": true,
  "renderingCount": 2,
  "remote": {
    "ref": "refs/remotes/origin/tpl/github-com-noirbizarre-rust-library-template",
    "ahead": 0,
    "behind": 0
  },
  "worktreeClean": true,
  "pending": true
}
```

`remote` is `null` when no remote copy exists.
`dirty` records whether the rendering on the ref was produced from a template working tree rather than a commit.
It describes the recorded rendering, not whether `status --dirty` found a content change.
`renderedExtends` is the [`[extends]`](../reference/templates/format.md#extends) chain the last rendering recorded, nearest
parent first, as `{source, revision}` objects — `[]`, not `null`, for a template with no chain, read from the
`Template-Extends` trailers rather than re-resolved, so it still answers correctly when the template cannot be
reached right now.
`availableCommit` is `null` exactly when `availableReferenceDescription` is — no template resolves, typically because
fetching it failed.
`availableComposed` is an array when child probing succeeds and `null` when it cannot complete.
`renderedComposed`, `availableComposed` and `composedMoved` appear only when recorded or resolved children exist.
An empty available array means probing succeeded and selected no children; it is distinct from unknown availability.
When probing fails, `composedMoved` is false rather than evidence that the children are unchanged.
Child probing replays saved answers with the same compatibility rules as `update`,
including legacy comma-separated list answers, without rewriting the configuration.
Human output goes to stderr, so `--json` leaves stdout machine-readable.

## Detaching

There is no dedicated command for this — see
[why](../development/contributing.md). Removing the config is the whole thing:

```sh
git rm .config/git.tpl.toml
git commit -m "chore(tpl): detach from <template>"
```

Every git-tpl command that needs a project refuses cleanly afterwards, with a message saying there is no template
attached.

`refs/tpl/<id>` is left untouched. It is not pushed by a bare `git push` and costs nothing to keep — and it is
what a future `git tpl init` of the same template could use as a merge base again, rather than starting over with
an unrelated history.
