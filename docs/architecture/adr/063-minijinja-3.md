# ADR-063: MiniJinja 3 changes what expressions render

**Status:** Accepted

**Relates to:** [ADR-003](003-minijinja-only.md), [ADR-006](006-no-runtime-context.md)

[ADR-064](064-no-automatic-escaping.md) extends the rule against automatic JSON escaping to HTML and XML.

## Context

MiniJinja is the only template engine, so its behavior is part of what a template author relies on.
[MiniJinja 3](https://github.com/mitsuhiko/minijinja/blob/main/CHANGELOG.md) follows Jinja2 more closely than
version 2 did, and some expressions now produce different text.

git-tpl promises that the same template revision, answers and data produce the same tree.
That promise holds for one version of git-tpl.
An upgrade that changes the engine can change the tree while the template stays the same.

## Decision

Upgrade to MiniJinja 3 and accept its behavior.

git-tpl does not reproduce version 2's output.
Doing so would mean maintaining a private dialect of Jinja, which the MiniJinja and Jinja2 documentation
would describe incorrectly.

`tests/expression_semantics.rs` records what representative expressions produce.
A MiniJinja upgrade that changes a recorded line is a breaking change to git-tpl,
and needs an entry in [the template reference](../../reference/templates/context.md#changes-with-minijinja-3).

Enable MiniJinja's `json` feature, so that template authors can write JSON with `tojson`.
The feature also escapes values automatically in partials whose name ends in `.json`, `.js` or `.yaml`.
git-tpl turns that off, because it would add quotes to the output of existing partials.

## Consequences

The first `git tpl update` after the upgrade can add a commit to the template ref,
even when the template and the answers did not change.
The user reviews and merges it like any other update.

The most visible difference is that a list or map printed directly uses single quotes.
The result is still a valid TOML array, but it is not valid JSON.
A template that wrote JSON this way needs `tojson`.

Computed values keep their types: a tuple becomes a list when it is stored as a value.
