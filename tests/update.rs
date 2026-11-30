//! `git tpl update` — re-rendering and advancing the ref.
//!
//! Update isolates HEAD, the index and rendered worktree files; semantic answer/lock changes alone may edit config.

mod common;

use common::{World, file_url, tpl, tpl_colored};

#[test]
fn legacy_choices_are_saved_once_with_changed_and_identical_renderings() {
    for kind in ["choice", "multi_choice", "string"] {
        for changes_output in [false, true] {
            let initial = match kind {
                "choice" => "type = 'choice'\nchoices = ['old']\ndefault = 'old'",
                "multi_choice" => {
                    "type = 'multi_choice'\nchoices = ['old', 'older']\ndefault = ['older', 'old', 'older']"
                }
                _ => "type = 'string'\ndefault = 'older, old, older'",
            };
            let world = World::with_template(
                &format!("name = 'legacy'\n[questions.input]\n{initial}\n"),
                &[(
                    "out.jinja",
                    if changes_output {
                        "{{ input }}"
                    } else {
                        "constant"
                    },
                )],
            );
            world.init(&[]).success();
            let target_kind = if kind == "choice" {
                "choice"
            } else {
                "multi_choice"
            };
            world.template.repo.write("template.toml", &format!(
                "name = 'legacy'\n[questions.input]\ntype = '{target_kind}'\nchoices = ['current']\nlegacy = {{ old = 'current', older = 'current' }}\n[questions.dependent]\ntype = 'string'\ndefault = 'selected: {{{{ input }}}}'\n"
            )).commit_all("rename choice values");
            let before = world.project.working_state();
            let tip = world.project.rev_parse(&world.ref_name());
            let preview = tpl(
                &world.project,
                &["--json", "update", "--defaults", "--dry-run"],
            )
            .success()
            .json();
            assert_eq!(preview["answersChanged"], true);
            assert_eq!(world.project.working_state(), before);
            assert_eq!(world.project.rev_parse(&world.ref_name()), tip);

            let result = tpl(&world.project, &["--json", "update", "--defaults"])
                .success()
                .json();
            assert_eq!(result["answersChanged"], true);
            assert_eq!(
                result["result"],
                if changes_output {
                    "updated"
                } else {
                    "upToDate"
                }
            );
            let expected = if kind == "choice" {
                tpl::Value::String("current".into())
            } else {
                tpl::Value::Array(vec![tpl::Value::String("current".into()); 3])
            };
            let config = tpl::config::Config::load(&world.project.path).unwrap();
            assert_eq!(config.answers["input"], expected);
            let rendered = if kind == "choice" {
                "current"
            } else {
                "[\"current\", \"current\", \"current\"]"
            };
            assert_eq!(
                config.answers["dependent"],
                tpl::Value::String(format!("selected: {rendered}"))
            );
            let after = world.project.working_state();
            assert_eq!(before.head, after.head);
            assert_eq!(before.index, after.index);
            assert_eq!(world.project.status(), "M .config/git.tpl.toml");
            if changes_output {
                assert_eq!(
                    world
                        .project
                        .git(&["show", &format!("{}:out", world.ref_name())]),
                    rendered
                );
                assert_eq!(
                    world.project.rev_parse(&format!("{}^", world.ref_name())),
                    tip
                );
            } else {
                assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
            }
            let saved = world.project.read(".config/git.tpl.toml");
            let tip = world.project.rev_parse(&world.ref_name());
            let again = tpl(&world.project, &["--json", "update", "--defaults"])
                .success()
                .json();
            assert_eq!(again["answersChanged"], false);
            assert_eq!(again["result"], "upToDate");
            assert_eq!(world.project.read(".config/git.tpl.toml"), saved);
            assert_eq!(world.project.working_state(), after);
            assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
        }
    }
}

#[test]
fn dynamic_legacy_choices_validate_only_selected_targets_but_reject_offered_sources() {
    for (catalogue, mapping, code) in [
        (
            "['current']",
            "{ old = 'current', unused = 'filtered' }",
            None,
        ),
        (
            "['other']",
            "{ old = 'current' }",
            Some("tpl::eval::invalid_choice"),
        ),
        (
            "['old', 'current']",
            "{ old = 'current' }",
            Some("tpl::eval::legacy_source_offered"),
        ),
        ("[]", "{ old = 'current' }", None),
    ] {
        let world = World::with_template(
            "name = 'legacy'\n[questions.input]\ntype = 'choice'\nchoices = ['old']\ndefault = 'old'",
            &[("out", "constant")],
        );
        world.init(&[]).success();
        world.template.repo.write("template.toml", &format!(
            "name = 'legacy'\n[computed]\navailable = \"{{{{ {catalogue} }}}}\"\n[questions.input]\ntype = 'choice'\nchoices_from = 'available'\nlegacy = {mapping}\n"
        )).commit_all("replace dynamic catalogue");
        let before = world.project.working_state();
        let tip = world.project.rev_parse(&world.ref_name());
        let result = tpl(&world.project, &["--json", "update", "--defaults"]);
        if let Some(code) = code {
            assert_eq!(result.failure().error_code(), code);
            assert_eq!(world.project.working_state(), before);
            assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
        } else {
            result.success();
            let config = tpl::config::Config::load(&world.project.path).unwrap();
            if catalogue == "[]" {
                assert!(!config.answers.contains_key("input"));
            } else {
                assert_eq!(
                    config.answers["input"],
                    tpl::Value::String("current".into())
                );
            }
        }
    }
}

#[test]
fn legacy_migration_does_not_hide_invalid_explicit_answers_or_selection_counts() {
    for (extra_schema, extra_args, code) in [
        (
            "",
            vec!["--answer", "input=old"],
            "tpl::eval::invalid_choice",
        ),
        ("min_choices = 2", vec![], "tpl::eval::choice_count"),
    ] {
        let world = World::with_template(
            "name = 'legacy'\n[questions.input]\ntype = 'multi_choice'\nchoices = ['old', 'older']\ndefault = ['old', 'older']",
            &[("out", "constant")],
        );
        world.init(&[]).success();
        world.template.repo.write("template.toml", &format!(
            "name = 'legacy'\n[questions.input]\ntype = 'multi_choice'\nchoices = ['current', 'other']\nlegacy = {{ old = 'current', older = 'current' }}\n{extra_schema}\n"
        )).commit_all("collapse old choices");
        let before = world.project.working_state();
        let tip = world.project.rev_parse(&world.ref_name());
        let mut args = vec!["--json", "update", "--defaults"];
        args.extend(extra_args);
        assert_eq!(tpl(&world.project, &args).failure().error_code(), code);
        assert_eq!(world.project.working_state(), before);
        assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
        tpl(
            &world.project,
            &["update", "--defaults", "--answer", "input=current,other"],
        )
        .success();
    }
}

#[test]
fn legacy_choice_answer_files_remain_strict_and_current_overrides_win() {
    for kind in ["choice", "multi_choice"] {
        let old = if kind == "choice" { "'old'" } else { "['old']" };
        let current = if kind == "choice" {
            "'other'"
        } else {
            "['other']"
        };
        let world = World::with_template(
            &format!(
                "name = 'legacy'\n[questions.input]\ntype = '{kind}'\nchoices = ['old']\ndefault = {old}"
            ),
            &[("out", "constant")],
        );
        world.init(&[]).success();
        world.template.repo.write("template.toml", &format!(
            "name = 'legacy'\n[questions.input]\ntype = '{kind}'\nchoices = ['current', 'other']\nlegacy = {{ old = 'current' }}"
        )).commit_all("rename choice");
        world
            .project
            .write("answers.toml", &format!("input = {old}"));
        let before = world.project.working_state();
        let tip = world.project.rev_parse(&world.ref_name());
        assert_eq!(
            tpl(
                &world.project,
                &[
                    "--json",
                    "update",
                    "--defaults",
                    "--answers-from",
                    "answers.toml"
                ]
            )
            .failure()
            .error_code(),
            "tpl::eval::invalid_choice"
        );
        assert_eq!(world.project.working_state(), before);
        assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
        world
            .project
            .write("answers.toml", &format!("input = {current}"));
        tpl(
            &world.project,
            &["update", "--defaults", "--answers-from", "answers.toml"],
        )
        .success();
        let config = tpl::config::Config::load(&world.project.path).unwrap();
        let expected = tpl::Value::String("other".into());
        assert_eq!(
            config.answers["input"],
            if kind == "choice" {
                expected
            } else {
                tpl::Value::Array(vec![expected])
            }
        );
    }
}

#[test]
fn saved_scalars_migrate_on_changed_and_identical_renderings() {
    for (old_kind, default, new_kind, expected) in [
        ("integer", "42", "string", tpl::Value::String("42".into())),
        ("float", "1.5", "string", tpl::Value::String("1.5".into())),
        (
            "boolean",
            "false",
            "string",
            tpl::Value::String("false".into()),
        ),
        ("string", "'42'", "integer", tpl::Value::Integer(42)),
        ("string", "'1.5'", "float", tpl::Value::Float(1.5)),
        ("string", "'false'", "boolean", tpl::Value::Bool(false)),
    ] {
        for changes_output in [false, true] {
            let world = World::with_template(
                &format!(
                    "name = 'scalar'\n[questions.input]\ntype = '{old_kind}'\ndefault = {default}\n"
                ),
                &[(
                    "out.jinja",
                    if changes_output {
                        "{{ input is string }}\n"
                    } else {
                        "constant\n"
                    },
                )],
            );
            world.init(&[]).success();
            world.template.repo.write(
                "template.toml",
                &format!("name = 'scalar'\n[questions.input]\ntype = '{new_kind}'\n[questions.textual]\ntype = 'boolean'\ndefault = '{{{{ input is string }}}}'\n"),
            ).commit_all("change scalar question type");
            let before = world.project.working_state();
            let tip = world.project.rev_parse(&world.ref_name());
            let preview = tpl(
                &world.project,
                &["--json", "update", "--defaults", "--dry-run"],
            )
            .success()
            .json();
            assert_eq!(preview["answersChanged"], true);
            assert_eq!(world.project.working_state(), before);
            assert_eq!(world.project.rev_parse(&world.ref_name()), tip);

            let result = tpl(&world.project, &["--json", "update", "--defaults"])
                .success()
                .json();
            assert_eq!(result["answersChanged"], true);
            assert_eq!(
                result["result"],
                if changes_output {
                    "updated"
                } else {
                    "upToDate"
                }
            );
            let config = tpl::config::Config::load(&world.project.path).unwrap();
            assert_eq!(config.answers["input"], expected);
            // Dependent defaults must see the migrated value, not its obsolete type.
            assert_eq!(
                config.answers["textual"],
                tpl::Value::Bool(new_kind == "string")
            );
            let after = world.project.working_state();
            assert_eq!(before.head, after.head);
            assert_eq!(before.index, after.index);
            assert_eq!(world.project.status(), "M .config/git.tpl.toml");
            if changes_output {
                assert_eq!(
                    world.project.rev_parse(&format!("{}^", world.ref_name())),
                    tip
                );
                assert_eq!(
                    world
                        .project
                        .git(&["show", &format!("{}:out", world.ref_name())]),
                    if new_kind == "string" {
                        "True"
                    } else {
                        "False"
                    }
                );
            } else {
                assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
            }
            let saved = world.project.read(".config/git.tpl.toml");
            let tip = world.project.rev_parse(&world.ref_name());
            let again = tpl(&world.project, &["--json", "update", "--defaults"])
                .success()
                .json();
            assert_eq!(again["answersChanged"], false);
            assert_eq!(again["result"], "upToDate");
            assert_eq!(world.project.read(".config/git.tpl.toml"), saved);
            assert_eq!(world.project.working_state(), after);
            assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
        }
    }
}

#[test]
fn invalid_migrated_scalars_preserve_all_project_state() {
    for (old_kind, default, schema, code) in [
        ("string", "'nope'", "type = 'integer'", "wrong_type"),
        (
            "string",
            "'9223372036854775808'",
            "type = 'integer'",
            "wrong_type",
        ),
        ("string", "'maybe'", "type = 'boolean'", "wrong_type"),
        (
            "string",
            "'42'",
            "type = 'integer'\nmax = 10",
            "numeric_bound",
        ),
        ("string", "'NaN'", "type = 'float'", "numeric_bound"),
        ("string", "'inf'", "type = 'float'", "numeric_bound"),
        ("string", "'1e999'", "type = 'float'", "numeric_bound"),
        (
            "integer",
            "42",
            "type = 'string'\nmax_length = 1",
            "string_length",
        ),
        (
            "boolean",
            "true",
            "type = 'string'\npattern = '^false$'",
            "pattern_mismatch",
        ),
    ] {
        let world = World::with_template(
            &format!(
                "name = 'scalar'\n[questions.input]\ntype = '{old_kind}'\ndefault = {default}\n"
            ),
            &[("out.jinja", "{{ input }}")],
        );
        world.init(&[]).success();
        world
            .template
            .repo
            .write(
                "template.toml",
                &format!("name = 'scalar'\n[questions.input]\n{schema}\n"),
            )
            .commit_all("change scalar question constraints");
        let before = world.project.working_state();
        let tip = world.project.rev_parse(&world.ref_name());
        assert_eq!(
            tpl(&world.project, &["--json", "update", "--defaults"])
                .failure()
                .error_code(),
            format!("tpl::eval::{code}")
        );
        assert_eq!(world.project.working_state(), before);
        assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
    }
}

#[test]
fn saved_comma_separated_answers_migrate_on_changed_and_identical_renderings() {
    for kind in ["list", "multi_choice"] {
        for changes_output in [false, true] {
            let world = World::with_template(
                "name = 'legacy'\n[questions.input]\ntype = 'string'\ndefault = ' b, ,a,b, '\n",
                &[(
                    "out.jinja",
                    if changes_output {
                        "{{ input }}\n"
                    } else {
                        "constant\n"
                    },
                )],
            );
            world.init(&[]).success();
            world
                .template
                .repo
                .write(
                    "template.toml",
                    &format!(
                        "name = 'legacy'\n[questions.input]\ntype = '{kind}'\n{}",
                        if kind == "multi_choice" {
                            "choices = ['a', 'b']\n"
                        } else {
                            ""
                        }
                    ),
                )
                .commit_all("replace string question with array");
            let before = world.project.working_state();
            let tip = world.project.rev_parse(&world.ref_name());
            let preview = tpl(
                &world.project,
                &["--json", "update", "--defaults", "--dry-run"],
            )
            .success()
            .json();
            assert_eq!(preview["answersChanged"], true);
            assert_eq!(world.project.working_state(), before);
            assert_eq!(world.project.rev_parse(&world.ref_name()), tip);

            let result = tpl(&world.project, &["--json", "update", "--defaults"])
                .success()
                .json();
            assert_eq!(result["answersChanged"], true);
            assert_eq!(
                result["result"],
                if changes_output {
                    "updated"
                } else {
                    "upToDate"
                }
            );
            let config = tpl::config::Config::load(&world.project.path).unwrap();
            assert_eq!(
                config.answers["input"],
                tpl::Value::Array(
                    ["b", "a", "b"]
                        .into_iter()
                        .map(|s| tpl::Value::String(s.into()))
                        .collect()
                )
            );
            let after = world.project.working_state();
            assert_eq!(before.head, after.head);
            assert_eq!(before.index, after.index);
            assert_eq!(world.project.status(), "M .config/git.tpl.toml");
            if changes_output {
                assert_eq!(
                    world
                        .project
                        .git(&["show", &format!("{}:out", world.ref_name())]),
                    "[\"b\", \"a\", \"b\"]"
                );
            } else {
                assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
            }
            let saved = world.project.read(".config/git.tpl.toml");
            let tip = world.project.rev_parse(&world.ref_name());
            let again = tpl(&world.project, &["--json", "update", "--defaults"])
                .success()
                .json();
            assert_eq!(again["answersChanged"], false);
            assert_eq!(again["result"], "upToDate");
            assert_eq!(world.project.read(".config/git.tpl.toml"), saved);
            assert_eq!(world.project.working_state(), after);
            assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
        }
    }
}

#[test]
fn invalid_migrated_array_answers_preserve_all_project_state() {
    for (schema, code) in [
        ("type = 'list'\nmax_items = 1\n", "tpl::eval::item_count"),
        (
            "type = 'list'\nitem_pattern = '^a$'\n",
            "tpl::eval::invalid_list",
        ),
        (
            "type = 'multi_choice'\nchoices = ['a', 'b']\nmax_choices = 1\n",
            "tpl::eval::choice_count",
        ),
        (
            "type = 'multi_choice'\nchoices = ['a']\n",
            "tpl::eval::invalid_choice",
        ),
    ] {
        let world = World::with_template(
            "name = 'legacy'\n[questions.input]\ntype = 'string'\ndefault = 'a,b'\n",
            &[("out.jinja", "{{ input }}")],
        );
        world.init(&[]).success();
        world
            .template
            .repo
            .write(
                "template.toml",
                &format!("name = 'legacy'\n[questions.input]\n{schema}"),
            )
            .commit_all("constrain array question");
        let before = world.project.working_state();
        let tip = world.project.rev_parse(&world.ref_name());
        assert_eq!(
            tpl(&world.project, &["--json", "update", "--defaults"])
                .failure()
                .error_code(),
            code
        );
        assert_eq!(world.project.working_state(), before);
        assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
    }
}

#[test]
fn dirty_update_previews_warn_once_about_globally_ignored_template_files() {
    let world = World::new();
    world.init(&[]).success();
    common::global_gitignore(world.project.config_home(), "*.local\n");
    world
        .template
        .repo
        .write("template/secret.local", "hidden\n");
    let before = world.project.working_state();
    let tip = world.project.rev_parse(&world.ref_name());
    for json in [false, true] {
        let mut args = vec!["update", "--dirty", "--dry-run", "--defaults"];
        if json {
            args.push("--json");
        }
        let output = tpl(&world.project, &args).success();
        assert_eq!(
            output.stderr.matches("skipped by .gitignore").count(),
            1,
            "{}",
            output.stderr
        );
        if json {
            assert_eq!(output.json()["dryRun"], true);
        }
        assert_eq!(world.project.working_state(), before);
        assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
    }
}

#[test]
fn unsafe_updated_paths_preserve_the_ref_and_all_project_state() {
    let world = World::new();
    world.init(&[]).success();
    world
        .template
        .repo
        .write("template/{{ '.GiT' }}/config", "unsafe")
        .commit_all("unsafe output");
    let before = world.project.working_state();
    let tip = world.project.rev_parse(&world.ref_name());
    assert_eq!(
        tpl(&world.project, &["--json", "update", "--defaults"])
            .failure()
            .error_code(),
        "tpl::render::escapes_tree"
    );
    assert_eq!(world.project.working_state(), before);
    assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
}

#[test]
fn an_unsupported_engine_preserves_all_project_state_and_the_template_ref() {
    let world = World::new();
    world.init(&[]).success();
    let manifest = world.template.repo.read("template.toml");
    world
        .template
        .repo
        .write(
            "template.toml",
            &format!(
                "minimum_version = '{}'\n{manifest}",
                common::future_version()
            ),
        )
        .commit_all("require a newer engine");
    let before = world.project.working_state();
    let tip = world.project.rev_parse(&world.ref_name());
    assert_eq!(
        tpl(&world.project, &["--json", "update", "--defaults"])
            .failure()
            .error_code(),
        "tpl::resolve::minimum_version"
    );
    assert_eq!(world.project.working_state(), before);
    assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
}

#[test]
fn explicit_merge_integrates_pending_output_and_leaves_answer_edits_unstaged() {
    let world = World::new();
    world.init(&[]).success();
    world.move_template();
    tpl(&world.project, &["update", "--defaults"]).success();
    let json = tpl(
        &world.project,
        &["--json", "update", "--merge", "--defaults"],
    )
    .success()
    .json();
    assert_eq!(json["update"]["result"], "upToDate");
    assert_eq!(json["merge"]["result"], "merged");
    assert!(world.project.exists(".github/workflows/release.yml"));
    let json = tpl(
        &world.project,
        &[
            "--json",
            "update",
            "--merge",
            "--defaults",
            "--answer",
            "project_name=renamed",
        ],
    )
    .success()
    .json();
    assert_eq!(json["update"]["answersChanged"], true);
    assert!(world.project.read("Cargo.toml").contains("renamed"));
    assert_eq!(world.project.git(&["diff", "--cached", "--name-only"]), "");
    assert_eq!(
        world.project.git(&["diff", "--name-only"]),
        ".config/git.tpl.toml"
    );
}

#[test]
fn explicit_merge_refuses_dirty_state_and_preview_before_rendering() {
    let world = World::new();
    world.init(&[]).success();
    world.move_template();
    let tip = world.project.rev_parse(&world.ref_name());
    assert_eq!(
        tpl(&world.project, &["update", "--merge", "--dry-run"])
            .failure()
            .code,
        2
    );
    world.project.write("README.md", "unstaged edit");
    let before = world.project.working_state();
    assert_eq!(
        tpl(
            &world.project,
            &["--json", "update", "--merge", "--defaults"]
        )
        .failure()
        .error_code(),
        "tpl::git::dirty_worktree"
    );
    assert_eq!(world.project.working_state(), before);
    assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
}

#[test]
fn narrowing_selection_bounds_preserves_repository_state_when_recorded_answers_fail() {
    let manifest = "name = 'bounds'\n[questions.pick]\ntype = 'multi_choice'\nchoices = ['a', 'b']\ndefault = ['a', 'b']\n";
    let world = World::with_template(manifest, &[("out.jinja", "{{ pick }}")]);
    world.init(&[]).success();
    world
        .template
        .repo
        .write("template.toml", &format!("{manifest}max_choices = 1\n"))
        .commit_all("narrow selection bounds");
    let before = world.project.working_state();
    let reference = world.project.rev_parse(&world.ref_name());
    assert_eq!(
        tpl(&world.project, &["--json", "update", "--defaults"])
            .failure()
            .error_code(),
        "tpl::eval::choice_count"
    );
    assert_eq!(world.project.working_state(), before);
    assert_eq!(world.project.rev_parse(&world.ref_name()), reference);
}

#[test]
fn concurrent_publication_refuses_stale_created_and_deleted_tips_without_saving_answers() {
    use std::collections::BTreeMap;
    use tpl::eval::{EvalError, Prompter};
    use tpl::git::{GitBackend, GitError, LibGit2, Oid};
    use tpl::ops::{Answering, OpError, Trust};
    use tpl::template::{Choice, Question, Value};
    struct DuringPrompt<F>(F);
    impl<F: FnMut()> Prompter for DuringPrompt<F> {
        fn ask(
            &mut self,
            _: &str,
            _: &Question,
            default: Option<&Value>,
            _: Option<&Value>,
            _: Option<&[Choice]>,
        ) -> Result<Value, EvalError> {
            (self.0)();
            Ok(default.unwrap().clone())
        }
    }
    for action in ["replace", "create", "delete", "init", "identical"] {
        let world = World::new();
        if action != "init" {
            world.init(&[]).success();
        }
        let ref_name = world.ref_name();
        if action == "create" {
            world.project.git(&["update-ref", "-d", &ref_name]);
        }
        if action != "identical" {
            world.move_template();
        }
        world.template.repo.write(
            "template.toml",
            &format!(
                "{}\n[questions.new_answer]\ntype = \"string\"\ndefault = \"new\"\n",
                world.template.repo.read("template.toml")
            ),
        );
        world.template.repo.commit_all("add question");
        let before = world.project.working_state();
        let backend = LibGit2::discover(&world.project.path).unwrap();
        let other = LibGit2::discover(&world.project.path).unwrap();
        let concurrent = Oid::parse(&world.project.rev_parse("HEAD")).unwrap();
        let mut prompter = DuringPrompt(|| {
            if action == "delete" {
                world.project.git(&["update-ref", "-d", &ref_name]);
            } else {
                other
                    .set_ref(&ref_name, concurrent, "concurrent render")
                    .unwrap();
            }
        });
        let result = if action == "init" {
            tpl::ops::init(
                &backend,
                &world.project.path,
                world.template.repo.path.to_str().unwrap(),
                None,
                None,
                BTreeMap::new(),
                false,
                false,
                false,
                false,
                &Default::default(),
                &tpl::git::cache::Access::new(None, false),
                Answering::Interactive(&mut prompter),
                Trust::always(),
            )
            .map(|_| ())
        } else {
            tpl::ops::update(
                &backend,
                &world.project.path,
                None,
                BTreeMap::new(),
                false,
                false,
                &Default::default(),
                &tpl::git::cache::Access::new(None, false),
                Answering::Interactive(&mut prompter),
                Trust::always(),
            )
            .map(|_| ())
        };
        assert!(
            matches!(result, Err(OpError::Git(GitError::StaleRef { .. }))),
            "{action}: {result:?}"
        );
        assert_eq!(world.project.working_state(), before, "{action}");
        assert_eq!(
            backend.resolve_ref(&ref_name).unwrap(),
            if action == "delete" {
                None
            } else {
                Some(concurrent)
            }
        );
    }
}

#[test]
fn configured_source_trust_uses_its_spelling_rather_than_its_absolute_location() {
    let server = common::TestServer::start(vec![("/data.json", 200, "{\"value\": 1}".into())]);
    let world = World::with_template(
        &format!(
            "name = 'local'\n[data.remote]\nsource = '{}'\n",
            server.url("/data.json")
        ),
        &[("out.jinja", "{{ data.remote.value }}\n")],
    );
    world.init(&["--trust"]).success();
    let config = tpl::config::Config::load(&world.project.path).unwrap();
    world.project.user_config(&format!(
        "[trust]\ntemplates = ['{}']\n",
        config.template.source
    ));
    tpl(&world.project, &["update", "--defaults"]).success();
    tpl(&world.project, &["backport"]).success();
}

#[test]
fn configuration_edited_during_prompting_is_preserved_without_publishing_a_rendering() {
    use tpl::eval::{EvalError, Prompter};
    use tpl::git::LibGit2;
    use tpl::ops::{Answering, OpError, Trust};
    use tpl::template::{Choice, Question, Value};
    struct EditDuringPrompt<'a>(&'a std::path::Path);
    impl Prompter for EditDuringPrompt<'_> {
        fn ask(
            &mut self,
            _: &str,
            _: &Question,
            default: Option<&Value>,
            _: Option<&Value>,
            _: Option<&[Choice]>,
        ) -> Result<Value, EvalError> {
            let mut config = tpl::config::Config::load(self.0).unwrap();
            config
                .answers
                .insert("project_name".into(), Value::String("hand-edited".into()));
            config.save(self.0).unwrap();
            Ok(default.unwrap().clone())
        }
    }
    let world = World::new();
    world.init(&[]).success();
    world.template.repo.write(
        "template.toml",
        &format!(
            "{}\n[questions.new_answer]\ntype = 'string'\ndefault = 'new'\n",
            world.template.repo.read("template.toml")
        ),
    );
    world.template.repo.commit_all("add question");
    let before = world.project.working_state();
    let tip = world.project.rev_parse(&world.ref_name());
    let backend = LibGit2::discover(&world.project.path).unwrap();
    let mut prompter = EditDuringPrompt(&world.project.path);
    let result = tpl::ops::update(
        &backend,
        &world.project.path,
        None,
        Default::default(),
        false,
        false,
        &Default::default(),
        &tpl::git::cache::Access::new(None, false),
        Answering::Interactive(&mut prompter),
        Trust::always(),
    );
    assert!(matches!(
        result,
        Err(OpError::Config(tpl::config::ConfigError::Changed { .. }))
    ));
    let after = world.project.working_state();
    assert_eq!(before.head, after.head);
    assert_eq!(before.index, after.index);
    assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
    let config = tpl::config::Config::load(&world.project.path).unwrap();
    assert_eq!(
        config.answers["project_name"],
        Value::String("hand-edited".into())
    );
    assert!(!config.answers.contains_key("new_answer"));
}

#[test]
fn rebasing_a_local_source_preserves_absolute_path_trust() {
    let server = common::TestServer::start(vec![("/data.json", 200, "{\"value\": 1}".into())]);
    let world = World::with_template(
        &format!(
            "name = 'local'\n[data.remote]\nsource = '{}'\n",
            server.url("/data.json")
        ),
        &[("out.jinja", "{{ data.remote.value }}\n")],
    );
    world.project.user_config(&format!(
        "[trust]\ntemplates = ['{}']\n",
        world.template.repo.path.display()
    ));
    world.init(&[]).success();
    let config = tpl::config::Config::load(&world.project.path).unwrap();
    assert!(!std::path::Path::new(&config.template.source).is_absolute());
    tpl(&world.project, &["update", "--defaults"]).success();
    tpl(&world.project, &["update", "--defaults", "--dry-run"]).success();
    tpl(&world.project, &["backport"]).success();
}

#[test]
fn a_recorded_copyright_year_replays_without_acquiring_a_datetime_seed() {
    let world = World::with_template(
        "name = 'copyright'\n[questions.year]\ntype = 'string'\ndefault_from = '{{ now.year }}'\n",
        &[("COPYRIGHT.jinja", "Copyright {{ year }}\n")],
    );
    world.init(&["--answer", "year=1999"]).success();
    let config = world.project.read(".config/git.tpl.toml");
    let tip = world.project.git(&["rev-parse", &world.ref_name()]);
    // There is no ordinary default: only the recorded answer can satisfy a
    // non-interactive update, regardless of the machine's current year.
    let before = world.project.working_state();
    let result = tpl(&world.project, &["--json", "update", "--defaults"])
        .success()
        .json();
    assert_eq!(result["result"], "upToDate");
    assert_eq!(world.project.read("COPYRIGHT"), "Copyright 1999\n");
    assert_eq!(world.project.read(".config/git.tpl.toml"), config);
    assert_eq!(world.project.git(&["rev-parse", &world.ref_name()]), tip);
    assert_eq!(world.project.working_state(), before);
}

#[rstest::rstest]
#[case(false, false)]
#[case(false, true)]
#[case(true, false)]
#[case(true, true)]
fn updates_preserve_legacy_and_custom_schema_directives_without_semantic_configuration_changes(
    #[case] changes_output: bool,
    #[case] custom_directive: bool,
) {
    let world = World::new();
    world.init(&[]).success();
    let config_path = ".config/git.tpl.toml";
    let legacy = world
        .project
        .read(config_path)
        .lines()
        .filter(|line| !line.starts_with("#:schema "))
        .collect::<Vec<_>>()
        .join("\n");
    let custom = format!(
        "# A hand-written annotation that must survive.\n{}\n# Keep this trailing comment too.\n",
        legacy.replace("[answers]", "[answers] # custom formatting")
    );
    let custom = if custom_directive {
        format!("#:schema ./custom.schema.json\n{custom}")
    } else {
        custom
    };
    world.project.write(config_path, &custom);
    world.project.commit_all("annotate project configuration");
    if changes_output {
        world.move_template();
    }
    let before = world.project.working_state();
    let result = tpl(&world.project, &["--json", "update", "--defaults"])
        .success()
        .json();
    assert_eq!(
        result["result"],
        if changes_output {
            "updated"
        } else {
            "upToDate"
        }
    );
    assert_eq!(result["answersChanged"], false);
    assert_eq!(world.project.read(config_path), custom);
    assert_eq!(world.project.working_state(), before);
}

#[test]
fn answer_overrides_are_saved_on_changed_and_identical_renderings() {
    for changes_output in [false, true] {
        let world = World::with_template(
            "name = 'answers'\n[questions.choice]\ntype = 'string'\ndefault = 'old'\n",
            &[(
                "value.txt.jinja",
                if changes_output {
                    "{{ choice }}\n"
                } else {
                    "constant\n"
                },
            )],
        );
        world.init(&[]).success();
        let before = world.project.working_state();
        let result = tpl(
            &world.project,
            &["--json", "update", "--defaults", "--answer", "choice=new"],
        )
        .success()
        .json();
        assert_eq!(result["answersChanged"], true);
        assert_eq!(
            result["result"],
            if changes_output {
                "updated"
            } else {
                "upToDate"
            }
        );
        let config = tpl::config::Config::load(&world.project.path).unwrap();
        assert_eq!(
            config.answers["choice"],
            tpl::template::Value::String("new".into())
        );
        let after = world.project.working_state();
        assert_eq!(before.head, after.head);
        assert_eq!(before.index, after.index);
        assert_eq!(world.project.status(), "M .config/git.tpl.toml");
    }
}

/// The single most important test in the suite.
#[test]
fn update_does_not_touch_head_the_index_or_the_worktree() {
    let world = World::new();
    world.init(&[]).success();
    world.move_template();

    let before = world.project.working_state();

    tpl(&world.project, &["update", "--defaults"]).success();

    let after = world.project.working_state();
    assert_eq!(before.head, after.head, "HEAD moved");
    assert_eq!(before.index, after.index, "the index changed");
    assert_eq!(before.worktree, after.worktree, "the worktree changed");
    assert_eq!(world.project.status(), "", "the worktree is not clean");
}

#[test]
fn update_advances_the_rendered_ref() {
    let world = World::new();
    world.init(&[]).success();
    let first = world.project.rev_parse(&world.ref_name());

    world.move_template();
    tpl(&world.project, &["update", "--defaults"]).success();

    let second = world.project.rev_parse(&world.ref_name());
    assert_ne!(first, second);
}

/// Append-only. Rewriting would destroy the merge base the branch already
/// shares with the ref, and the next merge would conflict on everything.
#[test]
fn a_new_rendering_has_the_previous_one_as_its_parent() {
    let world = World::new();
    world.init(&[]).success();
    let first = world.project.rev_parse(&world.ref_name());

    world.move_template();
    tpl(&world.project, &["update", "--defaults"]).success();

    let parent = world.project.rev_parse(&format!("{}^", world.ref_name()));
    assert_eq!(parent, first);
}

/// A squash merge does not retain the original branch commit in a fresh
/// template clone, even though the project's rendered ref still records it.
fn template_with_deleted_source_branch() -> (World, String) {
    let world = World::new();
    world.template.repo.git(&["switch", "-c", "ci/ship"]);
    world.template.repo.write(
        "template/README.md.jinja",
        "# {{ project_name }}\n\nOn the old branch.\n",
    );
    world.template.repo.commit_all("feat: ship the template");
    let old_revision = world.template.repo.rev_parse("HEAD");

    tpl(
        &world.project,
        &[
            "init",
            &file_url(&world.template.repo.path),
            "--id",
            "template",
            "--ref",
            "ci/ship",
            "--defaults",
        ],
    )
    .success();

    world.template.repo.git(&["switch", "main"]);
    world.template.repo.git(&["merge", "--squash", "ci/ship"]);
    world
        .template
        .repo
        .commit_all("feat: squash ship into main");
    world.template.repo.git(&["branch", "-D", "ci/ship"]);
    (world, old_revision)
}

#[test]
fn an_update_uses_the_local_rendered_history_after_the_source_branch_is_deleted() {
    let (world, old_revision) = template_with_deleted_source_branch();
    let before = world.project.rev_parse(&world.ref_name());
    let before_state = world.project.working_state();
    world.template.repo.write(
        "template/README.md.jinja",
        "# {{ project_name }}\n\nOn main after the squash.\n",
    );
    world.template.repo.commit_all("feat: advance main");
    let latest_revision = world.template.repo.rev_parse("HEAD");

    let preview = tpl(
        &world.project,
        &[
            "--json",
            "update",
            "--ref",
            "main",
            "--defaults",
            "--dry-run",
        ],
    )
    .success()
    .json();
    assert_eq!(preview["result"], "wouldUpdate");
    assert_eq!(world.project.rev_parse(&world.ref_name()), before);
    assert_eq!(world.project.working_state(), before_state);

    let result = tpl(
        &world.project,
        &["--json", "update", "--ref", "main", "--defaults"],
    )
    .success()
    .json();
    assert_eq!(result["result"], "updated");
    assert_eq!(result["previousRevision"]["commit"], old_revision);
    assert_eq!(result["revision"]["commit"], latest_revision);
    assert_eq!(result["migrations"], serde_json::json!([]));
    assert_eq!(world.project.working_state(), before_state);
    assert_eq!(
        world.project.rev_parse(&format!("{}^", world.ref_name())),
        before,
        "the old rendered commit remains the merge base"
    );
    assert!(
        world
            .project
            .git(&["show", &format!("{}:README.md", world.ref_name())])
            .contains("On main after the squash.")
    );
    assert!(
        world
            .project
            .commit_message(&world.ref_name())
            .contains(&latest_revision)
    );
}

#[test]
fn a_configured_main_update_succeeds_when_the_old_source_commit_is_gone() {
    let (world, _) = template_with_deleted_source_branch();
    let config = world.project.read(".config/git.tpl.toml");
    world.project.write(
        ".config/git.tpl.toml",
        &config.replace("ref = \"ci/ship\"", "ref = \"main\""),
    );
    let before = world.project.rev_parse(&world.ref_name());

    // The squash left the rendered output unchanged, so missing source
    // history alone must not force a provenance-only commit.
    let result = tpl(&world.project, &["--json", "update", "--defaults"])
        .success()
        .json();
    assert_eq!(result["result"], "upToDate");
    assert_eq!(world.project.rev_parse(&world.ref_name()), before);
}

#[test]
fn missing_source_history_with_migrations_is_an_actionable_refusal() {
    let (world, old_revision) = template_with_deleted_source_branch();
    world.add_migration(
        "000-move.toml",
        "[[moves]]\nfrom = \"README.md\"\nto = \"docs/README.md\"\n",
    );
    // Retained source objects can preserve migration history after upstream rewrites.
    tpl(
        &world.project,
        &["update", "--ref", "main", "--defaults", "--dry-run"],
    )
    .success();
    // A cold cache must still explain when that historical commit is unavailable upstream.
    tpl(&world.project, &["cache", "clear"]).success();
    let before = world.project.rev_parse(&world.ref_name());
    let before_state = world.project.working_state();

    for args in [
        vec![
            "--json",
            "update",
            "--ref",
            "main",
            "--defaults",
            "--dry-run",
        ],
        vec!["--json", "update", "--ref", "main", "--defaults"],
    ] {
        let output = tpl(&world.project, &args).failure();
        assert_eq!(output.error_code(), "tpl::ops::missing_template_revision");
        assert!(output.stdout.contains(&old_revision), "{}", output.stdout);
        assert_eq!(world.project.rev_parse(&world.ref_name()), before);
        assert_eq!(world.project.working_state(), before_state);
    }
}

/// The determinism guarantee, observed from outside: identical inputs produce
/// no commit, so the ref grows only when something real changed.
#[test]
fn an_unchanged_template_produces_no_commit() {
    let world = World::new();
    world.init(&[]).success();
    let before = world.project.rev_parse(&world.ref_name());

    tpl(&world.project, &["update", "--defaults"])
        .success()
        .says("Already up to date");

    assert_eq!(world.project.rev_parse(&world.ref_name()), before);
}

#[test]
fn updating_twice_in_a_row_still_produces_no_commit() {
    let world = World::new();
    world.init(&[]).success();
    world.move_template();

    tpl(&world.project, &["update", "--defaults"]).success();
    let after_first = world.project.rev_parse(&world.ref_name());

    tpl(&world.project, &["update", "--defaults"]).success();

    assert_eq!(world.project.rev_parse(&world.ref_name()), after_first);
}

/// Editing an answer and updating is the supported way to change your mind
/// about a choice made at init time.
#[test]
fn changing_an_answer_produces_a_new_rendering() {
    let world = World::new();
    world.init(&[]).success();
    let before = world.project.rev_parse(&world.ref_name());

    let config = world.project.read(".config/git.tpl.toml");
    world.project.write(
        ".config/git.tpl.toml",
        &config.replace("license = \"MIT\"", "license = \"Apache-2.0\""),
    );

    tpl(&world.project, &["update", "--defaults"]).success();

    let after = world.project.rev_parse(&world.ref_name());
    assert_ne!(after, before);
    assert_eq!(
        world.project.rev_parse(&format!("{}^", world.ref_name())),
        before,
        "an answer change is still append-only"
    );

    let rendered = world
        .project
        .git(&["show", &format!("{}:Cargo.toml", world.ref_name())]);
    assert!(rendered.contains("Apache-2.0"), "{rendered}");
}

#[test]
fn the_new_rendering_records_the_new_template_revision() {
    let world = World::new();
    world.init(&[]).success();
    world.move_template();

    tpl(&world.project, &["update", "--defaults"]).success();

    let message = world.project.commit_message(&world.ref_name());
    assert!(
        message.contains(&world.template.repo.rev_parse("HEAD")),
        "{message}"
    );
}

#[test]
fn update_reports_what_changed() {
    let world = World::new();
    world.init(&[]).success();
    world.move_template();

    tpl(&world.project, &["update", "--defaults"])
        .success()
        .says("added     .github/workflows/release.yml")
        .says("modified  README.md")
        .says("Your rendered worktree files were not modified.");
}

#[test]
fn a_dry_run_writes_nothing() {
    let world = World::new();
    world.init(&[]).success();
    world.move_template();

    let before_ref = world.project.rev_parse(&world.ref_name());
    let before_state = world.project.working_state();

    tpl(&world.project, &["update", "--defaults", "--dry-run"])
        .success()
        .says("Nothing was written");

    assert_eq!(world.project.rev_parse(&world.ref_name()), before_ref);
    assert_eq!(world.project.working_state(), before_state);
}

/// A dry run and a real run describe the same revision the same way, or the
/// "Revision" line means two different things depending on a flag. The dry-run
/// path used to print a bare branch name, with no commit — which is precisely
/// the thing that line exists to show.
#[test]
fn a_dry_run_describes_the_revision_the_way_a_real_run_does() {
    let world = World::new();
    world.init(&[]).success();
    world.move_template();

    let revision = world.template.repo.rev_parse("HEAD");
    let short = &revision[..7];

    tpl(&world.project, &["update", "--defaults", "--dry-run"])
        .success()
        .says(short);

    tpl(&world.project, &["update", "--defaults"])
        .success()
        .says(short);
}

// --- what the template can do ----------------------------------------------

#[test]
fn a_file_deleted_from_the_template_is_deleted_from_the_rendering() {
    let world = World::new();
    world.init(&[]).success();

    world.template.repo.remove("template/ci.yml");
    world.template.repo.commit_all("chore: drop the CI file");

    tpl(&world.project, &["update", "--defaults"])
        .success()
        .says("deleted   ci.yml");

    assert!(
        !world
            .project
            .tree_paths(&world.ref_name())
            .contains(&"ci.yml".to_string())
    );
}

#[test]
fn a_file_added_to_the_template_appears_in_the_rendering() {
    let world = World::new();
    world.init(&[]).success();

    world.template.repo.write(
        "template/CONTRIBUTING.md.jinja",
        "# Contributing to {{ project_name }}\n",
    );
    world.template.repo.commit_all("docs: add contributing");

    tpl(&world.project, &["update", "--defaults"]).success();

    let rendered = world
        .project
        .git(&["show", &format!("{}:CONTRIBUTING.md", world.ref_name())]);
    assert_eq!(rendered, "# Contributing to demo");
}

/// A question added since the last render has no recorded answer, so it is
/// asked — or, with `--defaults`, takes its default — and written back.
///
/// Recording a changed answer is expected to change the
/// worktree (AGENTS.md invariant 1): `.config/git.tpl.toml` moves, unstaged,
/// and nothing else does. Earlier revisions of this test only checked the
/// file's new contents, so a change reaching `HEAD` or the index — or a
/// second file changing alongside it — would have gone unnoticed.
#[test]
fn a_question_added_by_the_template_is_answered_and_recorded() {
    let world = World::new();
    world.init(&[]).success();

    let manifest = world.template.repo.read("template.toml");
    world.template.repo.write(
        "template.toml",
        &format!("{manifest}\n[questions.edition]\ntype = \"string\"\ndefault = \"2024\"\n"),
    );
    world.template.repo.write(
        "template/Cargo.toml.jinja",
        "[package]\nname = \"{{ package_name }}\"\nedition = \"{{ edition }}\"\n",
    );
    world.template.repo.commit_all("feat: ask for the edition");

    let before = world.project.working_state();

    tpl(&world.project, &["update", "--defaults"]).success();

    assert!(
        world
            .project
            .read(".config/git.tpl.toml")
            .contains("edition = \"2024\"")
    );

    let after = world.project.working_state();
    assert_eq!(before.head, after.head, "HEAD moved");
    assert_eq!(before.index, after.index, "the index changed");
    assert_ne!(
        before.worktree, after.worktree,
        "recording the answer should have changed the worktree digest"
    );
    assert_eq!(
        world.project.status(),
        "M .config/git.tpl.toml",
        "only the config file should show as modified, and it should be unstaged"
    );
}

// --- revision selection -----------------------------------------------------

#[test]
fn a_tag_can_be_rendered_instead_of_a_branch() {
    let world = World::new();
    world.template.repo.git(&["tag", "v1.0.0"]);
    world.move_template();

    world.init(&["--ref", "v1.0.0"]).success();

    assert!(
        !world.project.exists(".github/workflows/release.yml"),
        "v1.0.0 predates the release workflow"
    );
    assert!(
        world
            .project
            .commit_message(&world.ref_name())
            .contains("Template-Ref: v1.0.0")
    );
}

#[test]
fn a_commit_sha_can_be_rendered() {
    let world = World::new();
    let first = world.template.repo.rev_parse("HEAD");
    world.move_template();

    world.init(&["--ref", &first]).success();

    assert!(!world.project.exists(".github/workflows/release.yml"));
}

/// `--ref` answers "what would v2 look like?" — a question, not a decision, so
/// it must not rewrite the configuration.
#[test]
fn ref_on_the_command_line_does_not_change_the_configuration() {
    let world = World::new();
    let first = world.template.repo.rev_parse("HEAD");
    world.move_template();
    world.init(&[]).success();

    tpl(&world.project, &["update", "--defaults", "--ref", &first]).success();

    let config = world.project.read(".config/git.tpl.toml");
    assert!(!config.contains(&first), "{config}");
    let current = world.project.rev_parse(&world.ref_name());
    let message = world.project.git(&["show", "-s", "--format=%B", &current]);
    assert!(
        message.contains(&format!("Template-Commit: {first}")),
        "{message}"
    );
}

/// A developer should never have to publish a template release to test a
/// change against a project.
#[test]
fn dirty_renders_the_templates_uncommitted_working_tree() {
    let world = World::new();
    world.init(&[]).success();

    world.template.repo.write(
        "template/README.md.jinja",
        "# {{ project_name }}\n\nUncommitted.\n",
    );

    tpl(&world.project, &["update", "--defaults"])
        .success()
        .says("Already up to date");

    tpl(&world.project, &["update", "--defaults", "--dirty"]).success();

    let rendered = world
        .project
        .git(&["show", &format!("{}:README.md", world.ref_name())]);
    assert!(rendered.contains("Uncommitted."), "{rendered}");
}

/// Nobody can reproduce a tree rendered from an uncommitted directory, and the
/// commit must say so rather than claiming a revision it does not have.
#[test]
fn a_dirty_rendering_is_marked_as_such() {
    let world = World::new();
    world.init(&[]).success();
    world.template.repo.write(
        "template/README.md.jinja",
        "# {{ project_name }}\n\nUncommitted.\n",
    );

    tpl(&world.project, &["update", "--defaults", "--dirty"]).success();

    let message = world.project.commit_message(&world.ref_name());
    assert!(message.contains("Template-Dirty: true"), "{message}");
    assert!(message.contains("Template-Ref: <worktree>"), "{message}");
}

#[test]
fn update_without_a_configuration_says_what_to_do() {
    let world = World::new();

    tpl(&world.project, &["update", "--defaults"])
        .failure()
        .says("git tpl init");
}

// --- machine-readable output ------------------------------------------------

/// A ref that is not there is not an error — a clone without `refs/tpl/*` is
/// the ordinary case — but the resulting commit shares no ancestry with what
/// the branch merged, so a later `git tpl merge` can conflict on every file.
/// Said, rather than discovered during that merge.
#[test]
fn an_update_with_no_local_ref_says_it_started_a_new_history() {
    let world = World::new();
    world.init(&[]).success();
    world.move_template();
    world.project.git(&["update-ref", "-d", &world.ref_name()]);

    let output = tpl(&world.project, &["--json", "update", "--defaults"]).success();

    assert_eq!(output.json()["startedNewHistory"], true);
}

/// The same fact, for a person. `--json` silences prose, so it takes a second
/// run to see it.
#[test]
fn an_update_with_no_local_ref_warns_a_human_too() {
    let world = World::new();
    world.init(&[]).success();
    world.move_template();
    world.project.git(&["update-ref", "-d", &world.ref_name()]);

    tpl(&world.project, &["update", "--defaults"])
        .success()
        .says("started a new history");
}

#[test]
fn an_update_onto_an_existing_ref_does_not_claim_a_new_history() {
    let world = World::new();
    world.init(&[]).success();
    world.move_template();

    let json = tpl(&world.project, &["--json", "update", "--defaults"])
        .success()
        .json();

    assert_eq!(json["startedNewHistory"], false);
}

/// The regression for issue #53.
///
/// `--json update` on the *most common* outcome used to print nothing at all,
/// so `git tpl --json update | jq .ok` failed to parse and a caller could not
/// tell "up to date" apart from "the binary produced no output".
#[test]
fn an_unchanged_template_still_reports_up_to_date_as_json() {
    let world = World::new();
    world.init(&[]).success();

    let output = tpl(&world.project, &["--json", "update", "--defaults"]).success();

    assert!(
        !output.stdout.trim().is_empty(),
        "stdout was empty; --json must always emit an envelope\n--- stderr ---\n{}",
        output.stderr
    );
    let json = output.json();
    assert_eq!(json["ok"], true);
    assert_eq!(json["result"], "upToDate");
    assert_eq!(json["ref"], world.ref_name());
}

/// `result` is the field a caller branches on: both outcomes exit zero, so the
/// exit code cannot tell them apart.
#[test]
fn an_update_reports_its_changes_as_json() {
    let world = World::new();
    world.init(&[]).success();
    world.move_template();

    let json = tpl(&world.project, &["--json", "update", "--defaults"])
        .success()
        .json();

    assert_eq!(json["ok"], true);
    assert_eq!(json["result"], "updated");
    assert_eq!(json["ref"], world.ref_name());
    assert_eq!(json["commit"], world.project.rev_parse(&world.ref_name()));
    // Nothing was pushed, and `null` says so without a caller having to guess
    // from an absent key.
    assert_eq!(json["pushed"], serde_json::Value::Null);

    let paths: Vec<&str> = json["changes"]
        .as_array()
        .expect("changes")
        .iter()
        .map(|c| c["path"].as_str().expect("path"))
        .collect();
    assert!(
        paths.contains(&".github/workflows/release.yml"),
        "{paths:?}"
    );

    // The unpadded kind, never the column-aligned `"added   "` label.
    let kinds: Vec<&str> = json["changes"]
        .as_array()
        .expect("changes")
        .iter()
        .map(|c| c["kind"].as_str().expect("kind"))
        .collect();
    assert!(kinds.contains(&"added"), "{kinds:?}");
    assert!(kinds.contains(&"modified"), "{kinds:?}");
}

/// A dry run is still a run. Leaving it silent under `--json` would reopen the
/// hole on the path a caller uses precisely because it is safe.
#[test]
fn a_dry_run_reports_what_would_change_as_json() {
    let world = World::new();
    world.init(&[]).success();
    world.move_template();
    let before = world.project.rev_parse(&world.ref_name());

    let json = tpl(
        &world.project,
        &["--json", "update", "--defaults", "--dry-run"],
    )
    .success()
    .json();

    assert_eq!(json["ok"], true);
    assert_eq!(json["dryRun"], true);
    assert_eq!(json["result"], "wouldUpdate");
    assert!(!json["changes"].as_array().expect("changes").is_empty());
    assert_eq!(
        world.project.rev_parse(&world.ref_name()),
        before,
        "a dry run advanced the ref"
    );
}

/// The `upToDate` arm of a dry run, which is the same silent-success shape
/// issue #53 was about: nothing to do is still an outcome.
#[test]
fn a_dry_run_with_nothing_to_do_reports_up_to_date_as_json() {
    let world = World::new();
    world.init(&[]).success();

    let output = tpl(
        &world.project,
        &["--json", "update", "--defaults", "--dry-run"],
    )
    .success();

    assert!(
        !output.stdout.trim().is_empty(),
        "stdout was empty\n--- stderr ---\n{}",
        output.stderr
    );
    let json = output.json();
    assert_eq!(json["dryRun"], true);
    assert_eq!(json["result"], "upToDate");
    assert_eq!(json["changes"], serde_json::json!([]));
}

// --- migrations --------------------------------------------------------
#[test]
fn dry_runs_and_updates_reject_the_same_invalid_migration_moves() {
    for moves in [
        "[[moves]]\nfrom = 'absent'\nto = 'new'\n",
        "[[moves]]\nfrom = 'README.md'\nto = 'Cargo.toml'\n",
        "[[moves]]\nfrom = 'README.md'\nto = 'new'\n[[moves]]\nfrom = 'README.md'\nto = 'other'\n",
    ] {
        let world = World::new();
        world.init(&[]).success();
        let before = world.project.working_state();
        let tip = world.project.rev_parse(&world.ref_name());
        world.add_migration("000-invalid.toml", moves);
        let dry = tpl(
            &world.project,
            &["--json", "update", "--defaults", "--dry-run"],
        )
        .failure();
        let real = tpl(&world.project, &["--json", "update", "--defaults"]).failure();
        assert_eq!(dry.error_code(), real.error_code());
        assert!(dry.error_code().starts_with("tpl::migration::"));
        assert_eq!(world.project.working_state(), before);
        assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
    }
}
//
// See `docs/architecture/adr/024-template-migrations.md`. `World::add_migration` writes
// directly to the template repository's `migrations/` directory; these
// tests additionally rename or edit files under `template/` themselves, so
// that the *rendered* output actually changes shape the way a real
// migration's companion template edit would.

/// A move with nothing else changing needs no commit of its own: the final
/// rendered commit already *is* the pure rename, so `update` writes exactly
/// one commit — same as any other update.
#[test]
fn a_pure_move_produces_a_single_commit() {
    let world = World::new();
    world.init(&[]).success();
    let before = world.project.rev_parse(&world.ref_name());

    // The template author actually moves the file, so the fresh render
    // naturally stops producing `README.md` and starts producing
    // `docs/README.md` — with the same content, since nothing else changed.
    let readme = world.template.repo.read("template/README.md.jinja");
    world.template.repo.remove("template/README.md.jinja");
    world
        .template
        .repo
        .write("template/docs/README.md.jinja", &readme);
    world.add_migration(
        "000-move-readme.toml",
        "[[moves]]\nfrom = \"README.md\"\nto = \"docs/README.md\"\n",
    );

    tpl(&world.project, &["update", "--defaults"]).success();

    let after = world.project.rev_parse(&world.ref_name());
    assert_ne!(after, before);
    assert_eq!(
        world.project.rev_parse(&format!("{}^", world.ref_name())),
        before,
        "a pure move must not insert an intermediate commit"
    );

    let paths = world.project.tree_paths(&world.ref_name());
    assert!(!paths.contains(&"README.md".to_string()), "{paths:?}");
    assert!(paths.contains(&"docs/README.md".to_string()), "{paths:?}");
}

/// A move that lands alongside an unrelated content change needs the
/// rename split into its own commit first — otherwise a plain `git merge`'s
/// similarity heuristic has two things to explain at once and may not see a
/// rename at all.
#[test]
fn a_move_alongside_another_change_gets_an_intermediate_rename_commit() {
    let world = World::new();
    world.init(&[]).success();
    let before = world.project.rev_parse(&world.ref_name());

    let readme = world.template.repo.read("template/README.md.jinja");
    world.template.repo.remove("template/README.md.jinja");
    world
        .template
        .repo
        .write("template/docs/README.md.jinja", &readme);
    // Unrelated to the move: a new file the migration says nothing about.
    world
        .template
        .repo
        .write("template/.github/workflows/release.yml", "name: Release\n");
    world.add_migration(
        "000-move-readme.toml",
        "[[moves]]\nfrom = \"README.md\"\nto = \"docs/README.md\"\n",
    );

    let json = tpl(&world.project, &["--json", "update", "--defaults"])
        .success()
        .json();

    let tip = world.project.rev_parse(&world.ref_name());
    let rename_commit = world.project.rev_parse(&format!("{}^", world.ref_name()));
    let original_tip = world.project.rev_parse(&format!("{}^^", world.ref_name()));
    assert_eq!(original_tip, before);
    assert_eq!(
        json["movedCommit"].as_str().expect("movedCommit"),
        rename_commit
    );

    // The rename commit moves `README.md` and nothing else: the new workflow
    // file is not there yet, and neither is any other content change.
    let renamed_paths = world.project.tree_paths(&rename_commit);
    assert!(renamed_paths.contains(&"docs/README.md".to_string()));
    assert!(!renamed_paths.contains(&"README.md".to_string()));
    assert!(!renamed_paths.contains(&".github/workflows/release.yml".to_string()));

    // The final commit carries everything, exactly as an ordinary update
    // would if the move were not there at all.
    let final_paths = world.project.tree_paths(&tip);
    assert!(final_paths.contains(&"docs/README.md".to_string()));
    assert!(final_paths.contains(&".github/workflows/release.yml".to_string()));
}

/// A migration's message forces a commit even when the rendered output does
/// not change at all — otherwise the provenance trailer never advances past
/// it, and the same migration would resurface on every later update.
#[test]
fn a_message_only_migration_forces_a_commit() {
    let world = World::new();
    world.init(&[]).success();
    let before = world.project.rev_parse(&world.ref_name());

    world.add_migration(
        "000-note.toml",
        "message = \"0.4 split config.rs into a module.\"\n",
    );

    let preview = tpl(
        &world.project,
        &["--json", "update", "--defaults", "--dry-run"],
    )
    .success()
    .json();
    assert_eq!(preview["result"], "wouldUpdate");
    assert_eq!(preview["changes"], serde_json::json!([]));
    assert_eq!(
        preview["migrations"][0]["message"],
        "0.4 split config.rs into a module."
    );
    assert_eq!(world.project.rev_parse(&world.ref_name()), before);

    let json = tpl(&world.project, &["--json", "update", "--defaults"])
        .success()
        .json();

    assert_eq!(json["result"], "updated");
    assert_ne!(world.project.rev_parse(&world.ref_name()), before);
    assert_eq!(
        json["migrations"][0]["message"],
        "0.4 split config.rs into a module."
    );
    assert_eq!(json["migrations"][0]["moves"], serde_json::json!([]));
}

/// The message is shown to a person, sanitised and framed exactly like a
/// template's `init`-time note.
#[test]
fn a_migration_message_is_shown_in_an_attributed_block() {
    let world = World::new();
    world.init(&[]).success();

    world.add_migration(
        "000-note.toml",
        "message = \"0.4 split config.rs into a module.\"\n",
    );

    tpl(&world.project, &["update", "--defaults"])
        .success()
        .says("from the template")
        .says("0.4 split config.rs into a module.");
}

/// The property the whole discovery mechanism depends on: a migration is
/// crossed exactly once. The next `update`'s "old" tree already contains it,
/// so the diff that discovers new migrations is empty.
#[test]
fn a_migration_does_not_resurface_on_a_later_update() {
    let world = World::new();
    world.init(&[]).success();

    world.add_migration(
        "000-note.toml",
        "message = \"0.4 split config.rs into a module.\"\n",
    );
    tpl(&world.project, &["update", "--defaults"]).success();

    // Nothing else changed, and the migration was already crossed: this is
    // an ordinary up-to-date run.
    tpl(&world.project, &["update", "--defaults"])
        .success()
        .says("Already up to date")
        .silent_about("0.4 split config.rs into a module.");
}

/// Colour survives on a terminal, exactly as a template's `init`-time note
/// does — a migration message with no emphasis is one people stop reading.
#[test]
fn a_migration_message_keeps_its_colour_on_a_terminal() {
    let world = World::new();
    world.init(&[]).success();

    world.add_migration(
        "000-note.toml",
        "message = \"\\u001b[1mbold\\u001b[0m and \\u001b[2Jgone\"\n",
    );

    let output = tpl_colored(&world.project, &["update", "--defaults"]).success();
    assert!(
        output.stderr.contains("\x1b[1m"),
        "styling must survive on a terminal:\n{:?}",
        output.stderr
    );
    // ...but the screen-clear still does not.
    assert!(!output.stderr.contains("\x1b[2J"));
    assert!(output.stderr.contains("bold"));
}

#[test]
fn migration_markdown_uses_the_same_colour_and_source_policy_as_notes() {
    for mode in ["colored", "plain", "json"] {
        let world = World::new();
        world.init(&[]).success();
        world.add_migration("000-note.toml", "message = '# Upgrade **now**'\n");
        let output = match mode {
            "colored" => tpl_colored(&world.project, &["update", "--defaults"]),
            "json" => tpl(&world.project, &["--json", "update", "--defaults"]),
            _ => tpl(&world.project, &["update", "--defaults"]),
        }
        .success();
        match mode {
            "colored" => {
                let plain = console::strip_ansi_codes(&output.stderr);
                assert!(plain.contains("  Upgrade now\n"), "{plain}");
                assert!(!plain.contains("**now**"));
            }
            "json" => {
                assert_eq!(
                    output.json()["migrations"][0]["message"],
                    "# Upgrade **now**"
                );
                assert!(!output.stderr.contains("from the template"));
            }
            _ => assert!(output.stderr.contains("  # Upgrade **now**\n")),
        }
    }
}

/// `message_file` is repository-root-relative, read from the whole template
/// tree, exactly like `note_file`.
#[test]
fn a_migration_message_file_is_shown() {
    let world = World::new();
    world.init(&[]).success();

    world
        .template
        .repo
        .write("NEXT-STEPS.md", "Braces {{ stay }}.\n");
    world.add_migration("000-note.toml", "message_file = \"NEXT-STEPS.md\"\n");

    tpl(&world.project, &["update", "--defaults"])
        .success()
        .says("Braces {{ stay }}.");
}

/// Rendered if and only if the path ends in `.jinja` — the same rule the
/// renderer applies to files, and `note_file` applies to a note.
#[test]
fn a_migration_message_file_is_rendered_when_it_ends_in_jinja() {
    let world = World::new();
    world.init(&[]).success();

    world.template.repo.write(
        "NEXT-STEPS.md.jinja",
        "Set up {{ project_name }} by running bootstrap.\n",
    );
    world.add_migration("000-note.toml", "message_file = \"NEXT-STEPS.md.jinja\"\n");

    tpl(&world.project, &["update", "--defaults"])
        .success()
        .says("Set up demo by running bootstrap.");
}

/// A path that renders to nothing is the migration choosing to say nothing
/// for these answers — the same reading `template_note` gives `note_file`.
#[test]
fn a_migration_message_file_path_that_renders_empty_shows_no_message() {
    let world = World::new();
    world.init(&[]).success();

    world
        .template
        .repo
        .write("CI.md", "CI notes, never shown.\n");
    world.add_migration(
        "000-note.toml",
        "message_file = \"{% if false %}CI.md{% endif %}\"\n",
    );

    let output = tpl(&world.project, &["update", "--defaults"]).success();
    assert!(!output.stderr.contains("from the template"));
    assert!(!output.stderr.contains("CI notes"));
}

/// Resolved before anything is written to the ref, so a missing
/// `message_file` fails the whole update rather than showing nothing.
#[test]
fn a_migration_message_file_that_does_not_exist_fails_the_update() {
    let world = World::new();
    world.init(&[]).success();

    world.add_migration("000-note.toml", "message_file = \"NOWHERE.md\"\n");

    let output = tpl(&world.project, &["--json", "update", "--defaults"]).failure();
    assert_eq!(
        output.error_code(),
        "tpl::ops::missing_migration_message_file"
    );
}

/// Refused rather than decoded lossily, for the same reason a binary
/// `note_file` is: replacement characters would look like something was
/// shown.
#[test]
fn a_binary_migration_message_file_is_an_error() {
    let world = World::new();
    world.init(&[]).success();

    std::fs::write(
        world.template.repo.path.join("NOTE.bin"),
        [0xff, 0xfe, 0x00],
    )
    .expect("write");
    world.add_migration("000-note.toml", "message_file = \"NOTE.bin\"\n");

    let output = tpl(&world.project, &["--json", "update", "--defaults"]).failure();
    assert_eq!(
        output.error_code(),
        "tpl::ops::migration_message_file_not_utf8"
    );
}

/// Invariant 1 holds however many commits an update writes.
#[test]
fn a_migration_does_not_touch_head_the_index_or_the_worktree() {
    let world = World::new();
    world.init(&[]).success();

    let readme = world.template.repo.read("template/README.md.jinja");
    world.template.repo.remove("template/README.md.jinja");
    world
        .template
        .repo
        .write("template/docs/README.md.jinja", &readme);
    world
        .template
        .repo
        .write("template/.github/workflows/release.yml", "name: Release\n");
    world.add_migration(
        "000-move-readme.toml",
        "message = \"moved\"\n[[moves]]\nfrom = \"README.md\"\nto = \"docs/README.md\"\n",
    );

    let before = world.project.working_state();

    tpl(&world.project, &["update", "--defaults"]).success();

    let after = world.project.working_state();
    assert_eq!(before.head, after.head, "HEAD moved");
    assert_eq!(before.index, after.index, "the index changed");
    assert_eq!(before.worktree, after.worktree, "the worktree changed");
}

/// `--strict-answers` was accepted here but silently ignored — only `render`
/// enforced it. A typo'd `--answer` at `update` time must refuse the same
/// way, and before `.config/git.tpl.toml` is rewritten or the ref advanced.
#[test]
fn strict_answers_refuses_a_key_that_names_no_question() {
    let world = World::new();
    world.init(&[]).success();
    let before = world.project.rev_parse(&world.ref_name());

    let output = tpl(
        &world.project,
        &[
            "--json",
            "update",
            "--defaults",
            "--answer",
            "projct_name=oops",
            "--strict-answers",
        ],
    )
    .failure();

    assert_eq!(output.error_code(), "tpl::answers::unknown_key");
    assert_eq!(
        world.project.rev_parse(&world.ref_name()),
        before,
        "a refused update must not advance the ref"
    );
}

#[test]
fn strict_answers_keeps_obsolete_recorded_keys_lenient_in_real_and_dry_runs() {
    let world = World::new();
    world.init(&[]).success();
    let config = world.project.read(".config/git.tpl.toml");
    world.project.write(
        ".config/git.tpl.toml",
        &format!("{config}obsolete = \"old\"\n"),
    );

    for extra in [vec!["--dry-run"], vec![]] {
        let mut args = vec!["--json", "update", "--defaults", "--strict-answers"];
        args.extend(extra);
        let result = tpl(&world.project, &args).success().json();
        assert_eq!(result["ok"], true);
        assert_eq!(result["ignoredAnswers"], serde_json::json!(["obsolete"]));
    }
}

#[test]
fn an_unchanged_render_records_new_answers_without_advancing_the_ref() {
    let world = World::new();
    world.init(&[]).success();
    let before = world.project.rev_parse(&world.ref_name());
    let head = world.project.rev_parse("HEAD");
    let manifest = world.template.repo.read("template.toml");
    world.template.repo.write(
        "template.toml",
        &format!("{manifest}\n[questions.new_answer]\ntype = \"string\"\ndefault = \"stored\"\n"),
    );
    world
        .template
        .repo
        .commit_all("feat: add a question without output");

    let preview = tpl(
        &world.project,
        &["--json", "update", "--defaults", "--dry-run"],
    )
    .success()
    .json();
    assert_eq!(preview["result"], "upToDate");
    assert_eq!(preview["answersChanged"], true);
    assert!(
        !world
            .project
            .read(".config/git.tpl.toml")
            .contains("new_answer")
    );

    let result = tpl(&world.project, &["--json", "update", "--defaults"])
        .success()
        .json();
    assert_eq!(result["result"], "upToDate");
    assert_eq!(result["answersChanged"], true);
    assert!(
        world
            .project
            .read(".config/git.tpl.toml")
            .contains("new_answer = \"stored\"")
    );
    assert_eq!(world.project.rev_parse(&world.ref_name()), before);
    assert_eq!(world.project.rev_parse("HEAD"), head);
    assert_eq!(
        tpl(&world.project, &["--json", "update", "--defaults"])
            .success()
            .json()["answersChanged"],
        false
    );
}
