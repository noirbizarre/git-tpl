# `git tpl questions`

List a template's questions and their schema, without asking any of them.

```sh
git tpl questions ./my-template
git tpl --json questions ./my-template
```

## Options

| Option | Meaning |
|---|---|
| `<template>` | The template — a Git URL or a path. Defaults to `.`. |
| `--ref` | Branch, tag or commit to read the schema from. |
| `--root` | Override the manifest's render root with this subdirectory. Manifest discovery stays at the repository root. |
| `--dirty` | Read the template's working tree rather than its `HEAD`. Local templates only. |
| [`--json`](../reference/json.md#questions) | A global flag. The schema on stdout as one object. |

`--ref` and `--dirty` are mutually exclusive — asking for both is refused at the parser. With neither, a local
template reads its checked-out branch's `HEAD`; a URL reads the remote's default branch.

`--dirty` is the one to reach for while authoring: it shows the schema a question you have just added produces,
before you commit it.

`init --dry-run` lists question *names*, on stderr, and needs a network fetch to do it — no repository at the
destination required. That is enough to reassure a human and not enough to write an answers file with — which
is what anything driving git-tpl non-interactively needs first.

## Generating an answers file

Question JSON includes string validation as `pattern`/`message` and list-item validation as
`itemPattern`/`itemMessage`, plus multiselect bounds as `minChoices`/`maxChoices`. Unset constraints are `null`;
messages include the same effective fallback used when validating answers.
Numeric questions expose `min`/`max`, strings expose `minLength`/`maxLength`,
and lists expose `minItems`/`maxItems` and `itemMinLength`/`itemMaxLength`.
The `float` type accepts finite integer or floating-point answers.
See [primitive constraints](../reference/templates/questions.md#primitive-constraints) for validation semantics.
The `fuzzy` boolean exposes the question's interactive search hint.
False means substring typeahead for choice questions; this hint has no effect on preparing unattended answers.
The `legacy` object maps old saved choice values to current values; it is `{}` when absent.
It describes recorded-answer migration only; use current choice values when preparing explicit answers.

```sh
git tpl --json questions ./tpl \
  | jq -r '.questions[] | select(.default != null and .defaultIsExpression == false)
           | "\(.name) = \(.default | tojson)"' > answers.toml
```

## Three things that are not in the manifest

### Resolution order

Questions come out in the order they are asked, not the order they are declared.
When a `when` or a `default` references an earlier answer, that is the order they must be answered in — and it
is what the dependency graph already computes for prompting.

### `defaultIsExpression`

A default may be an expression:

```toml
[questions.bin_name]
type = "string"
default = "{{ crate }}"
```

The schema reports the raw string *and* that it is derived.
A caller that took it literally would write `{{ crate }}` into the answers file.

### `choicesResolved`

When `choices_from` points at a data file inside the template repository, the values are resolved and included,
so a caller does not have to fetch and parse the file itself.
`choicesResolved` remains an array of string values.
`choicesResolvedDetails` adds normalized `{value, label, help}` records, with absent labels replaced by their values.
Static TOML, JSON and YAML use the render loader, including explicit formats, checksums and inherited data origins.
Root arrays are supported; invalid static data fails rather than producing a filtered or empty list.

Only for template-local sources.
Dynamic sources and project-local sources remain unresolved.
A remote one would mean this command silently acquired a network fetch, which a command that reads a manifest
should not do.

## See also

- [`git tpl context`](context.md) — the resolved values, rather than the declaration.
- [Answers from a file](../reference/answers.md) — precedence and file formats.
