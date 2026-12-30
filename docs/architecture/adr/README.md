# Architecture decisions

Short records of decisions that are hard to reverse, where there was a real alternative, or where the reasoning
would otherwise be lost.

They are referenced by number from code comments, hooks, workflows and the rest of the documentation.
A decision that changes gets a new ADR that supersedes the old one; the old one stays, because the reasoning still
explains the code that existed.

| # | Decision |
|---|---|
| [001](001-rendered-ref-model.md) | The rendered state of a template is a Git ref |
| [002](002-no-custom-reconciliation.md) | No custom merge or reconciliation |
| [003](003-minijinja-only.md) | MiniJinja is the only template engine |
| [004](004-single-crate.md) | A single crate, not a workspace |
| [005](005-append-only-refs.md) | Template refs are append-only |
| [006](006-no-runtime-context.md) | No runtime values in the template context |
| [007](007-static-dependency-graph.md) | Question order is derived from a static dependency graph |
| [008](008-provenance-in-trailers.md) | Provenance lives in commit trailers, not in the tree |
| [009](009-init-merges-unrelated-histories.md) | `init` merges the template commit into the branch |
| [010](010-config-location.md) | Project configuration lives at `.config/git.tpl.toml` |
| [011](011-git-backend-isolation.md) | `git2` is confined to one module, enforced by a hook |
| [012](012-template-loader.md) | Partials are `.jinja` files outside the render root |
| [013](013-user-configuration.md) | User preferences live in `~/.config/git-tpl/config.toml` |
| [014](014-strict-undefined.md) | An undefined name in a rendered file may be an error |
| [015](015-machine-readable-output.md) | `--json` carries a stable diagnostic code on every failure |
| [016](016-template-tests-are-data.md) | Template tests are declarative cases in the template repository; test commands came later, in ADR-027 |
| [017](017-ignore-evaluation.md) | `.gitignore` is evaluated by us, not by libgit2 |
| [018](018-seed-context.md) | A prompt seed may be derived from the repository, through a closed context |
| [019](019-templates-address-never-act.md) | A template may address the user and declare Git remotes; it never runs anything |
| [020](020-backport-is-a-patch.md) | `backport` emits a patch, and proves it by re-rendering |
| [021](021-attachment-in-the-merge-commit.md) | The attachment rides in the merge commit, so `init` adds one commit |
| [022](022-backport-unsubstitutes.md) | Un-substitution is proved per line, and confirmed by a human |
| [023](023-hunk-selection-precedes-the-proof.md) | Hunk selection precedes the proof, and is taken on your own edits |
| [024](024-template-migrations.md) | A migration is a file, discovered by diffing the template's own history |
| [025](025-default-when-skipped.md) | A question may keep its default when skipped |
| [026](026-transparent-path-segments.md) | A rendered path piece may be `.` or fan out across `/`; only `..` and a backslash are rejected |
| [027](027-test-case-commands.md) | A test case may declare commands, run by the harness alone |
| [028](028-test-case-trust.md) | A test case declares its own trust in remote data sources |
| [029](029-test-case-answers-are-strict.md) | A test case's `[answers]` is always validated strictly |
| [030](030-test-never-resolves-a-remote-template.md) | `test` never resolves a remote template, dirty by default |
| [031](031-non-git-front-ends-are-incidental.md) | A Git front-end works by riding ADR-001 and ADR-011, not by being supported |
| [032](032-write-only-writes.md) | `--write` only writes; it does not run a case's `[commands]` or `expect` |
| [033](033-test-case-git-sandbox.md) | A test case may ask for an isolated Git sandbox |
| [034](034-template-inheritance.md) | A template may extend one parent, pinned, merged by name; corrected to resolve actual pin objects |
| [035](035-github-actions-progress-reporter.md) | `test` reports progress as GitHub Actions workflow commands, auto-detected |
| [036](036-shard-and-record-durations.md) | `--shard` and `--record-durations` balance a test suite across a CI matrix |
| [037](037-non-interactive-hunk-selection.md) | `backport` hunks can be listed and named in advance, so a script can select without a prompt |
| [038](038-compose-pinned-sibling-templates.md) | Sibling templates render independent module trees in one deterministic, append-only project ref |
| [039](039-native-diff-presentation.md) | Native Git owns patch and diffstat presentation, including the configured pager |
| [040](040-native-merge-abort.md) | Native Git owns explicit merge abort recovery |
| [041](041-typed-supplied-answers.md) | Supplied answers preserve typed versus CLI origins |
| [042](042-explicit-lint-syntax.md) | Lint compiles effective inherited output and every retained partial declaration |
| [043](043-project-relative-sources.md) | Configured local sources are rooted at the project, independently of ref identity |
| [044](044-symlink-artifacts.md) | Rendered artifacts and snapshot manifests preserve symbolic-link modes and opaque targets |
| [045](045-source-object-cache.md) | Git source objects persist locally while symbolic refs resolve freshly |
| [046](046-declarative-migration-tests.md) | Migration cases assert a real updated and merged project |
| [047](047-demand-driven-data.md) | Actual expression access controls data acquisition and computed resolution |
| [048](048-context-assertions.md) | Template tests assert resolved context with first-class null values |
| [049](049-toml-snapshot-manifests.md) | Snapshot manifests record paths and modes in TOML without content checksums or sizes |
| [050](050-template-switch-and-explicit-merge.md) | Template switches retain history; merging is an explicit second phase |
| [051](051-checksum-http-cache.md) | Checksum-pinned HTTP bodies persist by content identity and remain verified offline |
| [052](052-native-explicit-merge.md) | Native Git owns explicit integration, including configured merge drivers |
| [053](053-one-shot-rendered-files.md) | One-shot files retain initialized entries in rendered history |
| [054](054-owner-routed-backports.md) | Backport routes separate mailboxes to historical source owners |
| [055](055-recorded-string-list-conversion.md) | Update migrates saved comma-separated strings for array questions |
| [056](056-utc-datetime-prompt-seeds.md) | UTC datetime values may seed an interactive prompt |
| [057](057-os-user-prompt-seeds.md) | The OS login name may seed an interactive prompt |
| [058](058-reviewed-template-conveniences.md) | Selected template conveniences are admitted by review |
| [059](059-interactive-choice-search.md) | Choice search is a presentation hint, with typeahead by default and opt-in fuzzy matching |
| [060](060-legacy-choice-values.md) | Migrate recorded choice values through direct, question-level legacy maps |
| [061](061-recorded-scalar-conversion.md) | Migrate recorded answers between scalar types and strings |
| [062](062-object-formats.md) | Template and project repositories may use SHA-1 or SHA-256 |
| [063](063-minijinja-3.md) | MiniJinja 3 changes what expressions render |
| [064](064-no-automatic-escaping.md) | Values are never escaped automatically |
