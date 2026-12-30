# Answers from a file

JSON/YAML answer files preserve null rather than converting it to an empty string.
Question types remain non-nullable: a null answer fails type validation for an applicable question.
The CLI text `--answer name=null` remains the string `null` for a string question.
TOML project configuration cannot store null, including nested nulls; library callers receive
`tpl::config::null_answer` rather than losing the value during serialization.

Personal `[defaults]` pre-fill interactive prompts in standalone `render` and `context` as well as project commands.
Repository-derived machine seeds still require a project, and personal defaults never apply under `--defaults`.

`--answers-from <path>` supplies answers from a TOML, JSON or YAML file, on `git tpl init`, `git tpl update`,
`git tpl pull`, `git tpl switch`, `git tpl render`, `git tpl context`,
and on the `--dirty` previews of `git tpl diff` and `git tpl show`.

```console
$ git tpl init https://github.com/noirbizarre/rust-library-template \
    --answers-from answers.toml
```

It exists because four unrelated things need the same thing:

- migrating from Copier, Cruft, or anything else that recorded its answers
- creating many projects from one set of house values
- rendering in CI, where there is no terminal to prompt at
- checking a template's fixtures in, so the template can have tests

A tool-specific importer would have bought only the first, and would have put someone else's file format in the
CLI surface permanently.

## The file

Strict dirty previews (`diff` and `show`) check keys supplied on the current invocation.
Obsolete recorded keys are ignored, as on `update`; explicitly supplying an obsolete key still fails strict checking.

Strings in files keep their type, even if they look like integers, booleans or arrays.
`--answer` text is parsed as the question's declared type.
Saved project answers have compatibility conversions during update and dirty previews:

| Current question | Saved value | Conversion |
| --- | --- | --- |
| `string` | Integer, finite float or boolean | Scalar text, such as `42` → `"42"` or `false` → `"false"` |
| `integer` / `float` | String | Parse numeric text; numeric bounds and finiteness still apply |
| `boolean` | String | Parse boolean text using the same aliases as `--answer` |
| `list` / `multi_choice` | String | Split into a comma-separated array |

For arrays, whitespace is trimmed and empty segments discarded; order and duplicates are preserved.
See [migrating saved lists](../commands/update.md#migrating-saved-lists) for persistence and validation rules.
See [migrating saved scalars](../commands/update.md#migrating-saved-scalars) for scalar parsing and formatting rules.
Other wrong-type saved values require an explicit correction or override with `--answer`.

Either a flat table of `name = value`:

```toml
project_name = "my-thing"
license = "Apache-2.0"
with_ci = true
port = 8080
```

…or those same pairs under an `answers` key, so a template's fixture file can carry other tables beside them:

```toml
[answers]
project_name = "my-thing"

[expect]
files = ["pyproject.toml"]
```

Nothing else is a valid shape.
A document that is not a table is refused (`tpl::answers::shape`) rather than silently supplying nothing.

## Formats

The same three the [data sources](data/index.md#formats) take, read by the same parsers, chosen by the file
extension:

| Extension | Format |
|---|---|
| `.toml`, anything else | TOML |
| `.json` | JSON |
| `.yaml`, `.yml` | YAML 1.2 |

YAML matters here specifically: `.copier-answers.yml` and most hand-written house-defaults files are YAML, and
requiring a `yq` step first would have undercut the point of the flag.
It is YAML 1.2, so `no` is the string `"no"`, and its size is limited — see
[About YAML](data/index.md#about-yaml).

## Types are preserved

This is the difference between the file and `--answer`.
A flag can only carry text, so `--answer port=8080` is a string that the question's declared type turns into an
integer.
A file carries the type it was written with.

A file value that does not match the question's declared type is an **error** (`tpl::eval::wrong_type`), never a
silent coercion.
`port = "eighty"` for an integer question fails; it does not become `0`.

## Unknown keys are ignored, and reported

A key naming no question in the template is skipped, and named on stderr:

```console
warning: answers ignored: they name no question in this template
  _src_path
  _commit
```

Both halves are deliberate.
Erroring would make the flag useless for the case that motivated it — a `.copier-answers.yml` carries `_src_path`
and `_commit`, and any long-lived template has dropped a question at some point.
Staying silent would make a typo'd key look exactly like an answer that had no effect.

Nothing about the ignored keys is recorded: `.config/git.tpl.toml` holds the answers to questions the template
actually asked.

Pass `--strict-answers` to turn that warning into an error, which is what a CI job wants: a key that names no
question is a typo, and a run that renders anyway has silently ignored an instruction.
Recorded answers stay lenient whatever the flag says — a template drops questions over time, and a project that
answered one is not at fault for it.

## A Copier answers file works unedited

```console
$ git tpl init https://github.com/example/rust-library \
    --answers-from .copier-answers.yml
```

This is not Copier compatibility, and is not meant to grow into it.
The flag maps names to names: a template whose questions were renamed between tools needs its answers edited.
Shipping a mapping language to avoid that would cost more than the editing does.

## Precedence

`--answers-from` is repeatable, and later files win over earlier ones — house defaults first, the specific file
on top:

```console
$ git tpl init <template> \
    --answers-from house-defaults.toml \
    --answers-from this-project.toml \
    --answer project_name=thing
```

The whole chain, highest first:

```text
--answer
  >  the last --answers-from
  >  earlier --answers-from
  >  answers recorded in .config/git.tpl.toml   (update, pull, switch and dirty previews)
  >  [defaults] in ~/.config/git-tpl/config.toml
  >  the question's default_from
  >  the question's default
```

The last three are the [user configuration](configuration.md#defaults) and the question's own declarations;
that page is the authoritative statement of the chain.

A question covered by none of them is asked as usual, unless `--defaults` or `tpl.interactive false` is in
force — in which case its default is taken, and a question with no default is an error
(`tpl::eval::unanswered`).

Standalone `render` and `context` do not load `tpl.interactive`; use `--defaults` explicitly for those commands.

## Failures

| Code | Meaning |
|---|---|
| `tpl::answers::read` | The file could not be read. The path is in the help. |
| `tpl::answers::parse` | It is not valid TOML, JSON or YAML. |
| `tpl::answers::shape` | It is not a table of answers. |
| `tpl::answers::unknown_key` | A supplied answer names no question, under `--strict-answers`. |
| `tpl::eval::wrong_type` | A value does not match the question's declared type. |

The path is resolved relative to your working directory, and is used as given.
It is deliberately not restricted to the project — you named it yourself, unlike a
[local data source](data/local.md) path, which comes out of a template repository and is therefore untrusted
input.
