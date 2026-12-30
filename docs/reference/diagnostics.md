# Diagnostic codes

Every runtime diagnostic after successful argument parsing carries a code of the form `tpl::<area>::<kind>`.
Under [`--json`](json.md) it is the `error.code` field; in text output it is the first line of the diagnostic.
Argument-parser failures have no JSON envelope or `error.code`; see [JSON failures](json.md#failure).

**The codes are the stable surface.**
Messages are not, and are expected to improve.
A caller that matches on prose will break the next time one does; a caller that matches on a code will not.
Removing or renaming a code is a breaking change, and a test pins the set so it cannot happen by accident.

## Reading a failure

```console
$ git tpl --json render ./template --output ./out --defaults
{"ok":false,"error":{
  "code":"tpl::render::content",
  "message":"failed to render `Cargo.toml.jinja`",
  "causes":[{"code":"tpl::eval::expression","message":"undefined value","help":"..."}]}}
```

`causes` is where the actionable detail lives.
Composed child failures retain their nested diagnostic codes and help in this chain.
Template tests may match an inner code with `expect.error`, including errors wrapped by `tpl::compose::child_failed`.
The outer error names the file; the one beneath it names the expression and the reason.
Branch on the outer code to decide *what kind* of failure it is, and read the innermost one to say *why*.

## Templates

Something is wrong with the template itself.

Unknown keys are ignored in permissive manifest tables, so a misspelled key there reads as unset.
Structured choices and file policies reject unknown properties instead;
see the [manifest format](templates/format.md) for parsing rules.

| Code | Meaning |
|---|---|
| `tpl::manifest::missing` | No `template.toml` at the source. |
| `tpl::manifest::parse` | `template.toml` is not valid TOML, a declared key has the wrong type, or a strict structure contains an unknown key. |
| `tpl::manifest::name_collision` | A question and a computed value share a name. |
| `tpl::manifest::invalid_question` | A question declaration is not coherent — see the message. Covers a `default_from` naming no source, one whose expression does not parse, one referencing something that is not a [seed namespace](templates/questions.md#machine-seeded-defaults), and a `default_when_skipped` with no `when` to skip or no `default` to inject. |
| `tpl::manifest::conflicting_note` | Both `note` and `note_file` are declared. Keep one. |
| `tpl::manifest::invalid_remote` | A `[remotes]` entry has no name, no URL, or a name Git will not accept. |
| `tpl::manifest::invalid_extends` | An `[extends]` declaration has no `source`, no `rev`, or an empty `remove` path. |
| `tpl::manifest::invalid_compose` | A `[[compose]]` declaration lacks `source`, `ref` or a unique `from` naming a list question. |
| `tpl::manifest::extends_kind_collision` | A name is declared as a question by one layer of an `[extends]` chain and a computed value by another. |
| `tpl::graph::invalid_expression` | An expression in the manifest does not parse. |
| `tpl::graph::unknown_reference` | An expression names something the template never declares. Carries a suggestion. |
| `tpl::graph::cycle` | Questions, computed values or data sources depend on each other in a loop. |
| `tpl::resolve::missing_root` | The render root does not exist in the template. |
| `tpl::resolve::minimum_version` | The template requires a newer git-tpl; upgrade to the reported minimum or newer. |
| `tpl::resolve::dirty_needs_local` | `--dirty` was used on a remote template, which has no working tree. |
| `tpl::resolve::cache` | Legacy template-cache preparation failure; current persistent storage uses `tpl::cache::*`. |
| `tpl::extends::unpinned` | An `[extends].rev` resolves to a branch rather than a tag or a commit. See [ADR-034](../architecture/adr/034-template-inheritance.md). |
| `tpl::extends::cycle` | An `[extends]` chain revisits a template it has already resolved. |
| `tpl::extends::depth` | A template has more than 8 `[extends]` ancestors. |
| `tpl::extends::remove_missing` | `[extends].remove` names a path the parent does not have. |
| `tpl::extends::untrusted` | A remote `[extends]` ancestor was not authorised. Pass `--trust`, add the template to `[trust]`, or answer the confirmation interactively — unlike `tpl::data::untrusted`, a `git tpl test` case's own `trust` field never grants this; see [ADR-034](../architecture/adr/034-template-inheritance.md). |
| `tpl::extends::cancelled` | The confirmation for a remote `[extends]` ancestor was cancelled. |
| `tpl::compose::invalid` | A chosen module list is malformed, contains duplicates within that list or exceeds the limit. |
| `tpl::compose::untrusted` | A remote child was not authorised before its repository could be cloned. |
| `tpl::compose::collision` | Two rendered templates would produce the same project path. |
| `tpl::compose::child_failed` | A child repository could not be resolved or rendered; inspect its cause. |
| `tpl::compose::nested` | A composed child also composes other children. Keep siblings in the parent. |

## Source cache

See [cache management and offline behavior](../commands/cache.md).

| Code | Meaning |
|---|---|
| `tpl::cache::corrupt` | Invalid cache metadata, repository, or incomplete objects. Clear the entry and retry online. |
| `tpl::cache::http_corrupt` | Invalid HTTP body or metadata. Run `git tpl cache clear sha256:<digest>` and retry online. |
| `tpl::cache::http_digest` | Invalid HTTP cache selector. Use `sha256:` followed by 64 hexadecimal characters. |
| `tpl::cache::io` | Cache storage or locking failed. Check permissions/free space, or choose `--cache-dir`. |
| `tpl::cache::location` | No cache location is available. Supply `--cache-dir` or `GIT_TPL_CACHE_DIR`. |
| `tpl::cache::offline` | A network-capable operation conflicts with offline mode. Retry without `--offline`. |
| `tpl::cache::offline_miss` | The requested full commit is not completely cached. Fetch it online first. |
| `tpl::cache::offline_reference` | A symbolic ref or abbreviation cannot resolve offline. Use a cached full commit ID. |
| `tpl::cache::unpinned` | Direct cache acquisition required a tag or commit, but got another name. Use a full commit ID. |

## Log

[`git tpl log`](../commands/log.md) needs an exact applied source-history boundary.

| Code | Meaning |
|---|---|
| `tpl::log::dirty` | Applied input was uncommitted. Commit the template, update and merge a clean rendering. |
| `tpl::log::invalid_range` | Unsupported range syntax. Use REF or A..B; omitted endpoints mean applied. |
| `tpl::log::missing_commit` | The historical source commit is unavailable. Restore it or unshallow the source clone. |
| `tpl::log::not_applied` | No rendering is reachable from `HEAD`. Merge the rendered ref first. |
| `tpl::log::provenance` | Unusable applied provenance. Restore original history or merge a new valid rendering. |

A missing rendered ref uses `tpl::ops::no_rendered_ref`; invalid endpoint references use `tpl::git::no_such_revision`.

## Rendering

| Code | Meaning |
|---|---|
| `tpl::render::content` | A file failed to render. The cause names the expression. |
| `tpl::render::path` | A path segment failed to render. |
| `tpl::render::file_path` | A `[files]` key is not a canonical relative output path. Use the final output name, without unsafe components or a source-root prefix. |
| `tpl::render::escapes_tree` | An output path contains traversal, `.git` (any case), NUL, a backslash or drive prefix, or its basename vanishes. Transparent directory pieces are normalized before validation. |
| `tpl::render::collision` | Two template files render to the same output path. |
| `tpl::render::partial_not_utf8` | A `.jinja` file outside the render root is not text. |

## Linting

Reported by [`git tpl lint`](../commands/lint.md) as findings rather than raised as errors, so they arrive in the
`diagnostics` array rather than in `error`.
Only `severity: "error"` fails the command, unless [`--deny`](../commands/lint.md#choosing-what-fails) names a warning
or the whole severity.

| Code | Severity | Meaning |
|---|---|---|
| `tpl::lint::degenerate_path` | error | A conditional segment leaves a literal suffix outside the block, so it renders to something like `.yaml` instead of being skipped. |
| `tpl::lint::collision` | error | Two paths can collapse to the same name for some answer set. |
| `tpl::lint::syntax` | error | A `.jinja` file does not parse, including in branches no answer set reaches. |
| `tpl::lint::foreign_expression` | warning | A `${{ ... }}` MiniJinja will consume, rendering it to `$`. |
| `tpl::lint::undeclared` | warning | A file body uses a name the template does not declare. Renders empty unless `strict = true`. |
| `tpl::lint::unguarded_gate` | warning | A file body reads a `when`-gated question without checking `is defined`/`is not defined` or defaulting it. Absent, not null, whenever its `when` is false — unless `default_when_skipped = true`, which excludes the question from this rule. |
| `tpl::lint::absorbed_key` | warning | A top-level manifest key is written after a table header, so TOML gives it to that table. The top-level key is never set. |
| `tpl::lint::shadowed_name` | warning | An `{% import %}`/`{% from %}` alias, or a `set`/`with`/`for`/`macro` binding, reuses a question or computed name — the rest of the file sees the binding, not the answer, and a comparison against it is silently never true. |
| `tpl::lint::shadowed_builtin` | warning | A question or computed value is named after a MiniJinja global (`range`, `dict`, `namespace`, `debug`). Harmless while always present, but a `when`-gated question by that name is absent, not undefined, whenever its `when` is false — the builtin wins instead. |
| `tpl::lint::missing_note_file` | error | `note_file` names a path the template repository does not contain. Reported without a repository, before an `init` refuses. |
| `tpl::lint::invalid_migration` | error | A file in `migrations/` is not valid TOML, or does not match the schema — see [Migrations](#migrations). |
| `tpl::lint::missing_migration_file` | error | A migration's `message_file` names a path the template repository does not contain. |

These two are about the flags rather than the template, so they are raised as errors before anything is checked:

| Code | Meaning |
|---|---|
| `tpl::lint::unknown_code` | A `--deny` or `--allow` names something that is neither `warnings` nor a code above. |
| `tpl::lint::conflicting_level` | The same code, or `warnings`, was both denied and allowed. |

## Answers and evaluation

| Code | Meaning |
|---|---|
| `tpl::answers::read` | An answers file could not be read. |
| `tpl::answers::parse` | An answers file is not valid TOML, JSON or YAML. |
| `tpl::answers::shape` | An answers file is not a table of values. |
| `tpl::answers::unknown_key` | A supplied answer names no question — under `--strict-answers`, or always for a `git tpl test` case. Carries a suggestion. |
| `tpl::eval::expression` | An expression failed to evaluate. The location names it — `computed.<name>`, `questions.<name>.default`, or `questions.<name>.default_from`. |
| `tpl::eval::bad_choices` | `choices_from` did not resolve to an array. |
| `tpl::eval::wrong_type` | An answer is not of the declared type. |
| `tpl::eval::invalid_choice` | An answer is not one of the choices. |
| `tpl::eval::legacy_source_offered` | Remove a still-offered legacy source from choices or remove its alias. |
| `tpl::eval::choice_count` | A selection count violates its bounds, or too few choices can satisfy the minimum. |
| `tpl::eval::numeric_bound` | A numeric answer is non-finite or violates an inclusive numeric bound. |
| `tpl::eval::string_length` | A string's Unicode character count violates an inclusive length bound. |
| `tpl::eval::item_count` | A free-form list's item count violates an inclusive bound. |
| `tpl::eval::invalid_list` | A list item is not text, is empty, or violates length/pattern rules; or CLI array syntax is invalid. |
| `tpl::eval::pattern_mismatch` | An answer does not match the question's `pattern`. |
| `tpl::eval::unanswered` | A question has no default and no answer was supplied. Usual cause of a failing `--defaults` run. |
| `tpl::eval::cancelled` | The user interrupted the questionnaire. |
| `tpl::value::type_mismatch` | A value is not the type it was used as. |
| `tpl::value::parse` | A value could not be parsed as its declared type. |

## Data sources

| Code | Meaning |
|---|---|
| `tpl::data::load` | A data source could not be read. |
| `tpl::data::offline` | Unpinned HTTP data was requested offline. Retry online or populate a declared SHA-256 pin online. |
| `tpl::data::offline_miss` | Pinned HTTP content is not cached. Populate the same source and checksum online first. |
| `tpl::data::parse` | A data source is not valid in its declared format. |
| `tpl::data::escapes_root` | A `local` path leaves the project root. |
| `tpl::data::needs_project` | A `local` source was reached without a project during evaluation, such as `render` or `context`. Use a `template` source or a project-aware rendering. Lint checks declarations without loading values. |
| `tpl::data::unknown_setting` | An unknown `kind` or `format`. |
| `tpl::data::invalid_git_source` | A `git` source's `source`, `ref` and `path` do not name a file. Write all three keys, or a `<scheme>://<repo>@<ref>:<path>` source. |
| `tpl::data::untrusted` | A network source — remote or `git` — was not authorised. Pass `--trust`, add the template to `[trust]`, or, in `git tpl test`, set `trust = true` on the case. |
| `tpl::data::undeclared_remote` | A source that reached the network only after interpolation, so it could not be confirmed beforehand. Declare its kind. |
| `tpl::data::cancelled` | The user declined a fetch or a clone. |
| `tpl::data::checksum` | A remote source did not match its `sha256`. |

## Configuration

| Code | Meaning |
|---|---|
| `tpl::config::missing` | No `.config/git.tpl.toml`. The repository has no template attached. |
| `tpl::config::null_answer` | A persisted answer contains null, which TOML cannot represent. Supply a non-null value accepted by the question. |
| `tpl::config::changed` | Configuration changed during rendering; review it and rerun the command. Nothing was published. |
| `tpl::config::parse` | `.config/git.tpl.toml` is not valid TOML. |
| `tpl::config::io` | It could not be read or written. |
| `tpl::config::serialise` | It could not be written back. |
| `tpl::userconfig::io` | `~/.config/git-tpl/config.toml` could not be read. |
| `tpl::userconfig::parse` | It is not valid TOML, or has an unknown key. |
| `tpl::userconfig::shortcut` | A `[shortcuts]` name cannot be used. |
| `tpl::refs::underivable` | A template id could not be derived from the source. Pass `--id`. |
| `tpl::refs::invalid` | An explicit `--id` is not usable in a ref name. |

## Operations

| Code | Meaning |
|---|---|
| `tpl::ops::already_initialised` | A template is already attached. Use `update`, or `init --force` to re-ask. |
| `tpl::ops::invalid_argument` | An argument is not usable — see the message. |
| `tpl::ops::manifest_exists` | `new` found an existing manifest path. Edit it or choose another directory. |
| `tpl::ops::template_name_unavailable` | `new` needs a directory basename. Choose a UTF-8 name, not a root. |
| `tpl::ops::diff_display` | Native Git could not display a diff. Ensure `git` is on PATH and check Git's diff and pager configuration. |
| `tpl::ops::missing_note_file` | `note_file` names nothing at the template revision. The path is relative to the repository root, not the render root. |
| `tpl::ops::note_file_not_utf8` | `note_file` names a binary file. A note is text. |
| `tpl::ops::migration_file_not_utf8` | A migration file discovered under `migrations/` is not valid UTF-8. |
| `tpl::ops::missing_template_revision` | The previous template commit is unavailable from the resolved source, and the current template has migrations. Restore the commit under a fetchable branch or tag in the template repository so `update` can determine which migrations are new. |
| `tpl::ops::missing_migration_message_file` | A migration's `message_file` names nothing at the template revision. |
| `tpl::ops::migration_message_file_not_utf8` | A migration's `message_file` names a binary file. |
| `tpl::ops::no_rendered_ref` | `refs/tpl/<id>` is absent. In a fresh clone, [restore the original ref](../commands/fetch.md#restoring-an-absent-local-ref) before updating; fetching alone does not adopt it. |
| `tpl::ops::no_such_directory` | `init`'s destination does not exist. Create it, or pass `--create` to create it and the repository. |
| `tpl::ops::no_such_path` | The path is not in the rendering. |
| `tpl::ops::once_missing` | A captured path is absent from its rendered tree. Restore intact rendered history or fetch a valid ref before updating. |
| `tpl::ops::once_move` | A migration move touches an initialized one-shot path. Remove that move; captured paths keep their original identity. |
| `tpl::ops::write_failed` | Generated output could not be written — see the reason. |
| `tpl::ops::stdout_failed` | Raw output could not be written or flushed. Check the destination or receiving process. |

## Backport

Raised by [`git tpl backport`](../commands/backport.md).
Every one of these is a refusal, never a wrong patch, and every one names editing the template by hand as the
fallback — which is the status quo, so a refusal never leaves you worse off than not having run the command.
The reasoning is [ADR-020](../architecture/adr/020-backport-is-a-patch.md).

| Code | Meaning |
|---|---|
| `tpl::backport::substituted_region` | A change lands on a line the template renders rather than copies, and its provenance is not exact enough to reverse — or the reversal was declined. The expected refusal. See [Changing a line that holds a placeholder](../commands/backport.md#changing-a-line-that-holds-a-placeholder). |
| `tpl::backport::round_trip` | The patched template source did not render back to your file, so sending it would change what the template produces for everyone. |
| `tpl::backport::binary` | A changed file is binary, and a text patch cannot carry it. |
| `tpl::backport::stale_rendering` | The recorded answers no longer reproduce `refs/tpl/<id>`, so every line of the patch would be measured against the wrong file. Run `update` first. |
| `tpl::backport::unknown_path` | A named path is neither produced by the template nor present in the project. |
| `tpl::backport::one_shot` | Modified output is an initialized one-shot file. Exclude it, or edit the template directly to change placeholders for new projects. |
| `tpl::backport::non_leaf` | Reserved legacy identifier for unsupported non-leaf ownership. |
| `tpl::backport::history` | Historical ownership is unproven or inconsistent. Restore recorded sources or edit upstream. |
| `tpl::backport::multiple_owners` | Several owners need separate mailboxes. Use `--output-dir DIR` or `--json`. |
| `tpl::backport::source_conflict` | Instances propose different edits to one source. Select consistent changes. |
| `tpl::backport::shared_source` | A source edit would alter an unselected instance. Select its corresponding change too. |
| `tpl::backport::symlink` | A changed path is a symlink on one side. Edit the link in the owning template directly or exclude it. |
| `tpl::backport::output_write` | Output could not be published. Check permissions and use a new `--output-dir`. |
| `tpl::backport::hunk_refused` | One of the hunks selected with `-p` or `--hunk` cannot be backported. The refusal underneath keeps its own code and its own advice; this names the hunk. Run again and leave that hunk out. See [Choosing hunks](../commands/backport.md#choosing-hunks). |
| `tpl::backport::cancelled` | The hunk picker was cancelled. No patch was produced and nothing was written. |
| `tpl::backport::not_interactive` | `-p` was asked for under `--json`, in a pipe, or with `tpl.interactive false` — where the hunks cannot be shown. Use `--list-hunks` and `--hunk` to choose hunks without a prompt, or limit the backport with pathspecs or `--exclude`. |
| `tpl::backport::unknown_hunk` | A `--hunk` is malformed, or names no hunk of the current change — usually because the file changed since `--list-hunks`. List the hunks again. See [Naming hunks in advance](../commands/backport.md#naming-hunks-in-advance). |

## Migrations

Raised while `update` discovers or applies a migration file under `migrations/`.
The reasoning is [ADR-024](../architecture/adr/024-template-migrations.md).

| Code | Meaning |
|---|---|
| `tpl::migration::parse` | A migration file is not valid TOML, or does not match the schema. |
| `tpl::migration::conflicting_message` | A migration sets both `message` and `message_file`. Keep one. |
| `tpl::migration::invalid_move` | A move's `from` and `to` are the same, or either is empty. |
| `tpl::migration::duplicate_target` | Two moves in the same migration file target the same `to`. |
| `tpl::migration::move_source_missing` | A move's `from` does not exist in the previously rendered tree. |
| `tpl::migration::move_target_exists` | A move's `to` collides with a path already in the previously rendered tree. |

## Template tests

Raised by [`git tpl test`](../commands/test.md) when the *run* cannot proceed.
A case that simply fails its expectations is not one of these: it arrives in the report's `cases[].failures`
array, and the command exits `1`.

The area is `testing` rather than `test`, which is reserved for the diagnostic fixtures in `src/report.rs`.

| Code | Meaning |
|---|---|
| `tpl::testing::no_tests` | The tests directory does not exist at the resolved revision, or holds no case files. |
| `tpl::testing::no_such_case` | A named case does not exist. Carries a suggestion and the available names. |
| `tpl::testing::case_parse` | A case file is not valid TOML, JSON or YAML. |
| `tpl::testing::case_shape` | A case file parses but is not a coherent case — an unknown key, a wrong type, contradictory expectations, or two files claiming one case name. |
| `tpl::testing::remote_not_supported` | `test` was pointed at a remote source; it only reads a local working tree, with or without `--ref`. |
| `tpl::testing::snapshot_read` | A snapshot manifest is invalid, or its path inventory disagrees with `files/`. |
| `tpl::testing::snapshot_write` | A snapshot could not be written to the working tree. |
| `tpl::testing::sandbox_failed` | A case's temporary sandbox, for `[commands]` or an isolated `git` (ADR-033), could not be created. |
| `tpl::testing::sandbox_write` | The rendering could not be materialised into a case's sandbox. |
| `tpl::testing::malformed_shard` | `--shard` was not `INDEX/TOTAL`, both 1-based, `INDEX <= TOTAL` (ADR-036). |
| `tpl::testing::empty_shard` | `--shard` assigned no selected cases to this shard; reduce `TOTAL` or review the selected cases and timings. |
| `tpl::testing::durations_read` | The recorded durations file is unreadable, or contradicts itself. |
| `tpl::testing::durations_write` | The durations file could not be written to the working tree. |

## Git

| Code | Meaning |
|---|---|
| `tpl::git::not_a_repository` | The command needs a repository and there is none. |
| `tpl::git::open_repository` | A repository exists but cannot be opened, for example because of its format or ownership. |
| `tpl::git::object_format` | A source changed between SHA-1 and SHA-256. Run `git tpl cache clear SOURCE` and retry. |
| `tpl::git::no_merge` | No merge is active; inspect `git status`. Local changes are preserved. |
| `tpl::git::abort_failed` | Native Git could not abort; inspect its captured reason and preserve edits before retrying. |
| `tpl::git::merge_failed` | Native integration failed; inspect Git's reason and status, then finish or abort any active merge. |
| `tpl::git::no_such_revision` | The requested revision is absent, or an inheritance object pin is ambiguous or noncommit. |
| `tpl::git::auth` | Authentication failed. |
| `tpl::git::network` | The remote could not be reached. The help text carries libgit2's own reason. |
| `tpl::git::push_rejected` | The server refused the ref update. Resolve its reported hook or policy rejection, then retry `git tpl push`. |
| `tpl::git::clone` | The remote answered, but the clone could not be written — usually no space or no permission on the temporary directory. |
| `tpl::git::remote_exists` | A remote of that name already exists. git-tpl never repoints one. |
| `tpl::git::stale_ref` | The rendered ref changed concurrently; inspect expected/actual tips and retry. No config is saved. |
| `tpl::git::dirty_worktree` | The operation merges, and the worktree has uncommitted changes. |
| `tpl::git::dirty_index` | Attachment or integration would include staged user changes; commit or unstage them. |
| `tpl::git::repository_busy` | Another Git/template operation is active; wait, finish or abort it before retrying. |
| `tpl::git::diverged` | The remote template ref has diverged. Nothing is force-pushed. |
| `tpl::git::jj_not_colocated` | The path is a Jujutsu workspace without a colocated `.git`. |
| `tpl::git::no_identity` | Git has no `user.name` or `user.email` configured. |
| `tpl::git::backend` | Anything else libgit2 reported. |
