# AGENTS.md

Notes for anyone — human or otherwise — changing this repository.

## What this project is

git-tpl renders a template into a Git ref. Updating the template advances that ref. The user merges it with plain
`git merge`.

That sentence is the whole design. Most proposals that feel like improvements are proposals to do something Git
already does, and they should be declined.

Read `docs/architecture/git-model.md` before changing anything structural.

## Non-negotiable invariants

Each of these is enforced by a hook or a test. If you find yourself working around one, you are about to break the
project.

1. **The update operation does not modify `HEAD` or the index, or write rendered output into the worktree.** Not
   "should not" — does not. The renderer writes into a `TreeBuilder`, so there is no code path that opens a
   *rendered* file for writing. The one file `update` does write is `.config/git.tpl.toml` itself — project
   configuration, not render output — and only when resolved answers or composed child locks change semantically.
   That edit is unstaged, the same way a hand edit would be.
   Without a semantic change, its exact bytes, comments and formatting are preserved even when rendering changes.
   `tests/update.rs` fingerprints `HEAD`, the index and the worktree, including expected configuration edits.
   Explicit `update --merge` and `switch --merge` run ordinary merge as a separate command-layer phase (ADR-050).

2. **Rendering is deterministic.** Same git-tpl version, template revision, answers, data and retained one-shot
   baseline → identical tree.
   The baseline is the previous rendered tree and cumulative capture trailers, never the user's worktree (ADR-053).
   This is what makes an unchanged template produce no commit.
   Never introduce a timestamp, an environment read, a hash-map
   iteration over user data, or a filesystem traversal order.

3. **Template refs are append-only.** The parent is the previous tip, always. Never amend, never force. Rewriting
   destroys the merge base a user's branch depends on.

4. **`git2` appears only in `src/git/libgit2.rs`.** The `git-backend-isolation` prek hook fails the commit otherwise.
   If you need a Git capability, add it to the `GitBackend` trait — do not import `git2` "just this once".

5. **Templates cannot execute code.** No subprocess, no shell, no eval, no hooks — true without qualification of
   rendering and `init`. Explicit integration is a separate phase, including after `update --merge`.
   HTTP data-source access exists only in `src/data/` — the `http-isolation` prek
   hook fails the commit otherwise; git-backed network access (cloning or fetching a template) is confined to
   `src/git/libgit2.rs` by invariant 4. Template repositories and remote data are untrusted input. The one narrow,
   deliberate exception is `git tpl test`'s `[commands]` (ADR-027): the test *harness* — never a render — may spawn
   a process, because running `test` at all is the same consent as cloning a repository and running its own test
   suite. `src/ops/testing.rs` owns that execution.
   The other narrow exception is diff presentation (ADR-039): `src/commands/diff.rs` may run native `git diff`
   over the completed preview's two trees, inheriting the user's pager, diff drivers and textconv configuration.
   This is display after rendering, never a template hook or a capability available to a render.
   Explicit merge abort also delegates to native Git in the backend (ADR-040), solely for safe recovery.
   Explicit integration (`merge`, `pull`, `update --merge`, `switch --merge`) delegates to native Git
   in the backend (ADR-052), honoring repository-configured drivers, hooks and signing.
   These integration and recovery capabilities are unavailable to rendering and init.

## Layout

```
src/
├── lib.rs           the library surface
├── main.rs          the git-tpl binary
├── exit.rs          exit codes, defined once
├── config.rs        .config/git.tpl.toml
├── gitconfig.rs     tpl.* preferences and their precedence
├── refs.rs          template id → refs/tpl/<id>
├── provenance.rs    commit trailers
├── revision.rs      shared revision description formatting
├── template/        manifest, questions, the Value type
├── context.rs       the shared evaluation context
├── graph.rs         the dependency DAG
├── eval.rs          expression evaluation and prompting
├── eval/demand.rs   loading data only when an expression uses it (ADR-047)
├── render.rs        the tree walk
├── answers.rs       --answers-from files
├── userconfig.rs    ~/.config/git-tpl/config.toml
├── seed.rs          the machine-seeded prompt defaults (ADR-018)
├── remote.rs        remote URL parts, for seeding
├── lint.rs          static template analysis
├── note.rs          terminal-safe rendering of a template's note (ADR-019)
├── migration.rs     discovering and applying template migrations (ADR-024)
├── suggest.rs       "did you mean?"
├── schema.rs        test-only checks for the published schemas
├── data/            data sources
├── git/             the Git abstraction
│   ├── mod.rs       GitBackend — our types, never git2's
│   ├── cache.rs     reusable source objects and network policy (ADR-045)
│   ├── ignore.rs    .gitignore evaluation, ours not libgit2's (ADR-017)
│   └── libgit2.rs   the only implementation
├── ops/             orchestration, one function per command
│   ├── mod.rs       init, update, status, diff, merge, fetch, push, and the rest
│   ├── resolve.rs   fetching a template to a revision, and its `[extends]` chain (ADR-034)
│   ├── extends.rs   merging an `[extends]` chain's manifests into one (ADR-034)
│   ├── compose.rs   rendering pinned sibling module templates without sharing their answer namespace (ADR-038)
│   ├── once.rs      one-shot files, retained from rendered history (ADR-053)
│   ├── switch.rs    replacing the attached template, keeping its history (ADR-050)
│   ├── log.rs       template commits since the applied rendering
│   ├── backport.rs  the patch that carries a fix upstream (ADR-020)
│   ├── backport_trace.rs  source snapshots a backport is proved against (ADR-054)
│   ├── hunks.rs     hunk selection, by prompt or by name (ADR-023, ADR-037)
│   ├── unsubstitute.rs  reversing a substitution in a change (ADR-022)
│   └── testing.rs   running a template's own tests (ADR-016)
├── cli.rs           argument types only
├── report.rs        the --json envelope, success and failure
├── theme.rs         formatting helpers that return String
├── prompt.rs        choisir terminal prompts
└── commands/        one module per subcommand
```

Dependencies point inward. Nothing below `ops` knows a command exists; nothing in `template/` or `render.rs` knows
about the CLI.

## When you touch...

**`src/template/` or `src/config.rs`** — the on-disk format is a contract. A breaking change needs a `!` on the
commit and an ADR.

**`src/render.rs`** — re-read invariant 2. Anything that could vary between two runs is a bug, not a feature.

**`src/git/mod.rs`** — adding to the trait is right; adding a `git2` type to a signature is not.

**`src/ops/`** — this is where the commands' semantics live: `mod.rs` for the commands that need one function, a
file of its own for the ones that do not — `backport`, `log`, `switch`, `testing`, `resolve`, `extends`.
Not every file of its own is a command, though: `hunks` and `unsubstitute` are mechanisms `backport` uses internally,
never invoked as an operation in their own right,
so they carry no `Error` enum or `tpl::<name>::*` diagnostics catalogue entry of their
own — their failures are `backport`'s failures. `extends` is the same shape as `resolve` in this respect, not the
same shape as `hunks`: it has its own `ExtendsError` and its own `tpl::extends::*` codes, because a chain fails in
ways specific to it. A change to a command-shaped file almost certainly needs a documentation change in
`docs/commands/`; a change to a supporting mechanism does not, unless it changes what `backport` itself does.

**`skills/git-tpl/SKILL.md`** — a second, independent description of the CLI surface, written for an agent
working in *another* project. Nothing notices when it drifts except a human reading a diff, so treat any change to
`src/cli.rs`, `src/report.rs`, a diagnostic code, or an `src/ops/` command the skill names in its "Commands used
above" table as also needing this file updated, in the same PR — the same discipline `docs/commands/` already gets.

**Anything user-visible** — update the corresponding page under `docs/`. In the same PR. A feature is not finished
when it works; it is finished when someone else can find out that it works.

## Style

**Every non-obvious line carries a comment saying why.** Not what — the code says what. Ideally naming the failure
it prevents:

```rust
// Rejected rather than resolved. A template repository is untrusted input,
// and `..` here is a request to write outside the tree.
```

A comment that restates the code is worse than none. A comment recording the bug that motivated the line saves the
next person an afternoon.

**One name per concept.** Two concepts here are easy to conflate, so they have fixed names:

| Name | Type | Meaning |
|---|---|---|
| `reference` | `String` | the name asked for — a branch, tag, SHA, or `<worktree>` |
| `revision` | `Oid` | the commit it resolved to |

`revision` never names a `String`. A field holding the printable form of the pair is `*_description`, and is
produced by `ops::describe_revision` — never by a `format!` at the call site, or the two ends of a `A → B` line come
to disagree. The config key and CLI flag stay `ref`, because that is what a user writes. The `--json` `revision`
field (`src/report.rs::revision`) is the object `{reference, commit, dirty}`, not a bare `String` — the same rule,
applied to a Rust field, would forbid the string form this object replaces.
The exception is an `[extends]` entry of `context` and `status`, whose `revision` is a full commit ID: an ancestor is
recorded without the name asked for. Changing it would break callers.

**Errors are typed and actionable.** `thiserror` and `miette`'s `Diagnostic` for the library, `miette-console` to render
at the binary edge.
A diagnostic must carry the two things the user does not already know: what specifically failed, and what to do.
Compare:

```
  x could not load template data source `things`          ← useless
    help: source: data/absent.toml                        ← useful
          reason: no such file in the template repository at revision ffa9b4a
```

Diagnostic codes are `tpl::<area>::<kind>`, where `<area>` is the declaring module's own name and a `mod.rs` takes
its directory's. So `src/ops/mod.rs` is `tpl::ops`, `src/ops/resolve.rs` is `tpl::resolve`, and
`src/template/value.rs` is `tpl::value` — the parent never appears. A code is a public identifier users grep for,
so renaming one is a breaking change.

**Test names are sentences.** `an_unchanged_template_produces_no_commit`, not `test_update_2`. The name should say
what would be broken if it failed.

**Integration tests use real Git.** No mocks, ever. The premise of the project is that Git's behaviour is the
behaviour; a test against a stub would test the stub. `tests/common/mod.rs` builds real repositories in temporary
directories.

**Documentation wraps on meaning, not on a column.** Break a line after a sentence, before a coordinating
conjunction joining two independent clauses, or before the colon that introduces a list — never by filling to a
fixed width. The one hard limit is 120 characters: past that, break at the nearest earlier clause boundary, not
mid-word. `docs/` and this file both follow it; rumdl (`mise run lint:md`, and the `rumdl-check` prek hook)
enforces the 120-character ceiling, not the "semantic" half — that's a review concern.

## Driving git-tpl without a person

Every command takes `--json` and runtime diagnostics after successful argument parsing carry a stable `error.code`.
`docs/reference/diagnostics.md` is the catalogue.
Argument-parser failures have no JSON envelope or code; see `docs/reference/json.md`.
Branch on the code, never on the message; messages are expected to improve and are pinned nowhere.

Almost every command also emits a success payload. `show`, `completion` and `man` do not: their stdout is already
the payload — a file's bytes, a shell script, troff — and wrapping it would leave nothing able to read, source or
render it.

The loop for working on a template, none of which needs a repository:

```sh
git tpl --json questions ./tpl        # the answer schema, in resolution order
git tpl --json lint ./tpl --dirty     # what a render would not tell you
git tpl render ./tpl --dirty -o /tmp/out --answers-from answers.toml --defaults
git tpl --json context ./tpl --eval '{{ some | filter }}'
```

Then check the *output* with the tools that understand it — `cargo build`, `actionlint`, whatever the template
emits. `render`, `init` and `update` execute no commands over their output; that is invariant 5, not an omission.
The explicit `git tpl test` harness can run a case's `[commands]`, as described in invariant 5's exception.

## Commits

Conventional Commits, enforced by Commitizen with Emotional on `commit-msg`.
The type becomes a changelog heading, so choose it as if someone will read it in release notes — because they will.

## Before you push

```sh
mise run ci
```

Formatting, Clippy, spelling, workflow and documentation linting, every commit hook, tests and the documentation build.
CI also runs what needs another environment:
the other platforms, the minimum supported Rust version, the release builds and the release contract.

## Maintaining this project's template

This repository is attached to [rust.tpl](https://github.com/noirbizarre/rust.tpl), tracking `main`.
Use `mise run tpl:update`, `mise run tpl:diff`, then an ordinary `git tpl merge` to apply an update.
The tasks recover a missing local template ref from merged render history; fresh clones need full history.
`mise run tpl:check` updates that ref before checking drift and can record changed answers and child locks in project config.
Preserve the project's library name `tpl`, release inputs and archive layouts, runtime man/completion generation,
both AUR packages, and the invariants above when reconciling template changes.
See [contributing](CONTRIBUTING.md) for tooling and cache details.

## Things that will be declined

With reasons, in `CONTRIBUTING.md`. Briefly: custom merge logic, a second template engine, code
execution from templates, runtime values in the render context, implicit/default ref pushing or fetching,
Copier compatibility.
Explicit `tpl.autoPush` or `update --push` consent is supported; fetching remains explicit.

If you think one of these is wrong, the way to change it is an ADR that supersedes the existing one — not a PR that
quietly works around it.
