# `git tpl completion`

Print a completion script generated from the CLI's command definition.

```sh
git tpl completion <bash|zsh|fish|elvish|powershell>
```

The selected shell is required.
Stdout contains the script itself, including under `--json`; there is no JSON envelope.
Redirect it to your shell's completion directory, then follow the
[shell setup guide](../usage/completion.md) to enable completion for `git tpl`.
