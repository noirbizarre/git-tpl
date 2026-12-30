# Determinism

The rendered output becomes a Git commit.
That raises the bar: if rendering the same inputs twice produced different bytes, every `git tpl update` would
create a commit, and every one of those commits would be noise you have to merge.

So the rule is absolute:

!!! info "The determinism guarantee"

    With one version of git-tpl, the same template revision, answers, data and retained one-shot baseline produce a
    byte-identical tree on every platform.
    An upgrade that changes the template engine can change the tree:
    see [ADR-063](adr/063-minijinja-3.md).

For an initial or standalone render, the retained baseline is empty.
History-aware renders explicitly carry initialized [one-shot files](../reference/templates/format.md#files) from the previous
rendered tree and its cumulative capture trailers, never from the project worktree.
That history is an input to rendering, not an ambient runtime value or part of the template context.
See [ADR-053](adr/053-one-shot-rendered-files.md).

## What that requires

Each of these is a way the guarantee could be lost, and how it is prevented:

| Hazard | How it is handled |
|---|---|
| Directory traversal order | The template tree is walked in Git tree order, never filesystem order. `readdir` order varies by filesystem; Git's is sorted and canonical. |
| Line endings | Bytes are never translated. A `\r\n` in the template stays `\r\n` on Linux and on Windows. |
| File kind and permissions | Source Git modes preserve regular files, executable files, and symbolic links. Other regular-file permission bits are not recorded. See the caveat below for a worktree source. |
| Binary files | Detected by a NUL byte in the first 8 KiB and copied verbatim, never rendered. |
| Timestamps | Never injected into rendering. Prompt-only datetime seeds require human confirmation and become recorded answers. |
| Environment variables | Not exposed to templates. At all. |
| Machine-specific values | Not exposed to templates. See below. |
| Imported partials | A `{% import %}` resolves only against the template tree at the pinned revision, never the filesystem. The loadable set is read in Git tree order into a sorted map, so the names — and the diagnostics that list them — do not vary. See [ADR-012](adr/012-template-loader.md). |

## The one exception: a worktree source

The guarantee is stated over a template *revision*, and that is not an accident.

A `--dirty` render, or a `<worktree>` reference, has no committed tree to read modes from, so the executable bit
is read from the filesystem instead.
Windows has no such bit, and git-tpl reports `false` there — which is exactly what Git records for a file created
on Windows, so the two agree.

The consequence is narrow but worth knowing: the same uncommitted template can render executable on Linux and not
on Windows.
Commit the template and pin a revision — which is what `init` and `update` do anyway — and the mode comes from
the blob, identical everywhere.

Making the platforms agree would mean recording a mode Git itself does not, so it is not done.

## No runtime context

git-tpl has no ambient clock, Git identity, or platform values in the render context.
Rendered files and ordinary manifest expressions cannot read them.

The one exception proves the rule rather than weakening it: `default_from` reads its own small
[seed context](adr/018-seed-context.md), which is reachable from nowhere else and only ever pre-fills a
prompt.
Nothing it offers reaches a tree until a human accepts it and it is recorded as an answer.
See [the render context](../reference/templates/context.md#what-is-not-in-it).

This is a deliberate omission, not a gap.
Every one of those makes rendering depend on *when* and *where* it ran, which means two people running
`git tpl update` on the same commit get different trees, and the template ref grows a commit every time anyone
looks at it.

The usual motivations have better answers:

**A copyright year.** Ask for it, or don't render one — `Copyright (c) Acme` is correct in every year.
[`default_from = "{{ now.year }}"`](../reference/templates/questions.md#datetime-seeds) suggests the current UTC year
interactively; once accepted, the recorded year is reused on later updates without reading the clock.

**The author's name and email.** Ask a question, with
[`default_from = "git:user.name"`](../reference/templates/questions.md#machine-seeded-defaults), which offers the value from
your Git configuration as the *prompt default* — you press Enter and move on.
The same field derives a project slug from the remote or the directory name,
`{{ remote.name | default(dir.name) | slugify }}`.
The difference is that the answer is then recorded in `.config/git.tpl.toml`, and the next person to render gets
your project's author rather than their own.
When nobody is asked, the seed is not read at all and the question's own `default` applies, so the rule above is
not weakened: nothing machine-specific ever reaches a tree without a human accepting it first.

That is the general shape of the answer: a value that varies by machine belongs in the answers, where it is
recorded and shared, not in the context, where it is invisible and different every time.

If a compelling case for runtime values appears, it will arrive as an explicit, per-template opt-in that marks the
template non-deterministic and records that fact in the commit trailers.
Not as an ambient global.

## Data outside the template is the remaining hazard

A template that loads data over HTTP is only as reproducible as that URL.
git-tpl records which data sources contributed to a rendering in the commit trailers, so you can always tell what
a tree was built from — and a source may declare a `sha256`, which turns a changed response into an error rather
than a silently different tree.
See [Reproducing a rendering](../usage/reproducibility.md).

Data read from the project has the same problem: it can change independently of the template,
including through uncommitted files.

Data read from the template repository does not.
It is read from the template's Git tree at the resolved revision, so it is pinned by the template revision itself,
exactly like the template files.

## Security

Determinism and safety turn out to be the same constraint viewed from two sides: anything that could make
rendering non-deterministic is also something that could make it dangerous.

Templates are **untrusted input**. Rendering one must be as safe as reading a text file.
So there is no:

- Python execution
- shell execution
- template hooks or post-generation scripts
- subprocess execution of any kind
- arbitrary HTTP from within a template
- environment access
- loading a template from anywhere but the template repository — `{% import %}` and `{% include %}` resolve
  against the pinned tree, and cannot name a path on the machine running the render

Dynamic behaviour is MiniJinja expressions over a controlled context, plus the data-source subsystem, which owns
*all* fetching.
A template declares what data it wants; it cannot reach out and take it.

Remote data is untrusted input too, and is never executable — it is parsed as TOML, JSON or YAML into plain
values, and that is the only thing that ever happens to it.
