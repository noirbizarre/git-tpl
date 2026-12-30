# `git tpl backport`

Hunk IDs include both complete file contents, so even a distant edit invalidates a previously listed selection.

Changes are routed to the repository and source revision that produced each rendered file.
Inherited sources belong to their ancestor; composed sources belong to the child or its actual ancestor.
Symbolic-link target changes and file/link conversions fail with `tpl::backport::symlink`, including hunk listings.
Change links directly in their owning template.
A leaf override of an inherited source is leaf-owned and can be backported normally.
Initialized [one-shot files](../reference/templates/format.md#files) belong to the project.
Their content changes fail with `tpl::backport::one_shot`, including hunk listings,
because retained output may no longer map to a current template source.
Exclude these paths with `--exclude`, or edit the template directly to change placeholders for new projects.
Executable-mode-only changes are silently ignored, including on inherited or composed files.
Project-only additions are ignored unless selected by a pathspec, including symbolic links.
Selecting an added symbolic link still fails with `tpl::backport::symlink`.

Emit a patch that carries a local fix back to the template it came from.

```sh
git tpl backport [<pathspec>...] [--exclude <glob>]... [-o <file> | --output-dir <dir>]
                 [-p | --list-hunks | --hunk <path>:<id>...] [--trust] [--unsubstitute]
```

You fixed something in a generated project.
The same fix belongs in the template, so the next project gets it and every existing one gets it on the next
[`update`](update.md).
`backport` finds which `.jinja` produced the file you edited, works out the corresponding change to that source,
and gives you a patch.

## The loop

Start with a fix in the project.
Here `ci.yml` is a file the template copies byte-for-byte, and CI should run on pull requests too:

```console
$ sed -i 's/^on: push/on: [push, pull_request]/' ci.yml
$ git commit -qam "fix: run CI on pull requests"
```

Ask for the patch:

```console
$ git tpl backport
backport main (e754104)

  template/ci.yml <- ci.yml

  1 file changed, 1 insertion(+), 1 deletion(-)

apply:       git tpl backport | git -C ../my-template am
```

The summary went to stderr; the patch itself went to stdout.
So the command in that last line is exactly what you run next:

```console
$ git tpl backport | git -C ../my-template am
Applying: tpl: backport from my-service
```

The template now has the fix.
Back in the project, it arrives the ordinary way:

```console
$ git tpl update

Template:  ../my-template
Revision:  main (e754104) → main (937573e)

Updated refs/tpl/my-template

  modified  ci.yml

  Your rendered worktree files were not modified.

$ git tpl merge
Merged refs/tpl/my-template into the current branch
  Merge commit e91261a.
```

Git merges your change with the identical change now coming from upstream, and there is nothing left to send:

```console
$ git tpl backport
Nothing to backport: the project matches the template's rendering.
```

That is the whole feature.

## Applying it

Reversal confirmations use choisir's Yes/No buttons: Y/N answers directly, arrows change the selection,
and Enter accepts it.
The buttons appear below the question and its help; accepted answers use a compact summary without help.
Escape or Ctrl-C declines that proposal cleanly.

### Several owning repositories

A single owner still produces one mailbox on stdout, or in `-o FILE`.
When selected changes span repositories, use a new directory:

```sh
git tpl backport --output-dir ../backport-review
```

The directory contains `0001.patch`, `0002.patch`, and so on, plus `manifest.json`.
The versioned manifest identifies each mailbox's repository, full base commit, source/output mappings and reversals.
Review each mailbox and apply it only in a checkout of its identified owner at the stated base commit.
The printed apply command names that particular mailbox; remote owners require your own clone.
git-tpl never applies it or changes any template checkout.

An existing output directory, including an empty directory or symlink, is refused.
All patches are proved and staged before publication; the manifest is published last as the completion marker.
An ordinary publication failure cleans up the newly reserved directory.
A no-op creates no directory.

Multiple-owner raw stdout and `-o FILE` fail with `tpl::backport::multiple_owners`.
Mailboxes for different owners are never concatenated into a stream that could be piped into one repository.
`--json` instead returns `result: "grouped"` and an `owners` array with a separate mailbox per owner.
Save and review those mailbox strings individually; see the [JSON reference](../reference/json.md#backport).

### Historical and shared sources

Routing uses the rendered ref's historical source commits, including recorded child commits after branches move.
Reproducing identical output is also required, but does not by itself establish historical source ownership.
Missing or inconsistent provenance, moved ancestor pins and multiple base revisions of one repository fail
with `tpl::backport::history`.
Restore the recorded pins or edit the owning source directly.
New renders record complete child ancestry; legacy child ancestry is accepted when every edge uses a full commit SHA.
An unchanged `update` does not create a commit merely to upgrade old provenance.

Several modules may render the same upstream file with different answers.
Identical source edits are emitted once and checked in every consuming module's original rendering environment.
Different proposals for that file fail with `tpl::backport::source_conflict`.
An edit that would alter an unselected module fails with `tpl::backport::shared_source`:
make and select the corresponding change in all affected modules, or edit upstream directly.
The proof covers the captured answers and environments, not every answer a future project might supply.

Explicit project-only additions target the attached leaf, regardless of their output directory.
An addition that would overwrite an existing or inherited source is refused.

### One mailbox

`git am` reads a mailbox on stdin, so the pipe needs nothing from git-tpl:

```sh
git tpl backport | git -C ../my-template am
```

To read the patch before applying it — recommended, since you are about to change something every project
shares — write it out first:

```sh
git tpl backport -o backport.mbox
less backport.mbox
git -C ../my-template am ../my-service/backport.mbox
```

Either way it is `git am` that applies the patch, in your clone, where `git am --abort`, `git am -3` and
`git am --skip` all work as usual.

**git-tpl never applies the patch, and never writes to the template.** There is no `--to` flag and there will not
be one.
Two reasons, both structural:

- A remote template is acquired through the persistent bare [source cache](cache.md).
  That cache is acquisition storage, not an editable upstream checkout where a patch should be reviewed.
- Applying a patch is reconciliation, and git-tpl contributes none of its own — see
  [ADR-002](../architecture/adr/002-no-custom-reconciliation.md). `git am` already does it, better, in the repository where
  you can review the result.

git-tpl does print the exact command it declines to run, built from the source in your
[configuration](../reference/configuration.md).
If the template is a URL rather than a path on this machine, there is no clone to name and the hint says
`<your-template-clone>` instead.

## What it compares

Not the project against the template — one is `.jinja` sources and the other is output, so there is nothing to
compare.
`backport` compares two *rendered* trees:

```
refs/tpl/<id>       the tree the template produces at the recorded revision
        ↓
   your worktree    the same tree, plus whatever you changed
        ↓
   the difference   your local divergence — the thing worth sending upstream
```

The baseline is the revision the project actually rendered, which is why there is no `--ref`.
Diffing against any other revision would fold the template's own movement into the patch, and you would send
upstream a revert of upstream.

For the same reason there is no `--answer`: the rendering exists to reproduce the tree you were given, so it uses
the answers in [`.config/git.tpl.toml`](../reference/configuration.md).
Both flags are refused by the parser rather than accepted and ignored.

Uncommitted work is included.
You have just made the fix, and requiring a commit before you can see the patch would be a step for its own sake.

## Paths in the patch

Patch paths are relative to the **template repository** root, so they carry the render root as a prefix —
`template/ci.yml`, not `ci.yml`:

```diff
diff --git a/template/ci.yml b/template/ci.yml
--- a/template/ci.yml
+++ b/template/ci.yml
```

That is what makes a plain `git am` correct: its default `-p1` strips the `a/`, leaving `template/ci.yml`, which
is where the file lives.
You need `--directory` only if your clone is rooted somewhere below the template repository root, which is
unusual.

The `.jinja` suffix is restored too, so a patch to `README.md` in your project edits `template/README.md.jinja`
in the template.

## Selecting what to send

Positional arguments are Git pathspecs, matched against the paths as you see them in the project:

```sh
git tpl backport ci.yml .github/
```

`--exclude` removes paths, and is repeatable:

```sh
git tpl backport --exclude '*.lock' --exclude 'docs/**'
```

A single `*` does not cross a `/`; `**` does.
A bare name like `--exclude Cargo.lock` matches at any depth.

Three kinds of change are handled specially:

| Change | Default | Why |
|---|---|---|
| You edited a file the template produces | backported | The case the command exists for. |
| You **deleted** a file the template produces | reported, not backported | Removing a file from a template removes it from every project that renders it. Far too blunt to infer from one project's worktree. |
| You **added** a file the template does not produce | ignored, unless you name it | Otherwise every file your project owns would be a candidate. Named explicitly, it becomes a new template file — and *not* a `.jinja`, since nothing was substituted into a file the template has never seen. |

### Choosing hunks

Pathspecs select whole files.
`-p` selects within one:

```console
$ git tpl backport -p

README.md → template/README.md.jinja

  1  @@ -1,4 +1,5 @@
      # acme
     +
     +A generated project.

      Run the tests before pushing.

  2  @@ -8,3 +9,3 @@
      ## Releasing
     -Tag it.
     +Tag it, then push the tag.

Send which hunks of `README.md`?
Space toggles, Enter confirms. Everything is selected to begin with.
> [x] 1  @@ -1,4 +1,5 @@  +2 −0
  [ ] 2  @@ -8,3 +9,3 @@  +1 −1
```

The hunks are your own edits, as [`git add -p`](https://git-scm.com/docs/git-add) shows them — not the template
patch.
Everything starts selected, because `-p` is for taking things out.
Up/Down moves between hunks; PageUp/PageDown jumps through long lists and stops at the first/last hunk.
Paging changes focus only, preserving the checked selections; Space toggles and Enter confirms them.

**The selection happens before the patch is built, not after.** What you keep is assembled into a candidate —
your file, with only those hunks — and *that* is what the template source is patched to produce and then checked
against.
A change that round-tripped as a whole does not necessarily round-trip with half its hunks dropped, so the
[proof](#the-patch-does-not-render-back-to-your-file) is made against the patch you are actually sending.
See [ADR-023](../architecture/adr/023-hunk-selection-precedes-the-proof.md).

That is also why a selection can be refused where the whole change would not have been.
When it is, the refusal names the hunk:

```console
$ git tpl backport -p
tpl::backport::hunk_refused

  x hunk 2 of `README.md` cannot be backported
  help: the hunk at `@@ -8,3 +9,3 @@` is the one that failed. Run
        the backport again without it — leave it out of the `-p` selection,
        or of the `--hunk` list — to send the rest, or edit `README.md.jinja`
        by hand to carry it.
```

Deselecting every hunk of a file simply leaves that file out.
Pressing Escape abandons the command with `tpl::backport::cancelled`, and no patch is emitted — a cancelled
prompt is not read as "send nothing", because it is just as likely to have been "wait, start again".

### Choosing hunks without a terminal

`-p` needs somewhere to show the hunks, so under `--json`, with stderr redirected, or with `tpl.interactive false` it is
**refused** rather than ignored:

```console
$ git tpl --json backport -p
tpl::backport::not_interactive
```

This is the opposite of how `--unsubstitute` behaves, and deliberately so.
Un-substitution is something git-tpl offers; not offering it on a CI runner is a decision it can take for you.
`-p` is something you asked for, and the one answer it cannot mean is "send everything".
To select whole files without a prompt, name pathspecs or use `--exclude`.
To select individual hunks without a prompt, name them in advance.

### Naming hunks in advance

`--list-hunks` prints the same hunks `-p` would offer, each with an id, and produces no patch.
It needs no terminal and works under `--json`:

```console
$ git tpl backport --list-hunks
hunks main (e754104)

  template/README.md.jinja <- README.md
    README.md:3f9a1c0be2d4  @@ -1,4 +1,5 @@  +2 -0
    README.md:a07c55d1e9b3  @@ -8,3 +9,3 @@  +1 -1
```

`--hunk <path>:<id>` then sends exactly the hunks named, and repeats for as many as you like:

```sh
git tpl backport --hunk README.md:a07c55d1e9b3 --json
```

Four rules make this safe to run unattended:

- **A file you did not name sends nothing.**
  `-p` starts from "everything" because a person is there to take things out.
  With nobody to ask, "everything I did not mention" is the reading that ships a change you never saw.
- **An id is derived from the hunk, its path and both complete versions of the file**, not from its position.
  The same worktree gives the same ids on every run, and a file edited since the listing gives different ones.
- **A name that matches nothing is refused**, with `tpl::backport::unknown_hunk`, even when the other names were
  fine.
  List again rather than guessing which hunk was meant.
- **Selection still happens before the patch is built**, exactly as with `-p`.
  A named hunk that cannot be carried is refused as `hunk_refused`, and the listing does not pre-judge it:
  eligible text files from every provable owner are listed before substitution and round-trip proof checks.
  Symlink changes and insufficient historical evidence can still fail before listing.
  Exclude those paths and list again, or edit their owning template directly.

`--hunk` conflicts with `-p` and `--list-hunks`;
`--list-hunks` conflicts with `-o` and `--output-dir`, since it writes no patch.
See [ADR-037](../architecture/adr/037-non-interactive-hunk-selection.md).

## Changing a line that holds a placeholder

Backporting works per *line*, not per file.
A `.jinja` backports fine as long as your change lands on lines it copies verbatim — which most prose and most
configuration is:

```console
$ git tpl backport
backport main (937573e)

  template/README.md.jinja <- README.md

  1 file changed, 1 insertion(+), 1 deletion(-)
```

```diff
--- a/template/README.md.jinja
+++ b/template/README.md.jinja
@@ -2,4 +2,4 @@

 A generated service.

-Run the tests before pushing.
+Run the tests and the linter before pushing.
```

The `{{ project_name }}` heading is untouched and still a placeholder.

Often, though, the fix *is* on a line with a `{{ }}` in it — a heading you want to reword, a flag you want to add
to a command.
`backport` carries those too, keeping the placeholder and sending only the change around it.
Because that is the one thing it does which cannot be proved right for anyone but you, it asks first:

```console
$ git tpl backport

`README.md` line 1 was changed around a value the template substitutes.

  rendered  # acme — a service
  yours     # acme — a web service
  upstream  # {{ project_name }} — a web service

It keeps `{{ project_name }}` and sends the rest of the line to
`README.md.jinja`.

Send this line upstream?
It renders back to your file exactly. Whether it is right for every other project is what only you can say.
```

Yes and No are buttons, and Yes is selected to begin with.
Answer **no** and the file refuses with `substituted_region`, exactly as it would have without the offer.

### Why it asks

Every patch is proved to render back to *your* file (see
[below](#the-patch-does-not-render-back-to-your-file)).
That is not the same as being right for everyone else's answers, and reversing a substitution is the first thing
`backport` does where the two come apart:

```text
source    version = "{{ version }}"      with version = "1.0"
rendered  version = "1.0"
project   version = "1.0.0"
```

The `.0` you added sits right against the value.
Attributing it to the text around the placeholder gives `version = "{{ version }}.0"` — which renders back to
your file perfectly, and appends `.0` to every other project's version.
You meant to change your *answer*.

`backport` refuses that particular one, because the edit could equally have been an edit to the value and there
is nothing in the bytes to choose between them.
But the class as a whole is not decidable, so the last word is yours.

Nothing here searches your file for an answer's value, which is why a value that happens to coincide with
ordinary text is not a problem:

```jinja
Written by {{ author }} in June.
```

With `author = "June"`, editing the month carries cleanly and the placeholder survives; editing the *author* is
refused.
The two "June"s are simply different ranges of the line — one produced by the expression, one copied from the
source.
[ADR-022](../architecture/adr/022-backport-unsubstitutes.md) has the whole argument.

### Without a terminal

With nobody to ask — under `--json`, in a script, on CI, or with `tpl.interactive` set to `false` — no
substitution is reversed and the line refuses as it always did.
Pass `--unsubstitute` to take every reversal without asking:

```sh
git tpl backport --unsubstitute | git -C ../my-template am
```

Under `--json` the payload's `unsubstituted` array names every line that was reversed, so a reviewer can gate on
it.
See [JSON output](../reference/json.md#backport).

## When it refuses

A backport that guesses ships a broken template to every downstream project at once.
That is strictly worse than editing the template by hand, which is what you would have done anyway — so
`backport` refuses rather than guessing, and every refusal names that fallback.

### The change is on a line the template renders

The commonest one, and what you get whenever the reversal above is declined or not available.
Here the heading comes from a question:

```jinja
# {{ project_name }}
```

If you rename the project by editing the rendered `README.md`, there is no change to send: you changed an
*answer*, not the template.
Reversing `acme` back into `{{ project_name }}` would rename the heading for everyone.

```console
$ git tpl backport
tpl::backport::substituted_region

  x `README.md` was changed where the template substitutes a value
  help: line 1 of `README.md` is produced by an expression in
        `README.md.jinja`, not copied from it, so there is no one-to-one
        change to send upstream. Edit `README.md.jinja` by hand, or restrict
        the backport with a pathspec.
```

The same code covers every line whose provenance is not exact enough to reverse:

- a change that replaces the whole value, or any part of it
- a change whose placement is ambiguous, as in the `version` case above
- a line holding a `{% … %}` block tag or a `{# … #}` comment
- a line using whitespace control, `{{- … }}` or `{{ … -}}`
- a line inside a `{% for %}` body, or any line whose expressions do not reassemble into exactly what the
  template produced
- a line where an expression rendered to nothing

### The patch does not render back to your file

Every patch is checked before it is emitted: the patched template source is rendered, and the result must equal
your file exactly.
Because [rendering is deterministic](../architecture/determinism.md), a successful check is a proof rather than a
guess.
`tpl::backport::round_trip` means the check failed — most often because the change landed against a region a
`{% if %}` collapsed — and sending it would change what the template produces for everyone.

### Other refusals

| Code | When |
|---|---|
| `tpl::backport::binary` | A changed file is binary. A text patch cannot carry it; copy it into the template by hand. |
| `tpl::backport::stale_rendering` | `.config/git.tpl.toml` was edited without re-rendering, so `refs/tpl/<id>` is not what the answers produce and every line would be measured against the wrong file. Run [`git tpl update`](update.md) first. |
| `tpl::backport::unknown_path` | A named path is neither produced by the template nor present in the project. |
| `tpl::backport::hunk_refused` | A hunk selected with `-p` cannot be backported. The refusal it wraps keeps its own code; this one names the hunk to leave out. |
| `tpl::backport::not_interactive` | `-p` was asked for where no prompt can run. Use `--list-hunks` and `--hunk`. |
| `tpl::backport::unknown_hunk` | A `--hunk` is malformed, or names a hunk the current change does not have — usually because the file changed since `--list-hunks`. |
| `tpl::backport::cancelled` | The hunk picker was cancelled. Nothing was emitted. |

The full list is in [Diagnostic codes](../reference/diagnostics.md#backport), and the reasoning behind all of it
is [ADR-020](../architecture/adr/020-backport-is-a-patch.md).

## Options

| Option | Meaning |
|---|---|
| `<pathspec>...` | Limit the backport to these paths. A file the template does not produce is only considered when named here. |
| `--exclude <glob>` | Leave these paths out. Repeatable. `*` does not cross a `/`, `**` does. |
| `-o`, `--output <file>` | Write the patch here instead of to stdout. |
| `--output-dir <dir>` | Write one mailbox per owning repository, and a manifest, into a new directory. Conflicts with `-o` and `--list-hunks`. See [Several owning repositories](#several-owning-repositories). |
| `--trust` | Fetch the template's [remote data sources](../reference/data/index.md) without confirming. Per invocation; nothing is recorded. |
| `-p`, `--patch` | Choose which hunks to send, one file at a time. Needs a terminal; refused under `--json` or with `tpl.interactive false`. See [Choosing hunks](#choosing-hunks). |
| `--list-hunks` | List the hunks that could be sent, with ids, and emit no patch. Needs no terminal. See [Naming hunks in advance](#naming-hunks-in-advance). |
| `--hunk <path>:<id>` | Send only this hunk. Repeatable. A file with no `--hunk` sends nothing. Conflicts with `-p` and `--list-hunks`. |
| `--unsubstitute` | Reverse changed template expressions without confirming. Also the only way to reverse one at all with nobody to ask — under `--json`, or on CI. See [Changing a line that holds a placeholder](#changing-a-line-that-holds-a-placeholder). |

There is deliberately no `--ref` and no `--answer`: both would change the baseline the patch is measured against.
See [What it compares](#what-it-compares).

## Machine-readable output

`git tpl --json backport` emits its outcome on stdout as a single JSON object, instead of the human-readable report.
The patch travels *in* the payload as `patch`, rather than beside it — stdout under `--json` is one JSON object,
always.
The payload is described in [JSON output](../reference/json.md#backport).
With `--list-hunks`, `result` is `plan` and the payload gains a `plan` array of files and their hunks.
