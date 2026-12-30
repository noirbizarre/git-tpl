# ADR-064: Values are never escaped automatically

**Status:** accepted

**Relates to:** [ADR-012](012-template-loader.md)

Extends the rule against automatic JSON escaping in [ADR-063](063-minijinja-3.md) to HTML and XML.

## Context

MiniJinja chooses an escaping from a template's name, after removing `.jinja`.
`.html`, `.htm` and `.xml` select HTML escaping.

git-tpl renders a file's content without giving MiniJinja its name, so a rendered file is never escaped.
A partial is loaded by name, so `{% include "header.html.jinja" %}` escaped `<`, `&` and quotes in its values.
Moving text from a file into a partial therefore changed what it rendered.

## Decision

No name selects an escaping.
A value is written as it is unless the template uses a filter such as `escape` or `tojson`.

Escaping rendered files by name instead was rejected.
It would change the output of every existing HTML or XML file that uses a value,
and git-tpl renders source files for a project, not pages for a browser.

## Consequences

A template that relied on escaping in an included `.html`, `.htm` or `.xml` partial needs `| escape`.
Its next `git tpl update` can add a commit to the template ref even when the template did not change.
