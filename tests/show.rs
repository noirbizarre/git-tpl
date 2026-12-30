//! `git tpl show` — one path, as the template renders it.

mod common;

use common::{World, tpl};

#[test]
fn dirty_previews_migrate_saved_scalars_without_writing_configuration() {
    for (old_kind, default, new_kind, expected) in [
        ("integer", "42", "string", "True"),
        ("string", "'42'", "integer", "False"),
    ] {
        let world = World::with_template(
            &format!(
                "name = 'scalar'\n[questions.input]\ntype = '{old_kind}'\ndefault = {default}\n"
            ),
            &[("out.jinja", "{{ input is string }}")],
        );
        world.init(&[]).success();
        world.template.repo.write(
            "template.toml",
            &format!("name = 'scalar'\n[questions.input]\ntype = '{new_kind}'\n"),
        );
        let before = world.project.working_state();
        let tip = world.project.rev_parse(&world.ref_name());
        let output = tpl(&world.project, &["show", "out", "--dirty", "--defaults"]).success();
        assert_eq!(output.stdout, expected);
        tpl(&world.project, &["--json", "diff", "--dirty", "--defaults"]).success();
        assert_eq!(world.project.working_state(), before);
        assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
    }
}

#[test]
fn dirty_show_migrates_saved_list_strings_without_writing_configuration() {
    let world = World::with_template(
        "name = 'legacy'\n[questions.input]\ntype = 'string'\ndefault = 'b, a'\n",
        &[("out.jinja", "{{ input }}")],
    );
    world.init(&[]).success();
    world.template.repo.write(
        "template.toml",
        "name = 'legacy'\n[questions.input]\ntype = 'list'\n",
    );
    let before = world.project.working_state();
    let tip = world.project.rev_parse(&world.ref_name());
    let output = tpl(&world.project, &["show", "out", "--dirty", "--defaults"]).success();
    assert_eq!(output.stdout, "['b', 'a']");
    assert_eq!(world.project.working_state(), before);
    assert_eq!(world.project.rev_parse(&world.ref_name()), tip);
}

#[cfg(target_os = "linux")]
#[test]
fn a_failed_output_destination_makes_show_fail() {
    let world = World::new();
    world.init(&[]).success();
    let output = std::process::Command::new(assert_cmd::cargo::cargo_bin!("git-tpl"))
        .current_dir(&world.project.path)
        .args(["show", "README.md"])
        .env("XDG_CONFIG_HOME", world.project.config_home())
        .stdout(
            std::fs::OpenOptions::new()
                .write(true)
                .open("/dev/full")
                .unwrap(),
        )
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("tpl::ops::stdout_failed"));
}

/// `| head` closes the pipe on purpose, so it is neither a panic nor a failure.
#[test]
fn a_closed_pipe_ends_every_data_command_quietly() {
    let world = World::new();
    world.init(&[]).success();
    let readme = world.project.read("README.md");
    world.project.write("README.md", &format!("{readme}mine\n"));
    world.project.commit_all("local edit");
    world.move_template();
    tpl(&world.project, &["update", "--defaults"]).success();
    let source = world.template.source();

    for args in [
        vec!["show", "README.md"],
        vec!["diff", "--name-only"],
        vec!["backport"],
        vec![
            "context",
            &source,
            "--defaults",
            "--eval",
            "{{ project_name }}",
        ],
        vec!["man"],
        vec!["completion", "bash"],
    ] {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let output = std::process::Command::new(assert_cmd::cargo::cargo_bin!("git-tpl"))
            .current_dir(&world.project.path)
            .args(&args)
            .env("XDG_CONFIG_HOME", world.project.config_home())
            .stdout(writer)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{args:?}: {stderr}");
        assert!(!stderr.contains("panicked"), "{args:?}: {stderr}");
    }
}

#[test]
fn inspection_rejects_answer_flags_without_a_dirty_render() {
    let world = World::new();
    world.init(&[]).success();
    for command in ["diff", "show"] {
        for flags in [
            vec!["--answer", "malformed"],
            vec!["--answers-from", "absent.toml"],
            vec!["--defaults"],
            vec!["--strict-answers"],
        ] {
            let mut args = vec![command];
            if command == "show" {
                args.push("README.md");
            }
            args.extend(flags);
            tpl(&world.project, &args).code(2).says("--dirty");
        }
    }
}

#[test]
fn show_prints_the_template_version_of_a_file() {
    let world = World::new();
    world.init(&[]).success();

    let out = tpl(&world.project, &["show", "Cargo.toml"]).success();

    // Plain Git is the oracle: `git tpl show` is documented as looking up the
    // ref name and nothing more, so anything else it did would be a surprise.
    let expected = world
        .project
        .git(&["show", &format!("{}:Cargo.toml", world.ref_name())]);
    assert_eq!(out.stdout.trim_end(), expected);
}

/// The whole point of the command. During a conflicted merge the worktree
/// holds the merged mess; the ref holds what the template actually said.
#[test]
fn show_reads_the_ref_not_the_worktree() {
    let world = World::new();
    world.init(&[]).success();

    world
        .project
        .write("Cargo.toml", "this is what the user wrote\n");
    world.project.commit_all("chore: local edit");

    let out = tpl(&world.project, &["show", "Cargo.toml"]).success();

    assert!(
        !out.stdout.contains("this is what the user wrote"),
        "read the worktree instead of the ref:\n{}",
        out.stdout
    );
    assert!(out.stdout.contains("[package]"), "{}", out.stdout);
}

#[test]
fn show_lists_a_directory() {
    let world = World::new();
    world.init(&[]).success();

    let out = tpl(&world.project, &["show", "src"]).success();

    // Root-relative, like `git tpl diff --name-only`, so the output is usable
    // as input to anything else.
    assert_eq!(out.stdout, "src/lib.rs\n");
}

#[test]
fn show_of_the_root_lists_the_whole_rendering() {
    let world = World::new();
    world.init(&[]).success();

    let out = tpl(&world.project, &["show", "."]).success();
    let listed: Vec<&str> = out.stdout.lines().collect();

    assert!(listed.contains(&"Cargo.toml"), "{listed:?}");
    assert!(listed.contains(&"src/lib.rs"), "{listed:?}");
    // The rendered ref holds the rendering and nothing else — the project's own
    // files are not in it.
    assert!(!listed.contains(&"NOTES.md"), "{listed:?}");
}

#[test]
fn show_without_a_rendered_ref_says_which_ref_is_missing() {
    let world = World::new();
    world.init(&[]).success();
    // The case a clone reproduces: the configuration is committed, the ref is
    // not, because template refs are never pushed automatically.
    world.project.git(&["update-ref", "-d", &world.ref_name()]);

    tpl(&world.project, &["show", "Cargo.toml"])
        .failure()
        .says("tpl::ops::no_rendered_ref");
}

#[test]
fn show_without_a_template_says_the_repository_has_none() {
    let world = World::new();

    tpl(&world.project, &["show", "Cargo.toml"])
        .failure()
        .says("tpl::config::missing");
}

/// Asserted by diagnostic code, not by prose: the code is the stable surface,
/// and pinning the message would make every wording improvement a breaking
/// change.
#[test]
fn an_absent_path_names_the_ref_and_suggests_listing_the_rendering() {
    let world = World::new();
    world.init(&[]).success();

    tpl(&world.project, &["show", "nope.txt"])
        .code(1)
        .says("tpl::ops::no_such_path")
        .says(&world.ref_name());
}

#[test]
fn a_path_leaving_the_rendering_is_refused_rather_than_resolved() {
    let world = World::new();
    world.init(&[]).success();

    tpl(&world.project, &["show", "../Cargo.toml"])
        .failure()
        .says("tpl::ops::invalid_argument");
}

/// Stdout is data. A decorated heading would break `git tpl show x > x` and
/// every pipe anyone writes.
#[test]
fn show_writes_the_content_and_nothing_else() {
    let world = World::new();
    world.init(&[]).success();

    let out = tpl(&world.project, &["show", "Cargo.toml"]).success();

    assert_eq!(out.stderr, "", "stderr should be empty on success");
    assert!(out.stdout.starts_with("[package]"), "{}", out.stdout);
}

/// `show` reads. It must be as inert as `diff`.
#[test]
fn show_does_not_touch_head_the_index_or_the_worktree() {
    let world = World::new();
    world.init(&[]).success();

    let before = world.project.working_state();
    tpl(&world.project, &["show", "Cargo.toml"]).success();
    let after = world.project.working_state();

    assert_eq!(before.head, after.head, "HEAD moved");
    assert_eq!(before.index, after.index, "the index changed");
    assert_eq!(before.worktree, after.worktree, "the worktree changed");
}

/// The documented exemption from `--json`: this command's stdout *is* the
/// payload — the file's bytes — and wrapping it in an envelope would mean
/// nothing could read it.
#[test]
fn show_writes_raw_bytes_even_under_json() {
    let world = World::new();
    world.init(&[]).success();

    let plain = tpl(&world.project, &["show", "Cargo.toml"]).success();
    let json = tpl(&world.project, &["--json", "show", "Cargo.toml"]).success();

    assert_eq!(plain.stdout, json.stdout);
    assert!(
        !json.stdout.contains("\"ok\""),
        "show wrapped its output:\n{}",
        json.stdout
    );
}

/// `--strict-answers` was accepted on `show --dirty` but silently ignored —
/// only `render` enforced it. A failure still goes through the ordinary
/// `--json` error envelope: the exemption above is for `show`'s *success*
/// output only, and errors are wrapped at the binary edge regardless of
/// which command produced them.
#[test]
fn dirty_strict_answers_refuses_a_key_that_names_no_question() {
    let world = World::new();
    world.init(&[]).success();

    let output = tpl(
        &world.project,
        &[
            "--json",
            "show",
            "--dirty",
            "README.md",
            "--answer",
            "projct_name=oops",
            "--strict-answers",
        ],
    )
    .failure();

    assert_eq!(output.error_code(), "tpl::answers::unknown_key");
}
