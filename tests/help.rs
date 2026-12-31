//! Help exits during argument parsing, before normal command presentation.

mod common;

use assert_cmd::Command;

fn help(args: &[&str], env: &[(&str, &str)]) -> std::process::Output {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut command = Command::cargo_bin("git-tpl").expect("built binary");
    command.current_dir(dir.path()).args(args);
    // Child-local settings avoid both ambient terminal preferences and races
    // between parallel tests exercising contradictory environment policies.
    for key in common::COLOR_VARIABLES {
        command.env_remove(key);
    }
    command.env("TERM", "dumb");
    for (key, value) in env {
        command.env(key, value);
    }
    command.output().expect("run git-tpl")
}

fn has_color(bytes: &[u8]) -> bool {
    bytes.windows(2).any(|pair| pair == b"\x1b[")
}

#[test]
fn runtime_diagnostics_highlight_code_instead_of_printing_delimiters() {
    for (args, env, colored) in [
        (vec!["--color=always", "status"], vec![], true),
        (vec!["status"], vec![("FORCE_COLOR", "1")], true),
        (
            vec!["--color=never", "status"],
            vec![("FORCE_COLOR", "1")],
            false,
        ),
        (vec!["status"], vec![("NO_COLOR", "1")], false),
        (
            vec!["status"],
            vec![("NO_COLOR", "1"), ("FORCE_COLOR", "1")],
            false,
        ),
        (
            vec!["--color=always", "status"],
            vec![("NO_COLOR", "1")],
            true,
        ),
    ] {
        let out = help(&args, &env);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let text = String::from_utf8(out.stderr).unwrap();
        if colored {
            assert!(text.contains("\x1b[36mgit init\x1b[0m"), "{text}");
            assert!(!text.contains("`git init`"), "{text}");
        } else {
            assert!(text.contains("`git init`"), "{text}");
            assert!(!has_color(text.as_bytes()), "{text}");
        }
    }
}

#[test]
fn json_diagnostic_text_keeps_backticks_even_when_color_is_forced() {
    let plain = help(&["--json", "--color=never", "status"], &[]);
    let colored = help(&["--json", "--color=always", "status"], &[]);
    for out in [&plain, &colored] {
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stderr.is_empty(), "{out:?}");
        assert!(!has_color(&out.stdout));
        let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(
            json["error"]["help"]
                .as_str()
                .unwrap()
                .contains("`git init`")
        );
    }
}

#[test]
fn help_works_without_a_repository_or_manual_pages() {
    for args in [vec!["help"], vec!["--json", "help"], vec!["--help"]] {
        let out = help(&args, &[]);
        assert!(out.status.success(), "{out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(text.contains("Usage: git tpl"), "{text}");
        assert!(text.contains("Commands:"), "{text}");
        assert!(
            text.contains("Create a minimal template manifest"),
            "{text}"
        );
    }
    let out = help(&["help", "update"], &[]);
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("Usage: git tpl update"));
}

#[test]
fn cache_help_exposes_management_and_global_network_policy() {
    let output = help(&["help", "cache"], &[]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    for option in [
        "list",
        "fetch",
        "clear",
        "prune",
        "--offline",
        "--cache-dir",
    ] {
        assert!(text.contains(option), "{text}");
    }
}

#[test]
fn pull_help_exposes_update_and_integration_options_without_preview_or_abort() {
    let output = help(&["help", "pull"], &[]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    for option in [
        "--ref",
        "--answers-from",
        "--push",
        "--no-commit",
        "--message",
    ] {
        assert!(text.contains(option), "{text}");
    }
    assert!(!text.contains("--dry-run"), "{text}");
    assert!(!text.contains("--abort"), "{text}");
}

#[test]
fn switch_and_update_expose_opt_in_merge_without_changing_pull_options() {
    for command in ["switch", "update"] {
        let output = help(&[command, "--help"], &[]);
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.contains("--merge"), "{text}");
        assert!(text.contains("--answers-from"), "{text}");
        if command == "switch" {
            assert!(text.contains("<TEMPLATE>"), "{text}");
        }
    }
    let output = help(&["pull", "--merge"], &[]);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn help_uses_the_shared_color_environment_precedence() {
    for (env, colored) in [
        (vec![], false),
        (vec![("FORCE_COLOR", "1")], true),
        (vec![("CLICOLOR_FORCE", "1")], true),
        (vec![("FORCE_COLOR", "0")], false),
        (vec![("FORCE_COLOR", "false")], false),
        // A user who exports NO_COLOR keeps plain output, whatever else is set.
        (vec![("NO_COLOR", "1"), ("FORCE_COLOR", "1")], false),
        (vec![("NO_COLOR", "1"), ("CLICOLOR_FORCE", "1")], false),
        // An empty variable counts as unset, on either side.
        (vec![("NO_COLOR", ""), ("FORCE_COLOR", "1")], true),
        (vec![("FORCE_COLOR", "")], false),
        (vec![("CLICOLOR_FORCE", "")], false),
    ] {
        let out = help(&["help"], &env);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(has_color(&out.stdout), colored, "{env:?}: {out:?}");
    }
}

#[test]
fn explicit_color_overrides_the_environment_before_help_exits() {
    for args in [
        vec!["--color", "always", "help", "update"],
        vec!["--color=always", "--help"],
        vec!["--help", "--color", "always"],
        vec!["update", "--color", "always", "-h"],
        vec!["update", "-h", "--color=always"],
    ] {
        let out = help(&args, &[("NO_COLOR", "1")]);
        assert!(out.status.success(), "{args:?}: {out:?}");
        assert!(has_color(&out.stdout), "{args:?}: {out:?}");
    }
    let out = help(&["--color=never", "help"], &[("FORCE_COLOR", "1")]);
    assert!(out.status.success(), "{out:?}");
    assert!(!has_color(&out.stdout), "{out:?}");
}

#[test]
fn argument_errors_use_the_same_color_policy_and_exit_status() {
    for (args, env, colored) in [
        (vec!["unknown"], vec![("FORCE_COLOR", "1")], true),
        (vec!["--color=always", "unknown"], vec![], true),
        (
            vec!["--color=never", "unknown"],
            vec![("FORCE_COLOR", "1")],
            false,
        ),
        (vec!["--json", "unknown"], vec![("NO_COLOR", "1")], false),
    ] {
        let out = help(&args, &env);
        assert_eq!(out.status.code(), Some(2), "{out:?}");
        assert!(out.stdout.is_empty(), "{out:?}");
        assert_eq!(has_color(&out.stderr), colored, "{out:?}");
    }
}

#[test]
fn positional_tokens_and_option_values_do_not_select_colors() {
    for args in [
        vec!["--", "--color=always"],
        vec!["help", "--color=always"],
        vec!["render", "--answers-from=--color=always", "--help"],
    ] {
        let out = help(&args, &[]);
        assert!(!has_color(&out.stdout), "{args:?}: {out:?}");
        assert!(!has_color(&out.stderr), "{args:?}: {out:?}");
    }
}
