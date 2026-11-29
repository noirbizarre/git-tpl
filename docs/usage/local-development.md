# Local template development

Developing a template against a real project is a first-class workflow, not an afterthought.
You should never have to tag a release to find out whether a change renders correctly.

## The loop

```sh
cd my-project
git tpl init ../my-template
```

A local path is a template source like any other.
From then on:

```mermaid
flowchart TD
    accTitle: Local template development loop
    accDescr: Edit, render, and inspect the template changes, then choose whether to merge them before iterating.
    edit("Edit the template") --> update("git tpl update: re-render and advance refs/tpl/#60;id#62;")
    update --> diff("git tpl diff: inspect exactly what changed")
    diff --> apply{Take the changes?}
    apply -->|Yes| merge("git tpl merge")
    merge --> edit
    apply -->|No| edit
```

Nothing about this differs from using a published template.
The same code path resolves a local path and a remote URL.

## Uncommitted changes in the template

By default, git-tpl renders the template's **committed** `HEAD`.
A change you have not committed does not appear.

That is the right default because the template revision is recorded in the rendered commit's trailers, and "the
state of a directory at some past moment" is not a revision anyone can resolve later.

While iterating, that is exactly the wrong default, so:

```sh
git tpl update --dirty
```

reads the template's **working tree** instead.
Local templates only — a remote has no working tree to read, and `--dirty` on one is refused up front rather than
failing later with something about a missing directory.
The resulting commit is marked:

```
Template-Ref: <worktree>
Template-Commit: 8b3e7d1cd4a...      ← the HEAD it was based on
Template-Dirty: true
```

`git tpl status` reports it too:

```console
Template:  ../my-template
Ref:       refs/tpl/my-template

Revision:  8b3e7d1 (+ uncommitted changes)
Rendered:  3 renderings
Merged:    yes
Worktree:  clean
```

!!! warning "`--dirty` renderings are not reproducible"

    Nobody else can reproduce a tree rendered from your uncommitted working directory, and neither can you once
    you amend it.
    Use it while iterating; commit the template before an update you intend to keep.

    Because template refs are [append-only](../architecture/git-model.md#append-only), a `--dirty` commit you no
    longer want stays in the ref's history.
    It is harmless — the next clean update supersedes it — but it is there.

## Testing a template in a scratch project

The fastest loop does not involve your real project at all:

```sh
cd "$(mktemp -d)"
git init demo && cd demo
git tpl init ~/src/my-template --defaults
```

`--defaults` takes every default without prompting.
After editing the template, run `git tpl update --dirty --defaults` to try its uncommitted contents,
or commit the changes and run `git tpl update --defaults`.
Use `git tpl init ~/src/my-template --force` to re-answer questions interactively after committing the template.
Delete the directory when done.

To exercise a specific answer combination:

```sh
git tpl init ~/src/my-template \
  --answer project_type=application \
  --answer cli=true \
  --defaults
```

## Checking what a template will ask

```sh
git tpl init ~/src/my-template --dry-run
```

resolves the manifest, builds the dependency graph and reports the questions in the order they would be asked —
without creating anything.
This is the cheapest way to find a cycle or a typo in an expression, since both are caught at graph construction.

## Pointing an existing project at a different template

Use [`git tpl switch`](../commands/switch.md) to change the source while preserving the existing rendered ref and ancestry:

```sh
git tpl switch ../my-template --defaults
git tpl diff
git tpl merge
```

Switch validates recorded answers against the target and reuses compatible ones.
It saves the new attachment configuration unstaged and leaves rendered worktree files untouched until you merge.
This also handles a template moving to a new address without starting over.

Manual source/ID editing is available when you deliberately want a new attachment history.

The rendered ref is keyed by the template id, so pointing at a *renamed* source whose id differs starts a new ref
with no shared history — and because the first merge from it has no common ancestor, everything that differs
between the two renderings conflicts, including files you customised that neither template changed.
If manually repairing an attachment to the same template at a new address, keep the id stable:

```toml
[template]
source = "https://github.com/noirbizarre/rust-library-template"  # moved here
id = "gitlab-com-noirbizarre-rust-library-template"              # derived from the old address
ref = "main"
```

Without the `id` line, the new `source` would derive `github-com-noirbizarre-rust-library-template` and the ref
would start over.

See [Configuration](../reference/configuration.md#template).

## When the template is ready to share

See [Publishing](templates.md#publishing).
