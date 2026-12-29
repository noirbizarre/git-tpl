//! Project configuration's editor contract, derived from the actual parser types.

use schemars::generate::SchemaSettings;
use serde_json::{Value, json};

use super::Config;
use crate::schema::{assert_published, bytes, constrain, input};

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/project.schema.json");

fn generated_schema() -> Value {
    let mut schema = serde_json::to_value(
        SchemaSettings::draft07()
            .into_generator()
            .into_root_schema_for::<Config>(),
    )
    .unwrap();
    schema["$id"] = json!("https://noirbizarre.github.io/git-tpl/project.schema.json");
    schema["title"] = json!("git-tpl project configuration");
    schema["description"] = json!(
        "The .config/git.tpl.toml contract. Template-specific answers, unique composed owners and repository semantics are checked by git-tpl."
    );
    let child = &mut schema["definitions"]["ComposedRef"];
    for field in ["from", "source", "ref"] {
        constrain(child, field, json!({"minLength": 1}));
    }
    constrain(
        child,
        "commit",
        json!({"pattern": "^([0-9a-fA-F]{40}|[0-9a-fA-F]{64})$"}),
    );
    schema
}

#[test]
#[ignore = "explicit maintainer operation: mise run schema:generate"]
fn regenerate_published_schema() {
    std::fs::write(PATH, bytes(&generated_schema())).unwrap();
}

#[test]
fn the_published_schema_matches_project_configuration() {
    assert_published(
        PATH,
        &generated_schema(),
        &["answers", "composed", "template"],
    );
}

fn assert_contract(text: &str, valid: bool) {
    let validator = jsonschema::validator_for(&generated_schema()).unwrap();
    let input = input(text);
    let errors: Vec<_> = validator
        .iter_errors(&input)
        .map(|error| error.to_string())
        .collect();
    assert_eq!(errors.is_empty(), valid, "schema: {errors:?}\n{text}");
    let parsed = Config::parse(text, "project.toml");
    assert_eq!(parsed.is_ok(), valid, "parser: {parsed:?}\n{text}");
}

#[rstest::rstest]
#[case("[template]\nsource = 'tpl'")]
#[case(
    "#:schema https://noirbizarre.github.io/git-tpl/project.schema.json\n[template]\nsource = 'tpl'"
)]
#[case(
    "future = true\n[template]\nsource = 'tpl'\nfuture = 1\nref = 'main'\nid = 'tpl'\nroot = 'files'"
)]
#[case(
    "[template]\nsource = 'tpl'\n[answers]\nflag = false\nn = 3\nx = 1.5\na = ['a', 'b']\nt = { nested = [1, 2] }"
)]
fn valid_project_inputs_match_the_schema(#[case] text: &str) {
    assert_contract(text, true);
}

#[rstest::rstest]
#[case("")]
#[case("[template]")]
#[case("[template]\nsource = 2")]
#[case("answers = []\n[template]\nsource = 'tpl'")]
#[case("composed = {}\n[template]\nsource = 'tpl'")]
fn invalid_project_shapes_fail_both_contracts(#[case] text: &str) {
    assert_contract(text, false);
}

#[test]
fn composed_lock_constraints_match_the_parser() {
    for (field, bad) in [
        ("from", ""),
        ("source", ""),
        ("ref", ""),
        ("commit", "abc"),
        ("commit", "gg2233445566778899001122334455667788990011"),
        ("commit", "11223344556677889900112233445566778899000"),
    ] {
        let mut child = json!({"from": "modules", "source": "tpl", "ref": "main",
            "commit": "AABB334455667788990011223344556677889900"});
        child[field] = json!(bad);
        let text = format!(
            "[template]\nsource = 'tpl'\n[[composed]]\n{}",
            toml::to_string(&child).unwrap()
        );
        assert_contract(&text, false);
    }
    assert_contract(
        "[template]\nsource = 'tpl'\n[[composed]]\nfrom = 'modules'\nsource = 'tpl'\nref = 'main'\ncommit = 'AABB334455667788990011223344556677889900'\nfuture = true",
        true,
    );
    assert_contract(
        "[template]\nsource = 'tpl'\n[[composed]]\nfrom = 'modules'",
        false,
    );
}

#[test]
fn duplicate_composed_owners_remain_an_engine_check() {
    let child = "\n[[composed]]\nfrom = 'modules'\nsource = 'tpl'\nref = 'main'\ncommit = '1122334455667788990011223344556677889900'\n";
    let text = format!("[template]\nsource = 'tpl'\n{child}{child}");
    assert!(jsonschema::is_valid(&generated_schema(), &input(&text)));
    assert!(Config::parse(&text, "project.toml").is_err());
}

#[test]
fn generated_configuration_associates_the_project_schema() {
    let config = Config::new("tpl", None);
    let text = config.to_toml().unwrap();
    assert!(
        text.starts_with("#:schema https://noirbizarre.github.io/git-tpl/project.schema.json\n")
    );
    assert_eq!(Config::parse(&text, "project.toml").unwrap(), config);
}
