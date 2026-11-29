# `git tpl man`

Generate the manual page from the CLI's command definition.

```sh
git tpl man [--out-dir PATH]
```

Without `--out-dir`, write troff to stdout.
With `--out-dir`, create the directory and write `git-tpl.1` plus a page for each visible subcommand into it.
Stdout is not wrapped in JSON, including under `--json`.

```sh
git tpl man --out-dir ~/.local/share/man/man1
```

See [installing the man page](../usage/completion.md#the-man-page) for Git's help integration.
