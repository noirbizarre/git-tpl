//! Bootstrapping a template needs only a directory, not a Git repository.

mod common;

use std::fs;

use common::{Repo, tpl_outside};

#[test]
fn a_new_template_has_a_minimal_valid_schema_associated_manifest() {
    let root = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    let directory = root.path().join("my-template");
    fs::create_dir(&directory).unwrap();
    fs::write(directory.join("keep.txt"), "existing content").unwrap();

    let out = tpl_outside(&directory, config.path(), &["new"]).success();
    assert!(out.stdout.is_empty());
    assert!(out.stderr.contains("template.toml"));
    let text = fs::read_to_string(directory.join("template.toml")).unwrap();
    assert_eq!(
        text,
        "#:schema https://noirbizarre.github.io/git-tpl/schema/template.schema.json\n\nname = \"my-template\"\n"
    );
    let manifest = tpl::Manifest::parse(&text, "template.toml").unwrap();
    assert_eq!(manifest.name, "my-template");
    assert_eq!(manifest.root, "template");
    assert_eq!(fs::read_dir(&directory).unwrap().count(), 2);
    assert_eq!(
        fs::read_to_string(directory.join("keep.txt")).unwrap(),
        "existing content"
    );
}

#[test]
fn existing_manifests_and_repeated_invocations_preserve_every_byte() {
    let directory = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    let path = directory.path().join("template.toml");
    tpl_outside(directory.path(), config.path(), &["new"]).success();
    let generated = fs::read(&path).unwrap();
    tpl_outside(directory.path(), config.path(), &["new"]).code(1);
    assert_eq!(fs::read(&path).unwrap(), generated);

    // Non-TOML bytes prove that refusal does not depend on parsing the file.
    let original = b"# keep my formatting\r\n\xff";
    fs::write(&path, original).unwrap();
    let out = tpl_outside(
        directory.path(),
        config.path(),
        &["--json", "--quiet", "new"],
    )
    .code(1);
    assert_eq!(out.error_code(), "tpl::ops::manifest_exists");
    assert_eq!(out.json()["ok"], false);
    assert!(
        out.json()["error"]["help"]
            .as_str()
            .unwrap()
            .contains("existing manifest")
    );
    assert!(out.stderr.is_empty());
    assert_eq!(fs::read(&path).unwrap(), original);
    let human = tpl_outside(directory.path(), config.path(), &["--quiet", "new"]).code(1);
    assert!(human.stderr.contains("tpl::ops::manifest_exists"));
}

#[test]
fn quiet_suppresses_prose_but_not_the_json_success_payload() {
    let root = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    for json in [false, true] {
        let directory = root.path().join(if json {
            "json-template"
        } else {
            "quiet-template"
        });
        fs::create_dir(&directory).unwrap();
        let args = if json {
            vec!["new", "--quiet", "--json"]
        } else {
            vec!["new", "--quiet"]
        };
        let out = tpl_outside(&directory, config.path(), &args).success();
        assert!(out.stderr.is_empty());
        if json {
            assert_eq!(
                out.json(),
                serde_json::json!({"ok": true, "path": "template.toml", "name": "json-template"})
            );
        } else {
            assert!(out.stdout.is_empty());
        }
    }
}

#[test]
fn directory_names_round_trip_through_toml_without_normalization() {
    let root = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    let names = [
        "a template été",
        #[cfg(unix)]
        "quotes\" and \\slashes\nand a newline",
    ];
    for name in names {
        let directory = root.path().join(name);
        fs::create_dir(&directory).unwrap();
        let out = tpl_outside(&directory, config.path(), &["new", "--json"]).success();
        assert_eq!(out.json()["name"], name);
        let manifest = fs::read_to_string(directory.join("template.toml")).unwrap();
        assert_eq!(
            tpl::Manifest::parse(&manifest, "template.toml")
                .unwrap()
                .name,
            name
        );
    }
}

#[test]
fn a_directory_at_the_manifest_path_is_not_replaced() {
    let directory = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    let path = directory.path().join("template.toml");
    fs::create_dir(&path).unwrap();
    fs::write(path.join("keep"), "original").unwrap();
    let out = tpl_outside(directory.path(), config.path(), &["new", "--json"]).code(1);
    assert_eq!(out.error_code(), "tpl::ops::manifest_exists");
    assert_eq!(fs::read_to_string(path.join("keep")).unwrap(), "original");
}

#[cfg(unix)]
#[test]
fn existing_and_dangling_manifest_symlinks_are_never_followed() {
    let directory = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    let target = directory.path().join("target");
    let path = directory.path().join("template.toml");
    std::os::unix::fs::symlink(&target, &path).unwrap();
    for exists in [false, true] {
        if exists {
            fs::write(&target, "original").unwrap();
        }
        let out = tpl_outside(directory.path(), config.path(), &["new", "--json"]).code(1);
        assert_eq!(out.error_code(), "tpl::ops::manifest_exists");
        assert_eq!(fs::read_link(&path).unwrap(), target);
        assert_eq!(target.exists(), exists);
        if exists {
            assert_eq!(fs::read_to_string(&target).unwrap(), "original");
        }
    }
}

#[test]
fn a_repository_subdirectory_is_used_instead_of_the_repository_root() {
    let repo = Repo::init("project");
    let directory = repo.path.join("my-template");
    fs::create_dir(&directory).unwrap();
    tpl_outside(&directory, repo.config_home(), &["new"]).success();
    assert!(directory.join("template.toml").is_file());
    assert!(!repo.path.join("template.toml").exists());
}

#[test]
fn help_does_not_create_a_manifest() {
    let directory = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    for args in [["help", "new"], ["new", "--help"]] {
        let out = tpl_outside(directory.path(), config.path(), &args).success();
        assert!(out.stdout.contains("Usage: git tpl new"));
        assert!(!directory.path().join("template.toml").exists());
    }
}
