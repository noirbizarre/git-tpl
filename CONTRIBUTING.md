# Contributing to git-tpl

## Setup

The toolchain is managed by [mise](https://mise.jdx.dev/); every tool is pinned
to an exact build in `mise.lock`, so a local run and a CI run use the same
versions. Zensical, which builds the documentation, is pinned in `mise.toml`.

Install Rust through rustup, then clone the repository and install the managed tools:

```bash
git clone https://github.com/noirbizarre/git-tpl
cd git-tpl
mise install          # the tools and Git hooks
```

Mise's postinstall hook installs both `pre-commit` and `commit-msg` hooks.
Prek installs Commitizen and its Emotional plugin in an isolated Python environment
for commit-message validation.

Windows CI places build outputs and temporary files on a ReFS Dev Drive.
It uses a drive letter so temporary render roots have no directory-mount reparse-point ancestors.
The shared setup action exports `TMP`, `TEMP` and `TMPDIR` for all subsequent
steps and child processes, with temporary storage outside the cached target directory.

### Mr Boxington build caching

[Mr Boxington](https://mr-boxington.jdx.dev/setup) is enabled through mise's
native Rust option (requires mise 2026.9.2+). Rustup provides the stable channel
declared in `rust-toolchain.toml`; keep that channel and the mise Rust version
in sync when changing a pin, preserving existing components and other options.
Explicit `RUSTUP_TOOLCHAIN` selections win. In GitHub Actions, the runtime
preserves the rustup default selected by `dtolnay/rust-toolchain`, including
MSRV jobs. Mise still ensures its stable install and declared components exist;
the install request stays stable so locked installs remain valid.

```bash
mise exec -- cargo build --locked
mise exec -- cargo nextest run
mise exec -- mbx doctor
```

**Mise tasks have mbx built in:** `mise build`, `mise test`, and their explicit
forms `mise run build` and `mise run test` already route Cargo through mbx; no
extra `mbx` prefix is needed. Plain terminal `cargo` requires effective
mise activation or shims; a direct rustup Cargo proxy bypasses it. Coding agents
should use `mise exec` rather than assume the terminal's PATH. Native integration
does not require `mbx setup` or configure rust-analyzer. Doctor can warn about a
missing standalone shim even when wrapping works; verify real build summaries.
If personal environment paths shadow the wrapper in task shells, enable
`[settings] activate_aggressive = true` in ignored `mise.local.toml` or use the
explicit `mise exec -- cargo ...` route.

An existing compiler wrapper makes mbx delegate rather than cache. Inspect
Cargo configuration and `RUSTC_WRAPPER` before changing one; an authorized
project-only `[build] rustc-wrapper = ""` override can clear an inherited wrapper.
Environment-selected wrappers still take precedence and prevent mbx caching.

CI uses `jdx/mr-boxington-action` instead of sccache and rust-cache. Its default
GitHub `target` payload includes Cargo outputs and registry/git downloads, so
an additional rust-cache action is unnecessary. Successful main pushes populate
the cache; all pull requests only restore to avoid expensive archive creation
and PR-scoped entries competing for the cache budget. PR-only cross-build jobs
can restore compatible baselines but do not populate caches of their own.
Native builds also use compiler caching.
Publication jobs use `backend: local` without shared compiler-output restores
or saves. No separate remote cache service or local-to-CI connection is configured.

Local compiler actions, eligible links, build scripts and C/C++ compilations
are cached by default. Compilation scheduling, in-flight deduplication and
learned private incremental reuse are also enabled. For concurrent agents or
test suites, optionally add `[scheduler] tests = true` in workspace `.mbx.toml`;
it schedules tests, not their outcomes. Review nextest timeouts if tests queue.

Intel Macs use plain Cargo because MBX does not ship an Intel macOS executable.
The Intel CI/release legs retain that fallback and their native runner.

This feature disables automatic collection and managed target placement through
`MBX_GC_AUTO=0` and `MBX_TARGET_VIEWS=0`, preserving existing outputs and caches.

To demonstrate reuse, run equivalent builds in two fresh temporary target
directories using `--target-dir` and `MBX_SUMMARY=full`. Require positive mbx hits
on the second build; Cargo freshness is not a hit. Diagnose with
`mise exec -- mbx explain --last` and remove only your temporary targets.

To undo, remove or disable `mr_boxington` first and run `mise reshim`, then remove
the mbx tool/lock entry and introduced environment settings. Restore rustup-only
ownership by removing the added mise Rust entry, preserving unrelated pins and
options. Remove any wrapper/scheduler and local activation overrides you added;
keep the shared cache. Set the template answer `mbx = false` and review the
rendered update to restore the original CI cache actions too.

Dev and test profiles use `debug = "line-tables-only"` to retain line-number
backtraces with smaller outputs and less linker IO. Full debugger variable
information requires rebuilding with `CARGO_PROFILE_DEV_DEBUG=2` and/or
`CARGO_PROFILE_TEST_DEBUG=2`. Changing profiles causes a one-time rebuild;
old artifacts do not shrink in place.

Check/Clippy produces metadata, whereas nextest needs linked test executables.
Some compilation between them is expected. Features, compiler versions, coverage
instrumentation and release profiles also change build inputs. Keep these stable
within an edit loop and select Cargo packages/targets for focused checks; a
nextest runtime filter alone does not necessarily reduce compiled targets.

Clippy runs through `mise run lint` and in CI rather than in the commit hooks.
Run `mise run ci` before pushing, as required by
[AGENTS.md](https://github.com/noirbizarre/git-tpl/blob/main/AGENTS.md).

## Tasks

Commit `Cargo.lock`: local build, test, coverage and lint tasks use `--locked`,
as does CI, to enforce the committed dependency versions without updating them.
If the lockfile is missing in a fresh project, run `cargo generate-lockfile`
before running these commands.

Dependency updates are explicit: run `cargo update` (or `cargo update -p <package>`
for a targeted update), review the `Cargo.lock` diff, run the relevant checks and
commit the updated lockfile. After intentionally changing dependencies in
`Cargo.toml`, update the lockfile explicitly before running locked tasks.

`mise build` uses source/output freshness checks to avoid starting Cargo when
nothing changed. Cargo handles incremental compilation whenever the task runs, with mbx caching.
The default tracks `src/`, `build.rs`, the manifests, toolchain and Cargo config,
and checks the debug binary and library outputs.
Extend `tasks.build.sources` for external path dependencies or build assets.
Adjust its outputs for custom target directories or compilation targets.
After changing environment-only inputs such as `RUSTFLAGS` or `RUSTUP_TOOLCHAIN`,
use `mise run --force build`. Use `mise exec -- cargo build --locked` directly for one-off
profile/target options.

| Command | What it does |
|---|---|
| `mise default` | Format, lint, build and test |
| `mise build` | Build the project |
| `mise cli` | Run `git-tpl` from source (passes flags through) |
| `mise test` | Run the tests (accepts nextest selectors) |
| `mise test:doc` | Run the documentation tests |
| `mise cover` | Run the tests with coverage |
| `mise format` | Format |
| `mise format:check` | Check formatting without rewriting |
| `mise lint` | Clippy, warnings denied |
| `mise lint:actions` | actionlint over the workflows |
| `mise lint:md` | Check all project Markdown except the generated root CHANGELOG.md |
| `mise spell` | typos |
| `mise snapshots` | Review pending insta snapshots |
| `mise check` | Everything that does not modify the working tree |
| `mise ci` | `check` plus the documentation build |
| `mise docs` | Serve the documentation locally |
| `mise docs:build` | Build the documentation |
| `mise changelog` | Preview the changelog for unreleased commits |
| `mise release` | Show the version the next release would take |
| `mise ship:validate` | Check the release setup with the `gh ship` extension |
| `mise tpl:update` | Bring the rendered template ref up to date |
| `mise tpl:diff` | Show what merging the template would change |
| `mise tpl:merge` | Merge the updated rendered template |
| `mise tpl:check` | Update the rendered ref, then fail if its merge would change files |

`mise <task>` is a shorthand for `mise run <task>`, but a builtin subcommand of
the same name wins it silently — which is why the format task is `format` and
not `fmt` (`mise fmt` formats `mise.toml`), and why running the binary is
`mise cli` and not `mise run` (`mise run` runs a task). Prefer the explicit
`mise run <task>` in scripts: mise can claim a new name in any release.
Existing `mise run fmt`, `mise run fmt:check` and `mise run tpl` invocations remain supported as aliases.

## Before you push

```sh
mise run ci
```

This runs formatting, Clippy, spelling, workflow and Markdown linting, every commit hook, tests and the
documentation build.
Use targeted checks while developing, and report any checks that could not run.
The [architecture documentation](https://noirbizarre.github.io/git-tpl/architecture/implementation/)
explains the implementation boundaries and enforced invariants.

## Commits

[Conventional Commits](https://www.conventionalcommits.org/), enforced by
Commitizen with [Emotional](https://github.com/noirbizarre/emotional) on `commit-msg`.
The hook checks Emotional's Conventional Commit grammar; subject case and length
remain authoring conventions. The type selects the changelog section, and a `!`
or a `BREAKING CHANGE:` footer drives the version bump — so the message is part
of the release, not paperwork around it.

The pre-commit hooks format and check project Markdown with rumdl and validate
EditorConfig settings. The generated root `CHANGELOG.md` is excluded because
git-cliff owns it. Run `mise lint:md` for a non-rewriting Markdown check.
Rumdl owns Markdown list indentation and the 120-column prose limit, with tables
and code blocks exempt from line wrapping.
Markdown and Rust keep their EditorConfig editor defaults but are excluded from the generic EditorConfig hook;
rumdl and `cargo fmt` own their syntax-aware formatting checks, including prose and embedded strings.
Other file types are checked by the EditorConfig hook.

The official typos hook checks source files on `pre-commit`. Commit-message
spelling checks are temporarily disabled pending
[the upstream commit/rebase fix](https://github.com/crate-ci/typos/pull/1605).
Commitizen still validates commit messages on `commit-msg`.

## Testing and style

Integration tests build real Git repositories in temporary directories, never mock Git.
Configure a Git identity before running them.
Test names are sentences describing the behavior that would break.
Use `mise run snapshots` to review changed insta snapshots;
changes to documented transcripts and JSON envelopes need corresponding documentation edits.

Every non-obvious line should explain why it exists, preferably naming the failure it prevents.
User-visible changes need documentation in the same PR, and bug fixes need a regression test.
Changes to fundamental semantics need an architecture decision record.
See the [ADR index](https://noirbizarre.github.io/git-tpl/architecture/adr/).

### Prompt checks

Prompt interactions use stderr so stdout remains suitable for machine consumers.
git-tpl owns input validation because the prompt library's grapheme and pattern semantics differ from the template contract.
After prompt changes, run the Unix PTY checks:

```sh
mise exec -- cargo test --test prompts --test primitive_prompt --test choice_bounds
```

Windows presentation also needs an interactive terminal check.

### Maintaining published schemas

The template, project, and user schemas live at `docs/template.schema.json`, `docs/project.schema.json`,
and `docs/user.schema.json`.
After changing input types or declaration validation, regenerate them explicitly:

```sh
mise run schema:generate
```

Test-only Schemars derives follow the parser types; small semantic constraints cover validation derives cannot infer.
Keep parser/schema contract cases aligned.
Normal tests check freshness and Draft 7 validity without fetching schemas or rewriting artifacts.
The documentation build publishes the three files at the site root.

## Contribution policy

The following proposals conflict with the project's design:

- Custom merge/reconciliation logic: Git already owns it.
- A second template engine: MiniJinja is the engine.
- Code execution from rendering or init, including post-render tasks.
  A template can address the user with a note, not run their setup.
  The explicit test harness and native-Git integration are separate capabilities.
- A dedicated detach command: removing `.config/git.tpl.toml` stops future updates;
  rendered files are already ordinary project content, and retained refs preserve reattachment ancestry.
- A test-case matrix language: explicit case files keep combinations understandable.
- Runtime clock, environment, or machine values in rendering context.
  Interactive prompt seeds are confirmed answers, not runtime context.
- Implicit/default ref pushing or fetching.
  Explicit `tpl.autoPush` or `update --push` consent is supported; fetching remains explicit.
- Copier or Cruft compatibility.

These decisions and their rationale are recorded in the
[ADRs](https://noirbizarre.github.io/git-tpl/architecture/adr/).
A change of direction needs a superseding ADR.
Extra filters and globals create a lasting compatibility surface and are reviewed case by case under
[ADR-058](https://noirbizarre.github.io/git-tpl/architecture/adr/058-reviewed-template-conveniences/).

## Releases

Releases are run by [gh-ship](https://github.com/noirbizarre/gh-ship).
**Never bump a version or push a tag by hand.**

Pushes to `main` prepare a Release PR; merging it publishes the reviewed release.
`gh ship validate` runs on every pull request.
The [release guide](https://noirbizarre.github.io/git-tpl/development/releasing/)
owns the workflow, publication requirements, assets, and packaging procedures.

### Documentation and coverage services

In GitHub Settings → Pages, set Source to **GitHub Actions** before the first
documentation deployment. The workflow uses the `github-pages` environment.

Onboard `noirbizarre/git-tpl` to Codecov for coverage and test results.

## This repository is attached to a template

The toolchain, hooks, CI and release workflows come from
[rust.tpl](https://github.com/noirbizarre/rust.tpl):

```bash
git tpl status         # is there a template update pending?
mise tpl:update        # advance refs/tpl/<id>, recording any newly answered defaults
mise tpl:diff          # read what merging it would change
mise tpl:merge         # take it
```

`tpl:update` leaves HEAD, the index and rendered worktree files untouched.
It can record newly answered questions in `.config/git.tpl.toml`, unstaged.
Rendered changes reach your branch only through the merge.

Mise installs a pinned released git-tpl, independently of the build under development.
In a fresh clone, the tasks restore the missing template ref from merged render history before updating it.
Use a full clone, or `git fetch --unshallow` if needed, so that ancestry is available.
The scheduled template workflow reports drift without merging or publishing changes.

The initial merge retains project-specific contracts: the public library name `tpl`, release inputs and schemas,
archive layouts and Windows ZIPs, runtime man/completion generation, both AUR packages, and architecture checks.
These are ordinary Git customizations; marker comments do not create protected regions.
A fix that belongs to every project belongs in the template.

Files carrying template-owned content — `mise.toml`, `prek.toml`, `.config/rumdl.toml` —
have project-specific section markers. Add below them, or put global mise
tools between the begin/end project-specific tools markers. Git's 3-way merge
then preserves your additions across updates. A fix that belongs to every
project belongs in the template, not here.
