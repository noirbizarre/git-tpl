//! `[extends]` — template inheritance, end to end.
//!
//! See `docs/architecture/adr/034-template-inheritance.md`.

mod common;

use common::{Repo, Template, tpl, tpl_outside};

#[test]
fn a_leaf_cannot_weaken_its_ancestors_minimum_version() {
    let dir = tempfile::tempdir().unwrap();
    let parent = base(dir.path());
    parent
        .repo
        .write(
            "template.toml",
            &format!(
                "minimum_version = '{}'\n{BASE_MANIFEST}",
                common::future_version()
            ),
        )
        .commit_all("require newer engine");
    let child = child_pinned_to(&parent, &parent.repo.rev_parse("HEAD"));
    let original = child.repo.read("template.toml");
    for prefix in ["minimum_version = '0.0.0'\n", ""] {
        child
            .repo
            .write("template.toml", &format!("{prefix}{original}"));
        child.repo.commit_all("set leaf minimum");
        let scratch = Scratch::new();
        assert_eq!(
            scratch
                .run(&["--json", "questions", &child.source()])
                .failure()
                .error_code(),
            "tpl::resolve::minimum_version"
        );
    }
}

#[test]
fn file_policies_inherit_by_key_and_nearer_overrides_apply_only_before_capture() {
    for override_policy in [false, true] {
        let world = common::World::with_template(
            "name = 'base'\n[files]\n'asset' = { once = true }\n",
            &[("asset.jinja", "base\n"), ("keep", "keep\n")],
        );
        let extra = if override_policy {
            "[files]\n'asset' = { once = false }\n"
        } else {
            ""
        };
        let child = Template::extending(
            "child",
            &world.template,
            "base-v1",
            extra,
            &[("asset.jinja", "child\n")],
        );
        tpl(&world.project, &["init", &child.source(), "--defaults"]).success();
        child.repo.write("template/asset.jinja", "changed\n");
        child.repo.commit_all("change overriding source");
        tpl(&world.project, &["update", "--defaults"]).success();
        assert_eq!(
            world.project.git(&["show", "refs/tpl/child:asset"]),
            if override_policy { "changed" } else { "child" }
        );
        child.repo.remove("template/asset.jinja");
        let manifest = child.repo.read("template.toml").replace(
            "rev = \"base-v1\"",
            "rev = \"base-v1\"\nremove = ['template/asset.jinja']",
        );
        child.repo.write("template.toml", &manifest);
        child.repo.commit_all("remove inherited source");
        tpl(&world.project, &["update", "--defaults"]).success();
        let entry = world.project.git(&["ls-tree", "refs/tpl/child", "asset"]);
        assert_eq!(entry.is_empty(), override_policy);
    }
}

/// A scratch directory that is deliberately not a repository, for the
/// project-free `render`/`questions`/`context` commands.
struct Scratch {
    dir: tempfile::TempDir,
    config: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().expect("tempdir"),
            config: tempfile::tempdir().expect("config dir"),
        }
    }

    fn run(&self, args: &[&str]) -> common::Output {
        tpl_outside(self.dir.path(), self.config.path(), args)
    }

    fn json(&self, args: &[&str]) -> serde_json::Value {
        let mut full = vec!["--json"];
        full.extend_from_slice(args);
        self.run(&full).success().json()
    }

    fn out(&self) -> std::path::PathBuf {
        self.dir.path().join("out")
    }

    fn render(&self, source: &str) -> common::Output {
        self.run(&[
            "render",
            source,
            "--output",
            self.out().to_str().unwrap(),
            "--defaults",
        ])
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.out().join(path))
            .unwrap_or_else(|e| panic!("read {path}: {e}"))
    }
}

/// A base template with two questions, one file, and a computed value.
const BASE_MANIFEST: &str = r#"
name = "base"
description = "The shared base"

[questions.project_name]
type = "string"
prompt = "Project name"
default = "demo"

[questions.license]
type = "choice"
prompt = "License"
choices = ["MIT", "Apache-2.0"]
default = "MIT"

[computed]
package_name = "{{ project_name | lower }}"
"#;

const BASE_FILES: &[(&str, &str)] = &[
    (
        "README.md.jinja",
        "# {{ project_name }}\n\nLicense: {{ license }}\n",
    ),
    (".github/workflows/ci.yml.jinja", "name: CI\n# from base\n"),
];

fn base(dir: &std::path::Path) -> Template {
    Template::with_shared(dir, BASE_MANIFEST, BASE_FILES, &[])
}

#[test]
fn hexadecimal_branches_never_supply_missing_pins_or_override_real_object_prefixes() {
    let dir = tempfile::tempdir().unwrap();
    let parent = base(dir.path());
    let original = parent.repo.rev_parse("HEAD");
    parent.repo.write("template/marker", "moved branch\n");
    parent.repo.commit_all("move parent");
    for reference in ["deadbeefdeadbeefdeadbeefdeadbeefdeadbeef", &original[..7]] {
        parent.repo.git(&["branch", reference]);
        let child = child_pinned_to(&parent, reference);
        let scratch = Scratch::new();
        if reference == &original[..7] {
            scratch.render(&child.source()).success();
            assert!(!scratch.out().join("marker").exists());
        } else {
            scratch
                .render(&child.source())
                .failure()
                .says("could not resolve");
        }
    }
}

#[test]
fn full_commit_pins_cannot_be_redirected_by_hexadecimal_tags() {
    let dir = tempfile::tempdir().unwrap();
    let parent = base(dir.path());
    let original = parent.repo.rev_parse("HEAD");
    parent.repo.write("template/marker", "tag target only\n");
    parent.repo.commit_all("move parent");
    parent.repo.git(&["tag", &original]);
    let child = child_pinned_to(&parent, &original);
    let scratch = Scratch::new();
    scratch.render(&child.source()).success();
    assert!(!scratch.out().join("marker").exists());

    // Explicit tag selection still names the tag, rather than the hexadecimal object.
    let child = child_pinned_to(&parent, &format!("refs/tags/{original}"));
    let scratch = Scratch::new();
    scratch.render(&child.source()).success();
    assert!(scratch.out().join("marker").exists());

    let missing = "deadbeefdeadbeefdeadbeefdeadbeefdeadbeef";
    parent.repo.git(&["tag", missing]);
    let child = child_pinned_to(&parent, missing);
    Scratch::new()
        .render(&child.source())
        .failure()
        .says("could not resolve");
}

#[test]
fn ancestor_tags_win_branch_collisions_and_noncommit_pins_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let parent = base(dir.path());
    parent.repo.git(&["tag", "v1.0.0"]);
    parent.repo.write("template/marker", "branch only\n");
    parent.repo.commit_all("move parent");
    parent.repo.git(&["branch", "v1.0.0"]);
    for reference in ["v1.0.0", "refs/tags/v1.0.0"] {
        let child = child_pinned_to(&parent, reference);
        let scratch = Scratch::new();
        scratch.render(&child.source()).success();
        assert!(!scratch.out().join("marker").exists());
    }
    let blob = parent.repo.rev_parse("HEAD:template/marker");
    parent.repo.git(&["tag", "not-a-commit", &blob]);
    for reference in [blob.as_str(), &blob[..7], "not-a-commit"] {
        let child = child_pinned_to(&parent, reference);
        Scratch::new()
            .render(&child.source())
            .failure()
            .says("could not resolve");
    }
}

/// Unlike the usual fixture, preserve the parent's refs so a branch cannot be
/// accidentally turned into a tag by fixture setup.
fn child_pinned_to(parent: &Template, reference: &str) -> Template {
    let repo = Repo::init("pinned-child");
    repo.write(
        "template.toml",
        &format!(
            "name = 'child'\n[extends]\nsource = '{}'\nrev = '{reference}'\n",
            parent.declared_source()
        ),
    );
    repo.commit_all("declare parent pin");
    Template { repo }
}

/// The acceptance criterion in issue #28, almost verbatim: a child overriding
/// one question and one file renders a tree identical to the parent's except
/// in those two places, deterministically.
#[test]
fn a_child_overriding_one_question_and_one_file_matches_the_parent_elsewhere() {
    let dir = tempfile::tempdir().unwrap();
    let parent = base(dir.path());
    let child = Template::extending(
        "child",
        &parent,
        "v1.0.0",
        r#"
        [questions.license]
        type = "choice"
        prompt = "License"
        choices = ["MIT", "Apache-2.0"]
        default = "Apache-2.0"
        "#,
        &[(
            "README.md.jinja",
            "# {{ project_name }}\n\nOverridden license: {{ license }}\n",
        )],
    );

    let scratch = Scratch::new();
    scratch.render(&child.source()).success();

    // Overridden in the child.
    assert_eq!(
        scratch.read("README.md"),
        "# demo\n\nOverridden license: Apache-2.0\n"
    );
    // Untouched: inherited from the parent, unchanged.
    assert_eq!(
        scratch.read(".github/workflows/ci.yml"),
        "name: CI\n# from base\n"
    );

    // Deterministic: rendering twice produces the same bytes.
    let out2 = dir.path().join("out2");
    scratch
        .run(&[
            "render",
            &child.source(),
            "--output",
            out2.to_str().unwrap(),
            "--defaults",
        ])
        .success();
    assert_eq!(
        std::fs::read(scratch.out().join(".github/workflows/ci.yml")).unwrap(),
        std::fs::read(out2.join(".github/workflows/ci.yml")).unwrap()
    );
}

/// A template with no `[extends]` is unaffected -- the chain-of-one identity.
#[test]
fn a_template_with_no_extends_renders_exactly_as_before() {
    let dir = tempfile::tempdir().unwrap();
    let parent = base(dir.path());
    let scratch = Scratch::new();

    scratch.render(&parent.source()).success();

    assert_eq!(scratch.read("README.md"), "# demo\n\nLicense: MIT\n");
}

/// Ancestor questions come first, in ancestor order, then the child's own new
/// ones.
#[test]
fn ancestor_questions_come_before_the_new_ones_the_child_adds() {
    let dir = tempfile::tempdir().unwrap();
    let parent = base(dir.path());
    let child = Template::extending(
        "child",
        &parent,
        "v1.0.0",
        r#"
        [questions.extra]
        type = "string"
        default = "x"
        "#,
        &[],
    );

    let scratch = Scratch::new();
    let json = scratch.json(&["questions", &child.source()]);
    let names: Vec<String> = json["questions"]
        .as_array()
        .expect("questions")
        .iter()
        .map(|q| q["name"].as_str().unwrap().to_string())
        .collect();

    assert_eq!(names, ["project_name", "license", "extra"]);
}

/// An overridden question keeps the parent's position -- inserting an
/// override must not reshuffle the prompt sequence.
#[test]
fn an_overridden_question_keeps_the_parents_position() {
    let dir = tempfile::tempdir().unwrap();
    let parent = base(dir.path());
    let child = Template::extending(
        "child",
        &parent,
        "v1.0.0",
        r#"
        [questions.project_name]
        type = "string"
        prompt = "Project name (overridden)"
        default = "overridden"
        "#,
        &[],
    );

    let scratch = Scratch::new();
    let json = scratch.json(&["questions", &child.source()]);
    let names: Vec<String> = json["questions"]
        .as_array()
        .expect("questions")
        .iter()
        .map(|q| q["name"].as_str().unwrap().to_string())
        .collect();

    // Still first, not moved to the end for having been redeclared.
    assert_eq!(names, ["project_name", "license"]);
}

/// `[data]` and `[computed]` merge by name too, the same rule as `[questions]`.
#[test]
fn data_and_computed_merge_by_name_across_the_chain() {
    let dir = tempfile::tempdir().unwrap();
    let parent = Template::with_shared(
        dir.path(),
        r#"
        name = "base"

        [data.licenses]
        source = "data/licenses.toml"

        [questions.project_name]
        type = "string"
        default = "demo"

        [computed]
        package_name = "{{ project_name | lower }}"
        "#,
        &[(
            "out.txt.jinja",
            "{{ package_name }} / {{ data.licenses.ids | join(',') }}\n",
        )],
        &[("data/licenses.toml", "ids = [\"MIT\"]\n")],
    );
    let child = Template::extending("child", &parent, "v1.0.0", "", &[]);

    let scratch = Scratch::new();
    scratch.render(&child.source()).success();
    assert_eq!(scratch.read("out.txt"), "demo / MIT\n");
}

/// A leaf overriding a data source by name reads its own file, not the
/// parent's.
#[test]
fn a_leaf_overriding_a_data_source_reads_its_own_file() {
    let dir = tempfile::tempdir().unwrap();
    let parent = Template::with_shared(
        dir.path(),
        r#"
        name = "base"
        [data.licenses]
        source = "data/licenses.toml"
        "#,
        &[("out.txt.jinja", "{{ data.licenses.ids | join(',') }}\n")],
        &[("data/licenses.toml", "ids = [\"MIT\"]\n")],
    );
    let child = Template::extending(
        "child",
        &parent,
        "v1.0.0",
        r#"
        [data.licenses]
        source = "data/licenses.toml"
        "#,
        &[],
    );
    child
        .repo
        .write("data/licenses.toml", "ids = [\"Apache-2.0\"]\n");
    child.repo.commit_all("feat: override licenses data");

    let scratch = Scratch::new();
    scratch.render(&child.source()).success();
    assert_eq!(scratch.read("out.txt"), "Apache-2.0\n");
}

/// `remove` drops an inherited file from the merge.
#[test]
fn remove_drops_an_inherited_file() {
    let dir = tempfile::tempdir().unwrap();
    let parent = base(dir.path());
    let child = Template::extending(
        "child",
        &parent,
        "v1.0.0",
        r#"remove = ["template/.github/workflows/ci.yml.jinja"]"#,
        &[],
    );

    let scratch = Scratch::new();
    scratch.render(&child.source()).success();

    assert!(scratch.read("README.md").starts_with("# demo"));
    assert!(!scratch.out().join(".github/workflows/ci.yml").exists());
}

/// `remove` naming a path the parent does not have is an error.
#[test]
fn remove_of_a_path_the_parent_does_not_have_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let parent = base(dir.path());
    let child = Template::extending(
        "child",
        &parent,
        "v1.0.0",
        r#"remove = ["template/does-not-exist.txt"]"#,
        &[],
    );

    let scratch = Scratch::new();
    let output = scratch.run(&[
        "--json",
        "render",
        &child.source(),
        "--output",
        scratch.out().to_str().unwrap(),
        "--defaults",
    ]);
    assert_eq!(output.error_code(), "tpl::extends::remove_missing");
}

/// A parent pinned to a branch, rather than a tag or a commit, is rejected.
#[test]
fn an_unpinned_parent_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let parent = base(dir.path());
    let child = Repo::init_in(dir.path(), "child");
    child.write("template/dummy.txt", "x");
    child.write(
        "template.toml",
        &format!(
            "name = \"child\"\n\n[extends]\nsource = \"{}\"\nrev = \"main\"\n",
            common::local_toml_path(&parent.repo.path)
        ),
    );
    child.commit_all("feat: initial child template");

    let scratch = Scratch::new();
    let source = child.path.to_string_lossy().into_owned();
    let output = scratch.run(&[
        "--json",
        "render",
        &source,
        "--output",
        scratch.out().to_str().unwrap(),
        "--defaults",
    ]);
    assert_eq!(output.error_code(), "tpl::extends::unpinned");
}

/// A parent pinned to a raw commit SHA -- not a tag -- is accepted.
#[test]
fn a_parent_pinned_to_a_commit_sha_is_accepted() {
    let dir = tempfile::tempdir().unwrap();
    let parent = base(dir.path());
    let sha = parent.repo.rev_parse("HEAD");
    let child = Repo::init_in(dir.path(), "child");
    child.write("template/dummy.txt", "x");
    child.write(
        "template.toml",
        &format!(
            "name = \"child\"\n\n[extends]\nsource = \"{}\"\nrev = \"{sha}\"\n",
            common::local_toml_path(&parent.repo.path)
        ),
    );
    child.commit_all("feat: initial child template");

    let scratch = Scratch::new();
    scratch.render(&child.path.to_string_lossy()).success();
    assert!(scratch.read("README.md").starts_with("# demo"));
}

/// A chain that revisits a template it has already resolved is rejected up
/// front, by name.
#[test]
fn a_cyclic_chain_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let repo = Repo::init_in(dir.path(), "template");
    repo.write("template.toml", "name = \"a\"\n");
    repo.write("template/dummy.txt", "x");
    repo.commit_all("feat: v1, no extends");
    repo.git(&["tag", "v1"]);

    // Not a raw `to_string_lossy()`: on Windows its backslashes would be read
    // as TOML escape sequences once embedded in the `template.toml` below.
    let source = common::local_toml_path(&repo.path);
    repo.write(
        "template.toml",
        &format!("name = \"a\"\n\n[extends]\nsource = \"{source}\"\nrev = \"v1\"\n"),
    );
    repo.commit_all("feat: v2, extends v1");
    repo.git(&["tag", "v2"]);

    // Move `v1` to point at `v2`'s own commit, so resolving `v2`'s
    // `[extends]` (`rev = "v1"`) now resolves back to `v2` itself -- the
    // simplest genuine cycle, without a second repository.
    repo.git(&["tag", "-f", "v1", "v2"]);

    let scratch = Scratch::new();
    let output = scratch.run(&[
        "--json",
        "render",
        &source,
        "--ref",
        "v2",
        "--output",
        scratch.out().to_str().unwrap(),
        "--defaults",
    ]);
    assert_eq!(output.error_code(), "tpl::extends::cycle");
}

/// A chain deeper than the limit is rejected.
#[test]
fn a_chain_deeper_than_the_limit_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let mut current = Template::with_shared(
        dir.path(),
        "name = \"layer0\"\n",
        &[("dummy.txt", "x")],
        &[],
    );

    // 9 ancestors above the leaf is one past the limit of 8.
    for i in 1..=9 {
        let name = format!("layer{i}");
        current = Template::extending(&name, &current, "v1", "", &[("dummy.txt", "x")]);
    }

    let scratch = Scratch::new();
    let output = scratch.run(&[
        "--json",
        "render",
        &current.source(),
        "--output",
        scratch.out().to_str().unwrap(),
        "--defaults",
    ]);
    assert_eq!(output.error_code(), "tpl::extends::depth");
}

/// A name declared as a question by one layer and a computed value by another
/// is rejected, once the chain is merged.
#[test]
fn a_cross_layer_kind_collision_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let parent = Template::with_shared(
        dir.path(),
        r#"
        name = "base"
        [questions.shared]
        type = "string"
        default = "x"
        "#,
        &[("dummy.txt", "x")],
        &[],
    );
    let child = Template::extending(
        "child",
        &parent,
        "v1.0.0",
        r#"
        [computed]
        shared = "{{ 1 }}"
        "#,
        &[("dummy.txt", "x")],
    );

    let scratch = Scratch::new();
    let output = scratch.run(&[
        "--json",
        "render",
        &child.source(),
        "--output",
        scratch.out().to_str().unwrap(),
        "--defaults",
    ]);
    assert_eq!(output.error_code(), "tpl::manifest::extends_kind_collision");
}

/// A bare partial reference resolves to the nearest layer's own declaration,
/// and `parent:` reaches the one it shadowed.
#[test]
fn parent_prefix_reaches_the_shadowed_partial() {
    let dir = tempfile::tempdir().unwrap();
    let parent = Template::with_shared(
        dir.path(),
        "name = \"base\"\n",
        &[("uses.txt.jinja", "{% include \"macros.jinja\" %}\n")],
        &[("macros.jinja", "from the base")],
    );
    let child = Template::extending(
        "child",
        &parent,
        "v1.0.0",
        "",
        &[(
            "both.txt.jinja",
            "bare: {% include \"macros.jinja\" %}\nparent: {% include \"parent:macros.jinja\" %}\n",
        )],
    );
    child.repo.write("macros.jinja", "from the child");
    child.repo.commit_all("feat: add child macro");

    let scratch = Scratch::new();
    scratch.render(&child.source()).success();

    // Bare `uses.txt`, inherited unmodified from the parent, still resolves
    // within the merged namespace -- the nearest (child's own) declaration.
    assert_eq!(scratch.read("uses.txt"), "from the child\n");
    assert_eq!(
        scratch.read("both.txt"),
        "bare: from the child\nparent: from the base\n"
    );
}

/// The everyday pattern: a parent declares a base with `{% block %}`s, a
/// child that has no partial of its own by that name just `{% extends %}`
/// it -- the parent's declaration is the only, and therefore nearest, one,
/// so no `parent:` prefix is needed. `{{ super() }}` proves a block can
/// extend the parent's content across the chain, not just replace it.
#[test]
fn a_child_page_bare_extends_a_parent_only_base() {
    let dir = tempfile::tempdir().unwrap();
    let parent = Template::with_shared(
        dir.path(),
        "name = \"base\"\n",
        &[("dummy.txt", "x")],
        &[(
            "base.html.jinja",
            "{% block title %}Default title{% endblock %}\n\
             {% block content %}Default content{% endblock %}\n",
        )],
    );
    let child = Template::extending(
        "child",
        &parent,
        "v1.0.0",
        "",
        &[(
            "page.html.jinja",
            "{% extends \"base.html.jinja\" %}\n\
             {% block title %}Overridden title{% endblock %}\n\
             {% block content %}{{ super() }} + more{% endblock %}\n",
        )],
    );

    let scratch = Scratch::new();
    scratch.render(&child.source()).success();

    assert_eq!(
        scratch.read("page.html"),
        "Overridden title\nDefault content + more\n"
    );
}

/// The ADR-012/034 "trap" `parent:` exists for: the child declares its own
/// `base.html.jinja` too (shadowing the parent's for a bare reference), and
/// that shadow itself reaches the parent's original with `parent:` -- one
/// hop out from wherever the reference is written, not from the leaf. A
/// three-layer `super()` chain (parent's original, the child's own shadow,
/// the child's page) proves both hops resolve to the right file.
#[test]
fn a_child_own_shadow_reaches_the_parents_base_with_the_prefix() {
    let dir = tempfile::tempdir().unwrap();
    let parent = Template::with_shared(
        dir.path(),
        "name = \"base\"\n",
        &[("dummy.txt", "x")],
        &[(
            "base.html.jinja",
            "{% block content %}Default content{% endblock %}\n",
        )],
    );
    let child = Template::extending(
        "child",
        &parent,
        "v1.0.0",
        "",
        &[(
            "page.html.jinja",
            "{% extends \"base.html.jinja\" %}\n\
             {% block content %}{{ super() }} + page layer{% endblock %}\n",
        )],
    );
    // The child's own shadow of `base.html.jinja` -- outside the render
    // root, exactly like the parent's, so it is a partial too, and it wins
    // the bare name for anything else in the child's own tree.
    child.repo.write(
        "base.html.jinja",
        "{% extends \"parent:base.html.jinja\" %}\n\
         {% block content %}{{ super() }} + child layer{% endblock %}\n",
    );
    child
        .repo
        .commit_all("feat: add the child's own shadow base");

    let scratch = Scratch::new();
    scratch.render(&child.source()).success();

    assert_eq!(
        scratch.read("page.html"),
        "Default content + child layer + page layer\n"
    );
}

/// The whole ancestor chain is recorded in the rendered commit, nearest
/// parent first, and `git tpl status` can read it back — both directly, via
/// its own `renderedExtends` field, and via the raw trailers underneath it.
#[test]
fn the_rendered_commit_records_the_whole_ancestor_chain() {
    let dir = tempfile::tempdir().unwrap();
    let grandparent = Template::with_shared(
        dir.path(),
        "name = \"grandparent\"\n",
        &[("dummy.txt", "x")],
        &[],
    );
    let parent = Template::extending("parent", &grandparent, "v1.0.0", "", &[("dummy.txt", "x")]);
    let child = Template::extending("child", &parent, "v1.0.0", "", &[("dummy.txt", "x")]);

    let project = Repo::init_in(dir.path(), "project");
    project.write("NOTES.md", "notes\n");
    project.commit_all("chore: initial commit");

    tpl(&project, &["init", &child.source(), "--defaults"]).success();

    let status = tpl(&project, &["--json", "status"]).success().json();
    let ref_name = status["ref"].as_str().expect("ref name");
    let message = project.commit_message(ref_name);

    assert!(message.contains("Template-Source:"), "{message}");
    // `.declared_source()`, not `.source()`: the trailer records what the
    // *child* actually wrote in its own `[extends].source`, which on Windows
    // is the forward-slash form `Template::extending` had to embed.
    let parent_line = message
        .lines()
        .find(|l| l.starts_with("Template-Extends:") && l.contains(&parent.declared_source()));
    let grandparent_line = message
        .lines()
        .find(|l| l.starts_with("Template-Extends:") && l.contains(&grandparent.declared_source()));
    assert!(parent_line.is_some(), "{message}");
    assert!(grandparent_line.is_some(), "{message}");

    // Nearest parent first, root ancestor last.
    let lines: Vec<&str> = message
        .lines()
        .filter(|l| l.starts_with("Template-Extends:"))
        .collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains(&parent.declared_source()), "{lines:?}");
    assert!(
        lines[1].contains(&grandparent.declared_source()),
        "{lines:?}"
    );

    // The same chain, structured, without a caller having to parse trailers
    // at all.
    let rendered_extends = status["renderedExtends"]
        .as_array()
        .expect("renderedExtends");
    assert_eq!(rendered_extends.len(), 2);
    assert_eq!(rendered_extends[0]["source"], parent.declared_source());
    assert_eq!(rendered_extends[1]["source"], grandparent.declared_source());
}

/// The text report names the chain too, only when there is one.
#[test]
fn status_text_names_the_extends_chain_only_when_there_is_one() {
    let dir = tempfile::tempdir().unwrap();
    let parent = base(dir.path());
    let child = Template::extending("child", &parent, "v1.0.0", "", &[("dummy.txt", "x")]);

    let project = Repo::init_in(dir.path(), "project");
    project.write("NOTES.md", "notes\n");
    project.commit_all("chore: initial commit");

    tpl(&project, &["init", &parent.source(), "--defaults"]).success();
    let plain = tpl(&project, &["status"]).all();
    assert!(!plain.contains("Extends:"), "{plain}");

    // A second project, this time attached to the extending template.
    let project2 = Repo::init_in(dir.path(), "project2");
    project2.write("NOTES.md", "notes\n");
    project2.commit_all("chore: initial commit");
    tpl(&project2, &["init", &child.source(), "--defaults"]).success();
    let plain = tpl(&project2, &["status"]).all();
    assert!(plain.contains("Extends:"), "{plain}");
    assert!(plain.contains(&parent.declared_source()), "{plain}");
}

/// A template with no `[extends]` reports an empty chain, not a missing
/// field -- a script must be able to index `renderedExtends` unconditionally.
#[test]
fn status_reports_an_empty_chain_for_a_template_with_no_parent() {
    let dir = tempfile::tempdir().unwrap();
    let template = base(dir.path());

    let project = Repo::init_in(dir.path(), "project");
    project.write("NOTES.md", "notes\n");
    project.commit_all("chore: initial commit");

    tpl(&project, &["init", &template.source(), "--defaults"]).success();

    let status = tpl(&project, &["--json", "status"]).success().json();
    assert_eq!(status["renderedExtends"], serde_json::json!([]));
}

/// `git tpl context --json` reports the ancestor chain, and which layer
/// declared each inherited question and data source -- so a chain several
/// layers deep can be debugged without cloning every ancestor by hand.
#[test]
fn context_reports_the_chain_and_which_layer_declared_what() {
    let dir = tempfile::tempdir().unwrap();
    let parent = Template::with_shared(
        dir.path(),
        r#"
        name = "base"
        [data.licenses]
        source = "data/licenses.toml"
        [questions.inherited]
        type = "string"
        default = "from the base"
        "#,
        &[("dummy.txt", "x")],
        &[("data/licenses.toml", "ids = [\"MIT\"]\n")],
    );
    let child = Template::extending(
        "child",
        &parent,
        "v1.0.0",
        r#"
        [questions.own]
        type = "string"
        default = "child's own"
        "#,
        &[("dummy.txt", "x")],
    );

    let scratch = Scratch::new();
    let json = scratch.json(&["context", &child.source(), "--defaults"]);

    let chain = json["extends"]["chain"].as_array().expect("chain");
    assert_eq!(chain.len(), 1);
    assert_eq!(chain[0]["source"], parent.declared_source());

    // Declared by the parent, at index 0 of the chain above.
    assert_eq!(json["extends"]["questions"]["inherited"], 0);
    assert_eq!(json["extends"]["data"]["licenses"], 0);
    // The child's own question is absent -- it needs no origin, it is the
    // template actually resolved.
    assert!(json["extends"]["questions"].get("own").is_none());
}

/// A template with no `[extends]` reports an empty chain and no origins --
/// the common case, and it must cost nothing to check.
#[test]
fn context_reports_an_empty_chain_for_a_template_with_no_parent() {
    let dir = tempfile::tempdir().unwrap();
    let template = base(dir.path());

    let scratch = Scratch::new();
    let json = scratch.json(&["context", &template.source(), "--defaults"]);

    assert_eq!(json["extends"]["chain"], serde_json::json!([]));
    assert_eq!(json["extends"]["questions"], serde_json::json!({}));
    assert_eq!(json["extends"]["data"], serde_json::json!({}));
}

/// `git tpl lint` still succeeds on an extending template -- it checks the
/// leaf's own files against the merged manifest.
#[test]
fn lint_succeeds_on_an_extending_template() {
    let dir = tempfile::tempdir().unwrap();
    let parent = base(dir.path());
    let child = Template::extending("child", &parent, "v1.0.0", "", &[("dummy.txt", "x")]);

    let scratch = Scratch::new();
    scratch.run(&["lint", &child.source()]).success();
}

/// A relative parent or child is located from the project, like the recorded
/// template source, so the directory a command runs in does not matter.
#[test]
fn relative_parents_and_children_resolve_from_any_directory_of_the_project() {
    let dir = tempfile::tempdir().unwrap();
    let parent = Repo::init_in(dir.path(), "parent");
    parent
        .write("template.toml", "name = 'parent'\n")
        .write("template/parent.txt", "one\n")
        .commit_all("parent");
    let module = Repo::init_in(dir.path(), "module");
    module
        .write(
            "template.toml",
            "name = 'module'\n[questions.module_path]\ntype = 'string'\ndefault = ''\n",
        )
        .write("template/{{ module_path }}/module.txt", "one\n")
        .commit_all("module");
    let leaf = Repo::init_in(dir.path(), "leaf");
    leaf.write(
        "template.toml",
        &format!(
            "name = 'leaf'\n[extends]\nsource = '../parent'\nrev = '{}'\n\
             [questions.modules]\ntype = 'list'\ndefault = ['a']\n\
             [[compose]]\nsource = '../module'\nref = 'main'\nfrom = 'modules'\n",
            parent.rev_parse("HEAD")
        ),
    )
    .write("template/leaf.txt", "one\n")
    .commit_all("leaf");
    let project = Repo::init_in(dir.path(), "project");
    project.write("deep/er/keep", "").commit_all("directories");
    let nested = project.path.join("deep/er");

    let source = leaf.path.to_string_lossy();
    for extra in [&["--dry-run"][..], &[]] {
        let mut args = vec!["init", &source, "--defaults"];
        args.extend_from_slice(extra);
        tpl_outside(&nested, project.config_home(), &args).success();
    }
    assert_eq!(project.read("parent.txt"), "one\n");
    assert_eq!(project.read("modules/a/module.txt"), "one\n");

    leaf.write("template/leaf.txt", "two\n")
        .commit_all("move the template");
    for cwd in [&nested, &project.path] {
        tpl_outside(cwd, project.config_home(), &["update", "--defaults"]).success();
        tpl_outside(cwd, project.config_home(), &["status"]);
    }
    assert_eq!(
        project.git(&["show", "refs/tpl/leaf:leaf.txt"]).trim(),
        "two"
    );
}
