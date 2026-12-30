//! SHA-1 and SHA-256 repositories, alone and mixed, against real Git.
//!
//! See `docs/architecture/adr/062-object-formats.md`.

mod common;

use common::{Repo, Template, file_url, tpl};
use rstest::rstest;
use tpl::git::{GitBackend, GitError, LibGit2, ObjectFormat, Oid, cache::Access};
use tpl::provenance::{Provenance, Recorded};

const MANIFEST: &str =
    "name = 'demo'\n[questions.project_name]\ntype = 'string'\ndefault = 'acme'\n";

fn hex_len(format: &str) -> usize {
    if format == "sha256" { 64 } else { 40 }
}

/// Replace a repository's history with one commit in the wanted format.
fn reformat(repo: &Repo, format: &str) {
    std::fs::remove_dir_all(repo.path.join(".git")).unwrap();
    repo.git(&[
        "init",
        "-q",
        "-b",
        "main",
        &format!("--object-format={format}"),
    ]);
    for (key, value) in [
        ("user.name", "Test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.autocrlf", "false"),
        ("core.eol", "lf"),
    ] {
        repo.git(&["config", key, value]);
    }
    repo.commit_all("initial");
}

struct Pair {
    _dir: tempfile::TempDir,
    template: Template,
    project: Repo,
}

fn pair(template_format: &str, project_format: &str) -> Pair {
    let dir = tempfile::tempdir().unwrap();
    let template = Template::minimal(
        dir.path(),
        MANIFEST,
        &[("README.md.jinja", "# {{ project_name }}\n\none\n")],
    );
    reformat(&template.repo, template_format);
    let project = Repo::init_in(dir.path(), "project");
    project.write("NOTES.md", "notes\n");
    reformat(&project, project_format);
    Pair {
        _dir: dir,
        template,
        project,
    }
}

fn recorded(project: &Repo) -> Recorded {
    Provenance::parse(&project.commit_message("refs/tpl/template")).expect("provenance")
}

/// The whole cycle, with the template read in place and through the cache.
#[rstest]
fn a_project_follows_its_template_in_every_format_combination(
    #[values("sha1", "sha256")] template_format: &str,
    #[values("sha1", "sha256")] project_format: &str,
    #[values(false, true)] cached: bool,
) {
    let world = pair(template_format, project_format);
    let source = if cached {
        file_url(&world.template.repo.path)
    } else {
        world.template.source()
    };
    tpl(
        &world.project,
        &["init", &source, "--id", "template", "--defaults"],
    )
    .success();

    assert_eq!(
        world.project.rev_parse("refs/tpl/template").len(),
        hex_len(project_format)
    );
    let first = recorded(&world.project);
    let commit = first.revision.expect("recorded commit");
    assert_eq!(commit.to_hex().len(), hex_len(template_format));
    assert_eq!(commit.to_hex(), world.template.repo.rev_parse("HEAD"));

    world
        .template
        .repo
        .write("template/README.md.jinja", "# {{ project_name }}\n\ntwo\n")
        .commit_all("second");
    tpl(&world.project, &["--json", "status"]).code(2);
    let log = tpl(&world.project, &["--json", "log"]).success().json();
    assert_eq!(log["ok"], true);
    tpl(&world.project, &["update", "--defaults"]).success();
    tpl(&world.project, &["diff"]).success().says("two");
    tpl(&world.project, &["merge"]).success();
    assert!(world.project.read("README.md").contains("two"));

    world.project.write("README.md", "# acme\n\nthree\n");
    world.project.commit_all("local edit");
    tpl(&world.project, &["backport"]).success().says("three");
}

#[rstest]
fn pins_accept_full_and_abbreviated_ids(
    #[values("sha1", "sha256")] format: &str,
    #[values(false, true)] cached: bool,
) {
    let world = pair(format, format);
    let sha = world.template.repo.rev_parse("HEAD");
    let source = if cached {
        file_url(&world.template.repo.path)
    } else {
        world.template.source()
    };
    // Forty characters is the full SHA-1 id, and only a prefix of a SHA-256 one.
    for pin in [&sha[..], &sha[..12], &sha[..40]] {
        let project = Repo::init("project");
        tpl(
            &project,
            &[
                "init",
                &source,
                "--id",
                "template",
                "--defaults",
                "--ref",
                pin,
            ],
        )
        .success();
        assert_eq!(recorded(&project).revision.unwrap().to_hex(), sha);
    }
}

#[rstest]
fn a_child_extends_a_parent_of_the_other_format(
    #[values(("sha1", "sha256"), ("sha256", "sha1"))] formats: (&str, &str),
) {
    let dir = tempfile::tempdir().unwrap();
    let parent = Template::minimal(dir.path(), MANIFEST, &[("parent.txt", "parent\n")]);
    reformat(&parent.repo, formats.0);
    let pin = parent.repo.rev_parse("HEAD");
    let child = Repo::init_in(dir.path(), "child");
    child.write(
        "template.toml",
        &format!(
            "name = 'child'\n[extends]\nsource = '{}'\nrev = '{pin}'\n",
            parent.declared_source()
        ),
    );
    child.write("template/child.txt", "child\n");
    reformat(&child, formats.1);
    let project = Repo::init("project");

    tpl(
        &project,
        &["init", &child.path.to_string_lossy(), "--defaults"],
    )
    .success();

    assert_eq!(project.read("parent.txt"), "parent\n");
    assert_eq!(project.read("child.txt"), "child\n");
    let message = project.commit_message("refs/tpl/child");
    assert!(message.contains("Template-Extends: "), "{message}");

    // The trailer holds a full id, so its length depends on the parent's own format.
    project.write("parent.txt", "edited\n");
    project.commit_all("local edit");
    tpl(&project, &["backport"]).success().says("edited");
}

#[rstest]
fn rendered_refs_travel_between_repositories_of_one_format(
    #[values("sha1", "sha256")] format: &str,
) {
    let world = pair(format, format);
    let dir = tempfile::tempdir().unwrap();
    let bare = dir.path().join("origin.git");
    world.project.git(&[
        "init",
        "-q",
        "--bare",
        &format!("--object-format={format}"),
        &bare.to_string_lossy(),
    ]);
    world
        .project
        .git(&["remote", "add", "origin", &file_url(&bare)]);
    tpl(
        &world.project,
        &["init", &world.template.source(), "--defaults"],
    )
    .success();
    let tip = world.project.rev_parse("refs/tpl/template");

    tpl(&world.project, &["push"]).success();
    world
        .project
        .git(&["update-ref", "-d", "refs/tpl/template"]);
    tpl(&world.project, &["fetch"]).success();

    // Fetching never adopts the local ref: the copy lands in remote tracking.
    let fetched = world.project.git(&[
        "for-each-ref",
        "--format=%(objectname)",
        "refs/remotes/origin",
    ]);
    assert_eq!(fetched, tip);
}

#[rstest]
fn a_cached_full_commit_works_offline(#[values("sha1", "sha256")] format: &str) {
    let world = pair(format, format);
    let url = file_url(&world.template.repo.path);
    let sha = world.template.repo.rev_parse("HEAD");
    let root = tempfile::tempdir().unwrap();
    drop(
        Access::new(Some(root.path().into()), false)
            .acquire(&url, Some(&sha), false)
            .unwrap(),
    );

    let cached = Access::new(Some(root.path().into()), true)
        .acquire(&url, Some(&sha), false)
        .unwrap();

    assert_eq!(cached.revision.to_hex(), sha);
    assert_eq!(cached.repo.object_format().hex_len(), hex_len(format));
}

#[test]
fn a_source_that_changes_format_is_refused_until_its_cache_is_cleared() {
    let world = pair("sha1", "sha1");
    let url = file_url(&world.template.repo.path);
    tpl(
        &world.project,
        &["init", &url, "--id", "template", "--defaults"],
    )
    .success();
    // Different content too: an identical rendering records no new commit.
    world
        .template
        .repo
        .write("template/README.md.jinja", "two\n");
    reformat(&world.template.repo, "sha256");

    let failed = tpl(&world.project, &["--json", "update", "--defaults"]).failure();
    assert_eq!(failed.error_code(), "tpl::git::object_format");

    tpl(&world.project, &["cache", "clear", &url]).success();
    tpl(&world.project, &["update", "--defaults"]).success();
    assert_eq!(
        recorded(&world.project).revision.unwrap().to_hex().len(),
        64
    );
}

#[rstest]
fn an_id_of_the_other_format_never_reaches_libgit2(#[values("sha1", "sha256")] format: &str) {
    let repo = Repo::init("project");
    repo.write("file", "x\n");
    reformat(&repo, format);
    let backend = LibGit2::open(&repo.path).unwrap();
    let foreign = Oid::zero(if format == "sha1" {
        ObjectFormat::Sha256
    } else {
        ObjectFormat::Sha1
    });

    assert!(backend.read_blob(foreign).is_err());
    assert!(backend.commit_tree(foreign).is_err());
    assert_eq!(backend.commit_tree_if_exists(foreign).unwrap(), None);
    assert!(!backend.complete_commit(foreign).unwrap());
}

/// libgit2 2.0 refreshes stale index stat data unless told not to.
#[rstest]
fn update_leaves_the_index_bytes_alone(#[values("sha1", "sha256")] format: &str) {
    let world = pair(format, format);
    tpl(
        &world.project,
        &["init", &world.template.source(), "--defaults"],
    )
    .success();
    // Same content, newer timestamp: exactly what a refresh would rewrite.
    let notes = std::fs::File::options()
        .write(true)
        .open(world.project.path.join("NOTES.md"))
        .unwrap();
    notes
        .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60))
        .unwrap();
    drop(notes);
    let index = world.project.path.join(".git/index");
    let before = std::fs::read(&index).unwrap();

    tpl(&world.project, &["update", "--defaults"]).success();

    assert_eq!(std::fs::read(&index).unwrap(), before);
}

#[test]
fn a_repository_that_cannot_be_opened_is_not_reported_as_missing() {
    let repo = Repo::init("project");
    let config = repo.path.join(".git/config");
    let mut text = std::fs::read_to_string(&config).unwrap();
    text.push_str("[core]\n\trepositoryformatversion = 1\n[extensions]\n\tobjectformat = sha999\n");
    std::fs::write(&config, &text).unwrap();

    assert!(matches!(
        LibGit2::discover(&repo.path),
        Err(GitError::OpenRepository { .. })
    ));
    let failed = tpl(
        &repo,
        &["--json", "init", "unused", "--create", "--defaults"],
    )
    .failure();
    assert_eq!(failed.error_code(), "tpl::git::open_repository");
    assert_eq!(std::fs::read_to_string(&config).unwrap(), text);
}

#[test]
fn create_keeps_sha1_as_the_default() {
    let world = pair("sha256", "sha1");
    let destination = world.project.path.parent().unwrap().join("created");
    // The new repository has no identity of its own yet.
    let global = world.project.config_home().join("git");
    std::fs::create_dir_all(&global).unwrap();
    std::fs::write(
        global.join("config"),
        "[user]\n\tname = Test\n\temail = test@example.invalid\n",
    )
    .unwrap();

    tpl(
        &world.project,
        &[
            "init",
            &world.template.source(),
            &destination.to_string_lossy(),
            "--create",
            "--defaults",
            "--no-merge",
        ],
    )
    .success();

    let backend = LibGit2::open(&destination).unwrap();
    assert_eq!(backend.object_format(), ObjectFormat::Sha1);
}

/// The one place a template's commit id is written into project configuration.
#[rstest]
fn a_composed_module_is_locked_and_reread_in_either_format(
    #[values("sha1", "sha256")] format: &str,
) {
    let dir = tempfile::tempdir().unwrap();
    let module = Template::minimal(
        dir.path(),
        "name = 'module'\n[questions.module_name]\ntype = 'string'\n\
         [questions.module_path]\ntype = 'string'\n",
        &[("{{ module_path }}/module.txt.jinja", "{{ module_name }}\n")],
    );
    reformat(&module.repo, format);
    let sha = module.repo.rev_parse("HEAD");
    let parent = Repo::init_in(dir.path(), "parent");
    parent.write(
        "template.toml",
        &format!(
            "name = 'parent'\n[questions.modules]\ntype = 'list'\ndefault = []\n\
             [[compose]]\nsource = '{}'\nref = 'main'\nfrom = 'modules'\n",
            module.declared_source()
        ),
    );
    parent.write("template/README.md", "parent\n");
    parent.commit_all("initial parent");
    let project = Repo::init("project");

    tpl(
        &project,
        &[
            "init",
            &parent.path.to_string_lossy(),
            "--defaults",
            "--answer",
            "modules=[\"jira\"]",
        ],
    )
    .success();

    let config = project.read(".config/git.tpl.toml");
    assert!(config.contains(&sha), "{config}");
    tpl(&project, &["update", "--defaults"]).success();
    assert_eq!(project.read(".config/git.tpl.toml"), config);
}
