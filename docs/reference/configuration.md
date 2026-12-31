# Configuration

For practical setup and editor association, see the [configuration guide](../usage/configuration.md).

## Editor schemas

| File | Published JSON Schema |
|---|---|
| `.config/git.tpl.toml` | [project.schema.json](../project.schema.json) |
| `~/.config/git-tpl/config.toml` | [user.schema.json](../user.schema.json) |

Both are self-contained Draft 7 schemas generated from the parser's actual types.
Use a `#:schema` TOML comment, not a `$schema` configuration key.
The editor may download the schema; git-tpl does not fetch it at runtime.
Published schemas follow `main`, rather than a frozen release.

Project configuration accepts unknown fields, while user configuration and its trust table reject them.
The schemas preserve these rules and validate structural types, composed lock shapes, and shortcut names.
They cannot validate a particular template's questions, uniqueness of composed owners,
repository state, or expression results; git-tpl checks those semantics.
The shared value model includes JSON null, but TOML has no null literal and project persistence rejects null answers.

Newly serialized project configuration includes its directive.
Updates do not rewrite unchanged configuration just to add or replace a schema comment.
User configuration is hand-authored and is never created or rewritten by this feature.

There are three places configuration lives, and the split is deliberate.
Each has exactly one owner.

```mermaid
flowchart LR
    accTitle: Configuration files and their owners
    project(".config/git.tpl.toml") --> shared("The project: versioned in Git, shared with everyone")
    user("~/.config/git-tpl/config.toml") --> personal("You: never committed, never read by anyone else")
    git(".git/config, ~/.gitconfig") --> preferences("tpl.* preferences")
```

A freshly cloned repository is fully understandable from `.config/git.tpl.toml` alone.
Neither of the other two is required for git-tpl to work, and nothing in either can change what a template
renders.

The test for which file something belongs in: **would a new contributor cloning this repository need it to be
true?**
If yes, `.config/git.tpl.toml`.
If it is about your machine or your habits, one of the other two — Git config if Git already models it, the user
configuration otherwise.

## `.config/git.tpl.toml`

Versioned with the project.
It contains the template reference, the answers used to render it and the exact commits of selected composed children.

```toml
[template]
source = "https://github.com/noirbizarre/rust-library-template"
ref = "main"

[answers]
project_name = "example"
license = "MIT"
ci = true
```

### `[template]`

| Key | Type | Default | Meaning |
|---|---|---|---|
| `source` | string | *required* | Any Git URL, or a local path. |
| `ref` | string | local source: checked-out branch/HEAD; URL: remote default branch | Branch, tag or commit SHA. |
| `id` | string | derived from `source` | The template identity. Determines the ref name. |
| `root` | string | from the manifest | Override the rendered subdirectory. |

**`ref`** takes anything Git does:

```toml
ref = "main"        # a branch — moves as the template moves
ref = "v1.4.0"      # a release tag — may move if upstream retags it
ref = "8b3e7d19a4c6e8f0123456789abcdef012345678" # a full commit ID — immutable
```

A branch is the usual choice.
Tags are stable only by upstream convention and are refreshed online.
Use a full commit ID when an immutable pin is required.
`git tpl update` resolves it fresh each time, which is the point: `update` is how you find out the template moved.

**`id`** is normally derived and normally left out.
Local `source` paths are relative to the project root, the directory containing `.config/`, even from a subdirectory.
`init` resolves its CLI path from the invocation directory and records a destination-project-relative spelling.
If this changes the derived identity, it records the original `id` explicitly.
URLs and scp-style addresses keep their spelling.
For old cwd-relative attachments, correct `source` manually and set `id` to the existing `refs/tpl/<id>` suffix.
Old relative `Template-Source` provenance used by `log` is also interpreted from the project root;
restore that layout when inspecting ambiguous historical paths.
See [ADR-043](../architecture/adr/043-project-relative-sources.md).

It determines the ref name, `refs/tpl/<id>`:

| `source` | derived `id` |
|---|---|
| `https://github.com/noirbizarre/rust-library-template` | `github-com-noirbizarre-rust-library-template` |
| `git@github.com:noirbizarre/rust-library-template.git` | `github-com-noirbizarre-rust-library-template` |
| `../rust-library-template` | `rust-library-template` |

The SSH and HTTPS forms of the same repository derive the *same* id, so switching between them does not orphan
the ref.

Use [`git tpl switch`](../commands/switch.md) when changing template sources or following a moved address.
It retains the existing ID and rendered ancestry, reuses compatible answers, and saves configuration unstaged.
Inspect with `git tpl diff` and integrate with `git tpl merge`.
For a manual attachment repair, set `id` explicitly to preserve the existing history — see
[Pointing at a different template](../usage/local-development.md#pointing-an-existing-project-at-a-different-template).

Changing the resolved `id` changes the ref name, so the next `git tpl update` finds no ref to advance and writes an
orphan commit instead: a new history, sharing no merge base with what your branch already merged.
Changing `source` only has this effect if it also changes the resolved `id`; an explicit `id` or equivalent source
spellings can keep the same ref.
Choose manual source/ID editing for a deliberately new attachment history;
ordinary source changes should use `switch` to retain the merge base.
A new history is never a substitute for recovering a ref you have not fetched yet.
`update` says which one it thinks happened — see
[When there is no ref to advance](../commands/update.md#when-there-is-no-ref-to-advance).

### `[answers]`

Every answered question, with its type preserved.
Written by `init`, updated by `update` when a template adds a question.

Editing this file by hand is supported and expected — change a value, run `git tpl update`, and the ref advances
with a new rendering.
That is how you change your mind about a choice you made at `init` time.

Questions skipped by a `when` condition have no entry.

### `[[composed]]`

When a template uses `[[compose]]`, `init` and `update` record the resolved child source, requested `ref`,
parent list question (`from`) and full `commit` SHA for every nonempty selection.
For example:

```toml
[[composed]]
from = "modules"
source = "https://github.com/org/module-template"
ref = "main"
commit = "1122334455667788990011223344556677889900"
```

The ref can advance independently of the parent; `update` refreshes the commit, including when no files change.
An empty selection removes its record without fetching the child.
These entries record what was rendered, not whether it was merged into the project.

### What does *not* go here

No sync state.
No record of what has been merged.
No local preferences.
No credentials.
No paths that only exist on your machine.

The rendered ref is the state.
Duplicating it into a file would create two sources of truth that can disagree, and the file would be the one
that is wrong.

## `~/.config/git-tpl/config.toml`

Yours.
Never committed, and never read by anyone else — so nothing in it may change what a template renders.
See [ADR-013](../architecture/adr/013-user-configuration.md).

The path follows XDG: `$XDG_CONFIG_HOME/git-tpl/config.toml`, falling back to `~/.config/git-tpl/config.toml` —
see [the environment](#the-environment) for what counts as set.
An absent file is the normal case, not an error.
Unknown keys *are* an error — nothing generates this file, so a key that is not understood is a typo.

```toml
[defaults]
author = "Axel Haustant"
license = "MIT"

[shortcuts]
gh = "https://github.com/"
ghs = "ssh://git@github.com/"

[trust]
templates = ["github.com/noirbizarre/*"]
```

Three sections, and deliberately nothing else.

| Section | What it does |
|---|---|
| `[defaults]` | Pre-fills a prompt whose question has the same name. |
| `[shortcuts]` | Expands a leading `<name>:` in a template URL you type. |
| `[trust]` | Templates whose network data is fetched or cloned without a confirmation. |

### `[defaults]`

A key matching a question's name pre-fills that question's prompt.
Press Enter and it becomes your answer, recorded in `.config/git.tpl.toml` like any other.

```toml
[defaults]
author = "Axel Haustant"
email = "axel@example.com"
license = "MIT"
```

**It seeds a prompt and nothing else.** If the question is not asked — `--defaults`, `tpl.interactive false`, CI —
the `[defaults]` section is ignored for answer selection and the template's own `default` applies.
The `[shortcuts]` and `[trust]` sections remain effective according to their normal rules,
including persistent trust authorizing declared network access without a prompt.
Anything else would mean the same template rendered two different trees on two machines, and then an unchanged
template would no longer produce no commit.
It is the same rule [`default_from`](templates/questions.md#machine-seeded-defaults) already follows.

Any question type may be seeded, not only `string`.

Precedence, highest first:

```
1.  --answer
2.  --answers-from                    (the last file given wins)
3.  answers in .config/git.tpl.toml   (update, pull, switch and dirty previews)
4.  [defaults]                        ← this file
5.  default_from
6.  the question's own default
```

`[defaults]` sits above `default_from` because the two are different kinds of statement: `default_from` is the
*template author* guessing where the answer usually comes from, and `[defaults]` is you saying it outright.

A key naming no question — or naming one of another type — is skipped in silence.
That is deliberate, and differs from `--answers-from`: you write this file once for every template you will ever
generate, so it is *expected* to overshoot, and warning about `author` on every template that has no `author`
question is how a warning stops being read.

### `[shortcuts]`

A prefix substitution on a leading `<name>:` in a template URL you type.

```toml
[shortcuts]
gh = "https://github.com/"
ghs = "ssh://git@github.com/"
mine = "https://github.com/noirbizarre/"
```

```sh
git tpl init gh:org/rust-library-template
git tpl init mine:rust-library-template
```

!!! warning "The expanded URL is what gets recorded"

    `.config/git.tpl.toml` receives `https://github.com/org/...`, and the template id — and so `refs/tpl/<id>` —
    is derived from that.
    A shortcut never leaves your machine.
    If it did, a project you created would be unusable by anyone without your file, and every contributor would
    derive a different ref for the same template.

The rules, all of them:

- Only the URL you type on the command line is expanded. A source read out of a repository never is, because
  expansion happens before git-tpl's internals see the argument at all.
- An unknown `foo:` is left alone — it may be a real scheme. Only names present in this file expand.
- Expansion happens once, never recursively. `ghs = "ssh://git@github.com/"` does not then expand as `ssh:`.
- A name may not contain `/`, and may not be `https`, `http`, `ssh`, `git` or `file`. Those are refused when the
  file is read, not when a shortcut is used.

`gh` and `ghs` are separate names rather than one name whose scheme git-tpl guesses.
The reason to want the SSH form is a private repository, and inferring which one you meant from whether a clone
failed is exactly the retry logic that produces incomprehensible authentication errors.

### `[trust]`

Templates whose network data sources are reached without asking you first — both [remote](data/remote.md) URLs
and [Git](data/git.md) repositories.
An entry names a *template*, and covers every data source that template declares.
It does not cover the other repositories the template builds on: each remote
[`[extends]`](templates/format.md#extends) ancestor and each remote [`[[compose]]`](templates/composition.md) child
needs an entry that matches its own source, or `--trust` for the whole invocation.

```toml
[trust]
templates = [
  "github.com/noirbizarre/*",
  "github.com/myorg/**",
]
```

Patterns are matched against the template's source URL, normalised first: the scheme, any userinfo, the port, a
trailing `.git` and a trailing slash are dropped, backslashes are read as path separators, and what is left is
folded to lower case.
One entry therefore covers every way of writing the same repository:

```
github.com/org/t   matches   https://github.com/org/t
                             git@github.com:org/t.git
                             ssh://git@github.com:22/org/t/
                             gh:org/t          (shortcuts expand first)
```

You may write a pattern as a full URL if that is what you have to hand — both sides are normalised the same way.

Globs only, over `/`-separated segments:

| | |
|---|---|
| `*` | any run of characters **within** one segment |
| `**` | any number of segments |

No regular expressions and no negation.
This list decides whether a fetch happens, and a trust list that needs debugging is a trust list that will be got
wrong.

**A match grants even when nothing can be asked** — under `--defaults`, in CI, anywhere.
The entry is prior consent, deliberately written, and no weaker than `--trust`.
A template the list does *not* name is still refused, loudly, when there is nobody to ask: nothing is granted by
omission.

**What trust gates.** Only what a template asks git-tpl to do on its behalf, which today means any network access
its data sources require — a [remote](data/remote.md) fetch, a [Git](data/git.md) source's clone — plus cloning a
remote [`[extends]`](templates/format.md#extends) ancestor or `[[compose]]` child, which is the same kind of network
access, gated the same way, checked once per repository rather than once for the whole template.
Rendering never requires trust, because a template cannot execute anything, trusted or not.

Note the name: the project file is `git.tpl.toml`, mirroring `git tpl`; this one is named after the binary.
Two shapes, so a stray copy of one is never mistaken for the other.

## Git configuration

Git source-object storage is machine-local and controlled by `--cache-dir`, `GIT_TPL_CACHE_DIR`,
or `$XDG_CACHE_HOME/git-tpl` (falling back to `~/.cache/git-tpl`).
It is not recorded in project configuration.
See [cache location, freshness, offline behavior and maintenance](../commands/cache.md).

Local, per-user, per-repository behaviour.
All keys are under `tpl.`.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `tpl.remote` | string | `origin` | Remote used by `git tpl fetch` and `git tpl push`. |
| `tpl.autoPush` | bool | `false` | Push the rendered ref when `update` creates a rendered commit. |
| `tpl.interactive` | bool | `true` | Prompt for unanswered questions. `false` behaves as `--defaults`. |
| `tpl.testCommands` | bool | `true` | Run a `git tpl test` case's `[commands]`. `false` implies `--skip-commands`. |
| `tpl.log.relativeDate` | bool | `true` | Relative commit ages in `log`; `false` shows UTC dates and times to the minute. |

```sh
git config tpl.remote upstream
git config --global tpl.interactive false
```

`tpl.testCommands` also reads global/system configuration when `git tpl test` runs outside a repository.
When invoked from elsewhere, the template under test's repository-local configuration is not consulted.

Standalone `render` and `context` do not load `tpl.interactive`, including a globally configured value.
Pass `--defaults` explicitly to disable their answer prompts.

For machine-seeded prompt defaults, a question declaring
[`default_from`](templates/questions.md#machine-seeded-defaults) has the keys it names — `git:user.name`, or
`git.user.name` inside an expression — read, read-only, to pre-fill its prompt.
The same applies to the project's remote URL and directory name, the UTC datetime, and the current OS login name.
The seed expression `user.name` reads the OS account through native APIs, independently of Git's `git.user.name`.
An unavailable, blank, or non-UTF-8 login name is undefined, allowing an expression fallback.
These prompt defaults apply only during interactive answering,
and a seeded value reaches the project only as an answer you accepted.
Other Git configuration reads serve ordinary Git operations: commit creation needs `user.name` and `user.email`,
and native integration and diff presentation honor their normal drivers, hooks, signing and display settings.
These operational reads are independent of machine-seeded prompt defaults.

### Precedence

Highest wins:

```
1.  command-line flags        --remote upstream
2.  repository config          .git/config
3.  user config                ~/.gitconfig
4.  system config              /etc/gitconfig
5.  built-in default
```

This is Git's own precedence, unchanged, because git-tpl reads these keys through libgit2's configuration
snapshot rather than parsing files itself.
`git config tpl.remote` tells you what git-tpl will use.

### Why these are not in `.config/git.tpl.toml`

They are preferences, not project identity.
`tpl.autoPush` is a statement about how *you* work; committing it would impose it on every contributor.
Conversely, the template source is a property of the project, and putting it in `.git/config` would mean a fresh
clone had no idea where the project came from.

### Why these are not in the user configuration either

Git already models remotes, and it already has a precedence chain across system, user and repository files that
people know.
Reimplementing either would mean `git config tpl.remote` no longer told you the truth.
The user configuration holds the three things Git has no opinion about: what a prompt should be pre-filled with,
what a URL prefix abbreviates, and which templates you have already agreed to let reach the network.

## The environment

Git-tpl itself reads the environment variables below and writes none.
The native Git display used by `diff` also inherits Git's environment, including `GIT_PAGER` and `PAGER`.
See [`git tpl diff`](../commands/diff.md#your-git-display-settings) for pager and diff configuration.

| Variable | Read for |
|---|---|
| `XDG_CONFIG_HOME` | Where `git-tpl/config.toml` and the global ignore file live. Honoured only when **absolute**; an empty or relative value is unset, per the XDG specification. |
| `XDG_CACHE_HOME` | Absolute cache home; Git source objects live under `git-tpl`. Relative or empty values are ignored. |
| `GIT_TPL_CACHE_DIR` | Absolute Git source cache root; `--cache-dir` takes precedence. |
| `HOME` | The fallback for the above: `$HOME/.config`. Also where default SSH keys (`~/.ssh/id_ed25519` and the rest) are looked up when a git remote needs authenticating. |
| `USERPROFILE` | The Windows fallback when `HOME` is unset or empty, and the one libgit2 itself uses. Git for Windows usually exports `HOME`, but nothing guarantees it. |
| `SSH_AUTH_SOCK` | The SSH agent used when a git remote needs authenticating, tried before the default keys. |
| `ALL_PROXY`, `HTTPS_PROXY`, `HTTP_PROXY` | The proxy for [HTTP data sources](data/remote.md), in upper or lower case. The first one set, in this order, is used for every request. Cloning and fetching Git repositories does not use them. |
| `NO_PROXY` | Hosts reached without that proxy. |
| `NO_COLOR` | [no-color.org](https://no-color.org). Any value but an empty one disables colour, including `0`. |
| `FORCE_COLOR` | [force-color.org](https://force-color.org). `0` and `false` disable colour; any other value forces it. |
| `CLICOLOR_FORCE` / `CLICOLOR` | [bixense.com/clicolors](https://bixense.com/clicolors/). `CLICOLOR_FORCE` forces colour unless it is `0`; `CLICOLOR=0` disables it. |
| `TERM`, `COLORTERM`, `TERM_PROGRAM`, `CI` | What the terminal supports. `TERM=dumb` means no colour. |
| `GITHUB_ACTIONS` | `true` enables GitHub Actions annotations in `git tpl test`; see [test output](test-cases.md#under-github-actions). |

Colour precedence, highest first — `--color` decides outright when it is not `auto`, and only then does the
environment get a say:

```
1.  --color always | never
2.  NO_COLOR                   → no colour
3.  FORCE_COLOR                `0` or `false` → no colour, anything else → colour
4.  CLICOLOR_FORCE             not `0` → colour
5.  CLICOLOR=0                 → no colour
6.  not a terminal             → no colour
7.  does the terminal support colour?
```

An empty variable counts as unset.
If you export `NO_COLOR`, you get plain output even where `FORCE_COLOR` is set.
To force colour for one command, use `--color always`, or clear the variable: `NO_COLOR= FORCE_COLOR=1 git tpl status`.

`FORCE_COLOR` and `CLICOLOR_FORCE` also apply when the output is not a terminal,
which is how a CI job gets coloured logs.

A terminal supports colour unless `TERM` names one that does not, such as `dumb`, `unknown` or `vt100`.
When `TERM` is unset, Linux and macOS terminals get colour only if `COLORTERM`, `CLICOLOR` or `CI` is set.
The complete rules are those of [console-colors](https://github.com/noirbizarre/console-colors#precedence).

These rules govern git-tpl's own output.
In command messages, diagnostics and prompts, inline code such as paths, identifiers and suggested commands
uses cyan highlighting when colour is enabled, and backtick delimiters in plain output.
[JSON](json.md) keeps the original text, and only has colours when you view it in a terminal.
They also apply to built-in help and argument-parsing errors.
Terminal detection follows the stream you read: stdout for help, stderr for errors and everything else.
Help redirected to a file is therefore plain, even when you run the command in a terminal.
For command-specific help, put colour options first: `git tpl --color always help update`.
On malformed input, colour options encountered after the parsing failure may not affect its diagnostic.
For `diff` patches and diffstats, `--color=always|never` overrides Git's colors,
while `auto` leaves Git's `color.diff`, `color.ui` and stdout terminal detection in control.

None of these reach a template.
A rendered tree cannot depend on where it was rendered — that is [invariant 2](../architecture/determinism.md).

## Terminal message blocks

When a command fails, its error starts with the diagnostic code.
The message follows, then its causes, the source it points at, and the help:

```text
tpl::render::content

  x failed to render `a.txt.jinja`
  `-> tpl::eval::expression

        x failed to evaluate `a.txt.jinja`
        help: expression: {{ x | nosuchfilter }}
              reason:     unknown filter: filter nosuchfilter is unknown (in
              <string>:1)
```

A cause is drawn as a branch of the error it explains, with its own code, source and help.
Wrapped help continues under the help text, and explicit line breaks are preserved.
Lines wrap at spaces and hyphens, so a path without them is never split, even when it is longer than the terminal.
With colour, the drawings use Unicode characters instead of ASCII.
Terminal escape sequences found in messages or source never reach the terminal.

In warnings, `lint` findings and success reports, supporting details are nested under the statement they explain,
two spaces per level.
Lists and suggested commands inside them keep their extra indentation.
