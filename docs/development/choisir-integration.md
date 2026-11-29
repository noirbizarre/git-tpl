# Choisir integration

git-tpl uses the published choisir 0.3.0 crate with its `fuzzy` feature.
Choisir supplies text input, selections and confirmations; console supplies terminal primitives.
Every widget shares choisir's `MinimalTheme` and a `PromptLayout` configured for inline option descriptions.
Confirmation controls always appear below the heading, including when the question has no help.
Console's stderr color policy keeps the presentation consistent with `--color`.
Dialoguer remains an implementation dependency of choisir rather than a direct git-tpl dependency.

## Prompt presentation

Question help is structured metadata supplied through `with_help`.
It appears dimmed beside the question with a ` - ` separator and is omitted from accepted summaries.
Text entry automatically moves below headings with help:

```text
Crate name - Also the GitHub repository name. Lowercase, dash-separated.
›
```

Without help, input stays compact:

```text
GitHub owner › noirbizarre
```

The default after the marker is a dimmed ghost preview outside the editable buffer.
Enter accepts it, typing replaces it, and deleting back to empty restores it.
git-tpl additionally treats whitespace-only submission as accepting the default.
The effective value still passes the existing type, bounds and pattern validation before it becomes an answer.

Boolean questions and backport reversal approvals put the filled Yes/No buttons on a separate row:

```text
Enable CI - Add a GitHub Actions workflow
› [ Yes ] [ No ]
```

The brackets illustrate placement; the actual buttons retain the supplied theme's fill and focus styles.
Without help, the question still occupies its own row above the controls.
Accepted summaries stay compact as `Question · Yes/No` and omit help.
The button pair stays together when it fits; very narrow terminals wrap it as needed,
and very short terminals prioritize controls over contextual text.

`DescriptionPosition::Inline` keeps each option's description beside its label, independently dimmed:

```text
Project shape ›
   Binary only - src/main.rs and the CLI modules, no library crate
   Library only - src/lib.rs, no binary, no CLI dependencies, no binary packaging
 > Library + binary - A public library and a thin CLI over it
```

Descriptions remain separate from labels: substring/fuzzy matching searches labels only,
typed values stay independent of duplicate labels, and summaries omit descriptions.
Long descriptions are ellipsized to fit one row; headings with help can wrap.
Critical network-consent context is still listed in full before the first consent question.

Choice prompts use substring typeahead by default.
Set `fuzzy = true` on the question for noncontiguous matching with static or data-derived lists.
See [question search](../templates/questions.md#searching-choices-interactively).
Consent and hunk menus keep search disabled.
PageUp/PageDown move focus through question choices and hunk lists by the current rendered viewport,
clamping at the first/last result rather than wrapping.
Paging works with filtered choices without toggling checked values or changing their returned order.

Other 0.3.0 improvements include style isolation during wrapping/clipping and best-effort frame cleanup on unwinding.
Git-tpl keeps its own validation rather than adopting choisir's new Input constraints:
their grapheme-count and whole-string regex semantics differ from the template contract.
Description searching, Vim keys, action shortcuts and display transformations remain opt-in library features
without a new application policy in this integration.

## Cancellation and output

All widget interactions use stderr, so stdout remains suitable for JSON consumers or `git am`.
Text input and confirmations return cancellation on Escape or Ctrl-C without terminating by signal.
For searchable selections, Escape first clears a nonempty query; Ctrl-C cancels immediately.
Cancelling a reversal declines that proposal; cancelling hunk selection aborts the command,
distinct from explicitly confirming an empty selection.

Interactive widgets require stderr to be a terminal.
Automation uses explicit answers, answer files, or `--defaults` rather than piping keystrokes.

## Verification

```sh
mise run build
mise exec -- cargo test --test prompts --test primitive_prompt --test choice_bounds
```

The tests use real Git repositories and a PTY, redirect stdout independently,
wait for prompts before sending keys, and verify terminal attributes after exit.
They cover heading/help placement, inline descriptions, ghost-default acceptance/replacement/restoration,
personal seeds, duplicate labels, validation and list retries, choice bounds, typeahead/fuzzy search,
hidden checked values, page navigation, below-heading confirmations, color policy,
consent and text cancellation, and backport selection/approval.
Accepted hunk output is applied to the real template repository with `git am`.
These terminal tests are Unix-only; Windows interactive presentation needs a terminal run.

Choisir 0.2.0 resolves the initial integration's prompt-help, inline-description and ghost-input requests
([#1](https://github.com/noirbizarre/choisir/issues/1),
[#5](https://github.com/noirbizarre/choisir/issues/5),
[#6](https://github.com/noirbizarre/choisir/issues/6)),
including the former signal-based text-cancellation limitation.
Choisir 0.3.0 adds the requested below-heading confirmation controls
([#8](https://github.com/noirbizarre/choisir/issues/8)) and opt-in page navigation used here.
