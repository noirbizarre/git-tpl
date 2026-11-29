//! Personal configuration's editor contract, without adding a user-file writer.

use schemars::generate::SchemaSettings;
use serde_json::{Value, json};

use super::{RESERVED, UserConfig};
use crate::schema::{assert_published, bytes, constrain, input};

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/docs/user.schema.json");

fn generated_schema() -> Value {
    let mut schema = serde_json::to_value(
        SchemaSettings::draft07()
            .into_generator()
            .into_root_schema_for::<UserConfig>(),
    )
    .unwrap();
    schema["$id"] = json!("https://noirbizarre.github.io/git-tpl/user.schema.json");
    schema["title"] = json!("git-tpl user configuration");
    schema["description"] = json!(
        "The personal git-tpl/config.toml contract. Defaults seed interactive prompts only; they are not template-specific answer validation."
    );
    // Explicit ASCII classes keep case-insensitive scheme rejection portable across schema engines.
    let reserved: Vec<_> = RESERVED
        .iter()
        .map(|name| {
            let pattern: String = name
                .chars()
                .map(|c| format!("[{c}{}]", c.to_ascii_uppercase()))
                .collect();
            json!({"pattern": format!("^{pattern}$")})
        })
        .collect();
    constrain(
        &mut schema,
        "shortcuts",
        json!({"propertyNames": {
            "minLength": 1, "not": {"anyOf": [{"pattern": "/"}, {"anyOf": reserved}]}
        }}),
    );
    schema
}

#[test]
#[ignore = "explicit maintainer operation: mise run schema:generate"]
fn regenerate_published_schema() {
    std::fs::write(PATH, bytes(&generated_schema())).unwrap();
}

#[test]
fn the_published_schema_matches_user_configuration() {
    assert_published(
        PATH,
        &generated_schema(),
        &["defaults", "shortcuts", "trust"],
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
    let parsed = UserConfig::parse(text, "user.toml");
    assert_eq!(parsed.is_ok(), valid, "parser: {parsed:?}\n{text}");
}

#[rstest::rstest]
#[case("")]
#[case("#:schema https://noirbizarre.github.io/git-tpl/user.schema.json\n[trust]")]
#[case("[defaults]\nflag = true\nn = 1\nx = 2.5\nt = { nested = [false, true] }")]
#[case("[shortcuts]\ngh = 'https://github.com/'\nempty = ''")]
#[case("[trust]\ntemplates = ['github.com/org/*']")]
fn valid_user_inputs_match_the_schema(#[case] text: &str) {
    assert_contract(text, true);
}

#[rstest::rstest]
#[case("unknown = true")]
#[case("[trust]\nunknown = []")]
#[case("[trust]\ntemplates = 'org/*'")]
#[case("[trust]\ntemplates = [1]")]
#[case("[shortcuts]\ngh = 1")]
#[case("[shortcuts]\n'' = 'prefix'")]
#[case("[shortcuts]\n'a/b' = 'prefix'")]
#[case("defaults = []")]
fn invalid_user_inputs_fail_both_contracts(#[case] text: &str) {
    assert_contract(text, false);
}

#[test]
fn reserved_shortcut_schemes_are_rejected_independently_of_case() {
    for name in RESERVED {
        for spelling in [
            name.to_string(),
            name.to_ascii_uppercase(),
            format!("{}{}", name[..1].to_ascii_uppercase(), &name[1..]),
        ] {
            assert_contract(&format!("[shortcuts]\n'{spelling}' = 'prefix'"), false);
        }
    }
}
