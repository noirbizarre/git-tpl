# Daily workflow

Once a project is attached to a template, ordinary Git edits and commits remain your daily work.
Template changes arrive through a separate rendered ref that you review and merge.

## Attach an existing project

From the project's Git checkout:

```sh
git tpl init https://github.com/org/project-template
```

Answer the questions, then resolve any ordinary Git merge conflicts.
`init` records the attachment in `.config/git.tpl.toml` and integrates the initial rendering.
See [`init`](../commands/init.md#an-existing-project) for preconditions and existing-file behavior.

## Review and apply updates

```sh
git tpl status
git tpl update
git tpl log
git tpl diff
git tpl merge
```

`update` advances `refs/tpl/<id>` without changing HEAD, the index, or rendered worktree files.
It can save changed answers or composed-child locks in the project configuration, unstaged.
Review that configuration edit alongside the preview.
`merge` is the separate integration step and honors ordinary Git merge configuration.

For an explicit combined operation, use `git tpl pull` or `git tpl update --merge`.
See [`pull`](../commands/pull.md) for clean-state requirements and merge controls.

## Resolve conflicts

Edit conflicted files, stage the resolutions with `git add`, and finish with `git commit`.
To abandon an in-progress merge, run:

```sh
git tpl merge --abort
```

The completed update remains available on the rendered ref.
See [merge recovery](../commands/merge.md#conflicts).

## Change answers or templates

Edit `[answers]` in `.config/git.tpl.toml`, then repeat update, diff, and merge.
For repeatable automation, supply an [answer file](../reference/answers.md) and `--defaults`.

To switch sources while retaining the merge base:

```sh
git tpl switch https://github.com/org/other-template --defaults
git tpl diff
git tpl merge
```

See [configuration](configuration.md) for personal defaults and project settings,
and [`switch`](../commands/switch.md) for answer compatibility.

## Work with collaborators

Ordinary `git push` and `git pull` do not transfer `refs/tpl/*`.
Publish a reviewed rendering explicitly with `git tpl push`.
Collaborators use `git tpl fetch`, then inspect the fetched rendering before merging.

After cloning a project, [restore its absent local ref](../commands/fetch.md#restoring-an-absent-local-ref)
before updating it; fetching alone does not adopt that ref.
An orphan re-render is not a replacement for the original merge base.

To send a project fix back to its template, use the separate [`backport`](../commands/backport.md) workflow.
To stop future updates, see [detaching](../commands/status.md#detaching).
