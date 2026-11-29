# The Git model

Everything git-tpl does rests on one idea: **the rendered state of a template is a Git ref.**

## The shape of it

```mermaid
flowchart TD
    accTitle: From template repository to working branch
    repository("Template Git repository") -->|Fetch / resolve| template("Template tree")
    template -->|MiniJinja + resolved context| rendered("Rendered template tree")
    rendered --> ref("refs/tpl/#60;template-id#62;")
    ref -->|Normal Git merge| branch("Your working branch")
```

Your branch and the template ref are two lines of history that periodically meet:

```mermaid
---
config:
    theme: base
    # Zensical overrides classless text; inherit Mermaid's per-branch label colors instead.
    themeCSS: ".branchLabel text { fill: inherit !important; }"
---
gitGraph
    accTitle: Project and rendered-template histories
    accDescr: Independent roots A and G0 meet at B; later, rendered state G2 is merged into main at M.
    %% Create both lanes before any commit so G0 has no parent.
    branch "refs/tpl/foo"
    checkout main
    commit id: "A"
    checkout "refs/tpl/foo"
    commit id: "G0"
    checkout main
    merge "refs/tpl/foo" id: "B"
    commit id: "C"
    checkout "refs/tpl/foo"
    commit id: "G1"
    checkout main
    commit id: "D"
    checkout "refs/tpl/foo"
    commit id: "G2"
    checkout main
    merge "refs/tpl/foo" id: "M"
```

`G0`, `G1`, `G2` are successive rendered states of the template.
`M` is a `git merge` you ran.
There is nothing else — no sidecar state, no `.rej` files, no lockfile describing what was applied.

## Why the ref, and not the worktree

Because a merge needs a merge base.

If a tool writes rendered files straight into your worktree, it has no record of what the *previous* rendering
looked like, so it cannot tell your edits apart from the template's.
Every tool in this space then invents machinery to compensate: stored diffs, patch replay, three-way reconstruction
from a cached copy of the old output.

The ref *is* that record, kept in the only place that already understands history.
When `G1` and `D` both changed `Cargo.toml`, `git merge` finds `G0` — the state both descend from — and does
exactly what it does for two humans editing the same file.

## The ref is a normal ref

`refs/tpl/<id>` is not special. Every Git command works on it:

```sh
git show refs/tpl/github-com-noirbizarre-rust-library-template
git log --oneline refs/tpl/github-com-noirbizarre-rust-library-template
git diff HEAD refs/tpl/github-com-noirbizarre-rust-library-template
git merge refs/tpl/github-com-noirbizarre-rust-library-template
```

git-tpl's own `merge` command is a convenience over the last one, and `diff` over the merge preview described in
[`git tpl diff`](../commands/diff.md).
You are never locked into them.

[`git tpl pull`](../commands/pull.md) explicitly combines update and merge in one invocation.
Its update phase preserves the same rendering invariants; its merge phase integrates the rendered history.
`update --merge` and [`switch --merge`](../commands/switch.md) likewise opt into a separate integration phase.
Without `--merge`, switching changes the attached source while leaving rendered worktree files untouched.
It retains the same ref ID and appends the new source's rendering to the previous tip,
so Git retains the old rendering as the merge base even across unrelated template sources.

It lives under `refs/tpl/` rather than `refs/heads/` on purpose: it is not a branch you check out, it should not
appear in `git branch`, and it should not be pushed by a bare `git push`.

## Jujutsu

"Every Git command works on it" is a claim [Jujutsu](https://jj-vcs.dev) (`jj`) tests directly, because a
**colocated** `jj git init` workspace (the default since jj 0.44) is a real `.git` directory with jj layered on
top.

Colocated works: git-tpl writes `refs/tpl/<id>` and asks for a `git merge`, both of which are exactly what they are
in any other Git repository, and jj re-imports the result on its own.

**Non-colocated** (`jj git init --no-colocate`) does not: there is no `.git` anywhere to discover, only a bare
backing store nested inside `.jj/`. git-tpl reports this specifically —
[`tpl::git::jj_not_colocated`](../reference/diagnostics.md#git) — rather than the generic "not a repository", and
points at `jj git init --colocate` as the fix.

A colocated workspace has sharp edges worth knowing, because they belong to jj's model, not git-tpl's:

1. `refs/tpl/<id>` is invisible to `jj log` and to any revset until it is merged into a ref jj imports
   (`refs/heads`, `refs/tags`, `refs/remotes`). There is no `jj`-native way to inspect it beforehand — use
   `git show`/`git log` on the ref directly, as above.
2. **Data-losing:** jj does not understand `MERGE_HEAD`. Running `jj commit` or `jj squash` while a merge is in
   progress silently drops the second parent — the merge base the *next* `git tpl update` depends on. Finish a
   merge with `git commit`, never with a jj command, until it is done.
3. jj snapshots conflict markers as an ordinary file modification, not a jj conflict, so `jj resolve` does not
   apply to them. Resolve with `git mergetool` or by hand, exactly as [`git tpl merge`](../commands/merge.md#conflicts)
   already describes for plain Git.
4. `git tpl init`'s attachment commit is written through the Git index (`.config/git.tpl.toml`). jj ignores the
   index but imports the resulting `HEAD` regardless, so it works — it just shows up unusually in `jj op log`.
5. git-tpl reads identity from Git configuration (`user.name`/`user.email`), not `jj config`. A jj-only user with
   neither set in Git config gets `tpl::git::no_identity`.

## Append-only

`git tpl update` always creates a *new* commit whose parent is the current tip of `refs/tpl/<id>`.
It never amends, never rebases, never force-updates.

This holds even when the reason for re-rendering is that you changed an answer rather than that the template
moved.
The template ref is history, and history that gets rewritten cannot be merged from twice.

The practical consequence: once you have merged `G1`, merging `G2` is cheap and conflict-free for everything you
did not touch, because `G1` is a genuine common ancestor.
Rewriting `G1` would destroy that.

If the rendered tree is byte-identical to the current tip, `update` normally makes no commit at all and says so.
A newly crossed migration still needs a commit to advance its provenance, and a changed
[composed child revision](../reference/templates/composition.md) can require a provenance-only commit so its pinned commit
is recorded even when its rendered output is unchanged.
Committing an exact previously dirty snapshot also requires a provenance-only commit to record its clean boundary.
Capturing a newly declared [one-shot path](../reference/templates/format.md#files) also records its policy with identical bytes.

Occasionally `update` adds two commits rather than one: a template [migration](../reference/migrations.md) that
moves a file gets a content-identical rename commit first,
so that a later ordinary merge reliably sees a rename rather than an unrelated delete and add.
The ordinary rendered commit follows as its child.
Both are ordinary commits on the same append-only history; see [ADR-024](adr/024-template-migrations.md).

## What `init` does to your history

`git tpl init` creates `G0` as an **orphan** commit — no parent, because the template has no history in your
project before this moment — and then **merges it into your current branch**, allowing unrelated histories.
With `init --force` on an existing template ref, the new rendering instead has that ref's tip as its parent;
reattaching must not destroy the merge base established by the first attachment.

```mermaid
---
config:
    theme: base
    # Zensical overrides classless text; inherit Mermaid's per-branch label colors instead.
    themeCSS: ".branchLabel text { fill: inherit !important; }"
---
gitGraph
    accTitle: Initial attachment merges unrelated histories
    accDescr: Merge M has two parents, the existing project commit A and the orphan rendered commit G0.
    %% Create both lanes before any commit so G0 has no parent.
    branch "refs/tpl/foo"
    checkout main
    commit id: "A"
    checkout "refs/tpl/foo"
    commit id: "G0"
    checkout main
    merge "refs/tpl/foo" id: "M"
```

That merge is the load-bearing step.
Without it, `G0` is not an ancestor of `main`, so the *first* `git tpl update` would have no merge base — and
without one, Git cannot tell your edits from the template's.
Every file that differs would conflict, including files you customised that the template never changed.
Which is exactly the failure mode this whole design exists to avoid.

`M` also carries `.config/git.tpl.toml`, the record of which template you attached and what you answered.
So an `init` is one commit on your branch, and `git show HEAD` shows the whole of it.
In an empty repository there is no `M` — the merge fast-forwards and `G0` *becomes* the branch — so the
configuration gets a small commit of its own; it cannot go into `G0`, which is the ref tip and must stay
byte-identical to the rendering.
See [ADR-021](adr/021-attachment-in-the-merge-commit.md).

If you would rather merge the output yourself, `git tpl init --no-merge` creates the rendered ref
and commits the attachment configuration on your current branch, advancing `HEAD`.
It skips only the rendered-output merge.

This is also how a project that already has files joins a template.
There is no second command for it: the same merge runs, and Git reconciles the two sides by content rather than by
ancestry.
A file identical to the rendered one merges silently, a file you have edited conflicts only on the lines that
differ, and a file the template adds is staged for you.
See [an existing project](../commands/init.md#an-existing-project).

## What is in the commit

The tree is exactly the rendered output.
For initialized one-shot paths, that includes their original bytes and modes carried forward from the previous rendering.
Nothing else — no manifest, no lockfile, no `.git-tpl/` directory.
A `git tpl diff` shows real file differences and nothing you would have to learn to ignore.

Provenance lives in the commit message, as trailers:

```
tpl: render rust-library at v1.4.0

Template-Source: https://github.com/noirbizarre/rust-library-template
Template-Ref: v1.4.0
Template-Commit: 4f2c1a9e6b3d8f05a1c7e2b94d6f8a03c5e17b29
Answers-Digest: sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08
Data-Source: licenses = template:data/licenses.toml@4f2c1a9
Template-Extends: https://github.com/org/base-template@a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2
Template-Once: "assets/logo.svg"
Tpl-Version: X.Y.Z
```

The subject names the template's manifest `name` and the reference asked for.
`Answers-Digest` hashes sorted answer keys and canonical values with fixed-width, little-endian length framing.
Identical answers produce the same digest on 32-bit and 64-bit systems;
the encoding preserves digests written by earlier 64-bit builds.
`Data-Source` appears once per data source the rendering actually used — see
[Data sources](../reference/data/index.md#provenance).
`Template-Extends` appears once per ancestor, nearest parent first, only for a template with an
[`[extends]`](../reference/templates/format.md#extends) chain — see [ADR-034](adr/034-template-inheritance.md).
New ancestor trailers use full commit IDs; older abbreviated IDs remain readable.
`Template-Compose` records each child declaration's source, requested ref and full child commit as JSON.
New records also carry `ancestryVersion: 1` and `extends`, an ordered array of ancestor `source`/`commit` objects.
An empty array proves no child ancestry; an absent or null array is legacy evidence of unknown ancestry.
Backport validates these historical identities independently of rendered-tree equality
before routing patches to their owners ([ADR-054](adr/054-owner-routed-backports.md)).

`Template-Compose-Data` records actually loaded child data separately, as JSON with `from`, `module`, `name`
and `location` fields, so identical source names in different modules remain distinct.
Older commits may lack this evidence; adding it alone does not require a new rendered commit.

`Template-Once` is repeated for each initialized output path as a JSON string, in sorted order.
The cumulative set survives declaration removal; see [ADR-053](adr/053-one-shot-rendered-files.md).

`git tpl status` reads provenance back. So can you:

```sh
git show --no-patch refs/tpl/github-com-noirbizarre-rust-library-template
```

## Sharing, or not

Rendered refs are not pushed by default.
`tpl.autoPush` or `git tpl update --push` explicitly opts into pushing after updates;
fetching remains explicit. Both modes are first-class:

**Local-only.** The ref exists in your clone. Nobody else needs it. Nothing to configure — this is the default.

**Shared.** `git tpl push` publishes the attached project's `refs/tpl/<id>` to the remote;
collaborators run `git tpl fetch` to retrieve remote template refs.
Useful when several people run updates, or when CI does.

`git push` and `git pull` never touch `refs/tpl/*`, in either mode.
A contributor who clones the project and never runs git-tpl is unaffected by its existence.
