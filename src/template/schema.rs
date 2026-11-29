//! The published, test-only authoring contract. Serde owns field names and types;
//! the small semantic layer below covers checks that a derive cannot see.

use schemars::generate::SchemaSettings;
use serde_json::{Value, json};

use super::{Manifest, TOP_LEVEL_KEYS};

const SCHEMA_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/docs/schema/template.schema.json"
);
const SCHEMA_URL: &str = "https://noirbizarre.github.io/git-tpl/schema/template.schema.json";

/// Intersect rather than replace: a new declaration constraint must not discard
/// the field's derived type, nor rely on siblings of `$ref` (ignored in Draft 7).
fn constrain(schema: &mut Value, field: &str, constraint: Value) {
    let property = &mut schema["properties"][field];
    assert!(!property.is_null(), "unknown schema field {field}");
    *property = json!({ "allOf": [property.take(), constraint] });
}

fn generated_schema() -> Value {
    let schema = SchemaSettings::draft07()
        .into_generator()
        .into_root_schema_for::<Manifest>();
    let mut schema = serde_json::to_value(schema).unwrap();
    schema["$id"] = json!(SCHEMA_URL);
    schema["title"] = json!("git-tpl template manifest");
    schema["description"] = json!(
        "The template.toml authoring contract. Expressions, repository state and cross-value semantics are checked by git-tpl."
    );
    schema["not"] = json!({ "required": ["note", "note_file"] });

    constrain(
        &mut schema,
        "remotes",
        json!({
            "propertyNames": { "pattern": "\\S", "not": { "pattern": "[/ \\t]" } },
            "additionalProperties": { "pattern": "\\S" }
        }),
    );

    let definitions = schema["definitions"].as_object_mut().unwrap();
    let question = definitions.get_mut("Question").unwrap();
    let mut rules = Vec::new();
    for (fields, kinds) in [
        (&["min", "max"][..], &["integer", "float"][..]),
        (
            &["min_length", "max_length", "pattern", "default_from"][..],
            &["string"][..],
        ),
        (
            &[
                "min_items",
                "max_items",
                "item_min_length",
                "item_max_length",
                "item_pattern",
            ][..],
            &["list"][..],
        ),
        (
            &["choices", "choices_from", "legacy"][..],
            &["choice", "multi_choice"][..],
        ),
        (&["min_choices", "max_choices"][..], &["multi_choice"][..]),
    ] {
        for field in fields {
            rules.push(json!({
                "if": { "required": [field] },
                "then": { "properties": { "type": { "enum": kinds } } }
            }));
        }
    }
    rules.extend([
        json!({
            "if": { "properties": { "type": { "enum": ["choice", "multi_choice"] } } },
            "then": { "oneOf": [{ "required": ["choices"] }, { "required": ["choices_from"] }] }
        }),
        json!({
            "if": { "properties": { "type": { "const": "integer" } } },
            "then": { "properties": { "min": { "type": "integer" }, "max": { "type": "integer" } } }
        }),
        json!({
            "if": { "required": ["fuzzy"], "properties": { "fuzzy": { "const": true } } },
            "then": { "properties": { "type": { "enum": ["choice", "multi_choice"] } } }
        }),
        json!({
            "if": { "required": ["default_when_skipped"], "properties": { "default_when_skipped": { "const": true } } },
            "then": { "required": ["when", "default"] }
        }),
    ]);
    question["allOf"] = json!(rules);
    question["dependencies"] = json!({ "message": ["pattern"], "item_message": ["item_pattern"] });
    constrain(question, "choices", json!({ "minItems": 1 }));
    constrain(question, "max_length", json!({ "minimum": 1 }));
    // Expression syntax and the allowed seed namespaces need the engine, but
    // an empty git key or an unsupported source prefix is already knowable.
    constrain(
        question,
        "default_from",
        json!({
            "anyOf": [
                { "pattern": "^git:[\\s\\S]*\\S" },
                { "pattern": "\\{\\{|\\{%" }
            ]
        }),
    );

    let data = definitions.get_mut("DataSourceDecl").unwrap();
    constrain(
        data,
        "kind",
        json!({ "enum": ["template", "local", "remote", "git"] }),
    );
    constrain(
        data,
        "format",
        json!({ "enum": ["toml", "json", "yaml", "yml"] }),
    );
    data["dependencies"] = json!({ "ref": ["path"], "path": ["ref"] });
    data["allOf"] = json!([{
        "if": { "anyOf": [{ "required": ["ref"] }, { "required": ["path"] }] },
        "then": { "properties": { "kind": { "const": "git" } } }
    }]);
    // Digests are normalized by the loader; uppercase hex and surrounding
    // whitespace are valid input, even though provenance stores lowercase.
    constrain(
        data,
        "sha256",
        json!({ "pattern": "^\\s*[0-9a-fA-F]{64}\\s*$" }),
    );

    let extends = definitions.get_mut("ExtendsDecl").unwrap();
    for field in ["source", "rev"] {
        constrain(extends, field, json!({ "pattern": "\\S" }));
    }
    constrain(extends, "remove", json!({ "items": { "pattern": "\\S" } }));
    let compose = definitions.get_mut("ComposeDecl").unwrap();
    for field in ["source", "ref", "from"] {
        constrain(compose, field, json!({ "pattern": "\\S" }));
    }
    constrain(
        compose,
        "path",
        json!({
            "maxLength": 240,
            "pattern": "^[A-Za-z0-9_.-]+(/[A-Za-z0-9_.-]+)*$",
            "not": { "pattern": "(^|/)(\\.|\\.\\.|\\.[gG][iI][tT])(/|$)" }
        }),
    );
    schema
}

fn generated_bytes() -> String {
    format!(
        "{}\n",
        serde_json::to_string_pretty(&generated_schema()).unwrap()
    )
}

#[test]
#[ignore = "explicit maintainer operation: mise run schema:generate"]
fn regenerate_published_schema() {
    std::fs::write(SCHEMA_PATH, generated_bytes()).unwrap();
}

#[test]
fn the_published_schema_matches_the_manifest_types() {
    // Git's core.autocrlf changes checkout bytes on Windows without changing
    // the committed artifact. Ignore only that conversion, not schema drift.
    let published = std::fs::read_to_string(SCHEMA_PATH)
        .expect("run mise run schema:generate")
        .replace("\r\n", "\n");
    assert_eq!(
        published,
        generated_bytes(),
        "manifest schema changed; run mise run schema:generate"
    );
}

#[test]
fn the_schema_is_valid_draft_seven_with_only_internal_references() {
    let schema = generated_schema();
    jsonschema::draft7::meta::validate(&schema).unwrap();
    fn check_references(value: &Value) {
        match value {
            Value::Object(object) => {
                if let Some(reference) = object.get("$ref") {
                    assert!(reference.as_str().unwrap().starts_with("#/definitions/"));
                }
                object.values().for_each(check_references);
            }
            Value::Array(array) => array.iter().for_each(check_references),
            _ => {}
        }
    }
    check_references(&schema);
    // HTTP and file resolution are disabled in the dev-dependency, so an
    // accidental external reference fails instead of making CI depend on it.
    jsonschema::options().build(&schema).unwrap();
    let mut keys: Vec<_> = schema["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, TOP_LEVEL_KEYS);
}

/// Validate the original TOML shape: serializing Manifest would fill defaults,
/// discard unknown keys and normalize choices, concealing input-contract bugs.
fn input_json(text: &str) -> Value {
    let value: toml::Value = toml::from_str(text).unwrap();
    fn check(value: &toml::Value) {
        match value {
            toml::Value::Float(value) => {
                assert!(value.is_finite(), "JSON has no nonfinite numbers")
            }
            toml::Value::Datetime(_) => panic!("JSON has no native TOML datetime"),
            toml::Value::Array(values) => values.iter().for_each(check),
            toml::Value::Table(values) => values.values().for_each(check),
            _ => {}
        }
    }
    check(&value);
    serde_json::to_value(value).unwrap()
}

fn assert_contract(text: &str, valid: bool) {
    let schema = generated_schema();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let input = input_json(text);
    let errors: Vec<_> = validator
        .iter_errors(&input)
        .map(|error| error.to_string())
        .collect();
    assert_eq!(
        errors.is_empty(),
        valid,
        "schema errors: {errors:?}\n{text}"
    );
    let parsed = Manifest::parse(text, "template.toml");
    assert_eq!(parsed.is_ok(), valid, "parser: {parsed:?}\n{text}");
}

#[test]
fn every_manifest_section_and_question_kind_is_described() {
    assert_contract(
        include_str!("../../tests/fixtures/schema/template.toml"),
        true,
    );
}

#[rstest::rstest]
#[case("name = 'minimal'")]
#[case("name = ''\nroot = ''")]
#[case("name = 'all-files'\nroot = '.'\nstrict = false")]
#[case("name = 'unknown'\nfuture_key = 42\n[questions.x]\ntype = 'string'\nfuture_key = true")]
#[case("name = 'note'\nnote_file = '{{ path }}'")]
#[case(
    "name = 'child'\n[extends]\nsource = 'parent'\nrev = '1.0.0'\n[[compose]]\nsource = 'child'\nref = 'main'\nfrom = 'inherited_list'"
)]
#[case("name = 'fuzzy'\n[questions.x]\ntype = 'string'\nfuzzy = false")]
#[case(
    "name = 'choices'\n[questions.x]\ntype = 'choice'\nchoices = [{value = 'a', label = 42, help = false}]"
)]
#[case(
    "name = 'expressions'\n[questions.x]\ntype = 'boolean'\ndefault = '{{ enabled }}'\nwhen = '{{ ask }}'\ndefault_when_skipped = true"
)]
#[case("name = 'version'\nminimum_version = '1.0.0-rc.1+build.7'")]
#[case("name = 'paths'\n[files]\n'{{ name }}/file' = {}")]
fn supported_input_forms_remain_valid(#[case] text: &str) {
    assert_contract(text, true);
}

#[rstest::rstest]
#[case("")]
#[case("name = 1")]
#[case("name = 'x'\nstrict = 'true'")]
#[case("name = 'x'\nnote = 'a'\nnote_file = 'b'")]
#[case("name = 'x'\nminimum_version = '0.17'")]
#[case("name = 'x'\nminimum_version = '01.0.0'")]
#[case("name = 'x'\nminimum_version = '1.0.0-01'")]
#[case("name = 'x'\nminimum_version = '^1.0.0'")]
#[case("name = 'x'\n[files.a]\nonce = true\nunknown = true")]
#[case("name = 'x'\n[remotes]\n'bad/name' = 'repo'")]
#[case("name = 'x'\n[remotes]\norigin = '  '")]
#[case("name = 'x'\n[extends]\nsource = '  '\nrev = '1.0.0'")]
#[case("name = 'x'\n[extends]\nsource = 'repo'")]
#[case("name = 'x'\n[extends]\nsource = 'repo'\nrev = '1.0.0'\nremove = [' ']")]
#[case("name = 'x'\n[data.x]\nformat = 'json'")]
fn malformed_manifest_declarations_are_rejected(#[case] text: &str) {
    assert_contract(text, false);
}

#[rstest::rstest]
#[case("type = 'unknown'")]
#[case("prompt = 'missing type'")]
#[case("type = 'choice'")]
#[case("type = 'multi_choice'\nchoices = []")]
#[case("type = 'choice'\nchoices = ['a']\nchoices_from = 'data.a'")]
#[case("type = 'choice'\nchoices = [{label = 'missing value'}]")]
#[case("type = 'choice'\nchoices = [{value = 1}]")]
#[case("type = 'choice'\nchoices = [{value = 'a', unknown = true}]")]
#[case("type = 'boolean'\nchoices = ['a']")]
#[case("type = 'string'\nfuzzy = true")]
#[case("type = 'integer'\nmin = 1.5")]
#[case("type = 'boolean'\nmin = 1")]
#[case("type = 'integer'\nmax_length = 5")]
#[case("type = 'string'\nmax_length = 0")]
#[case("type = 'string'\nmin_length = -1")]
#[case("type = 'string'\nmin_items = 1")]
#[case("type = 'string'\nitem_max_length = 2")]
#[case("type = 'list'\npattern = 'a'")]
#[case("type = 'list'\nitem_message = 'missing pattern'")]
#[case("type = 'string'\nmessage = 'missing pattern'")]
#[case("type = 'boolean'\ndefault_from = 'git:user.name'")]
#[case("type = 'string'\ndefault_from = 'git:   '")]
#[case("type = 'string'\ndefault_from = 'env:USER'")]
#[case("type = 'string'\nlegacy = {}")]
#[case("type = 'choice'\nchoices = ['a']\nmax_choices = 2")]
#[case("type = 'boolean'\ndefault_when_skipped = true\ndefault = false")]
#[case("type = 'boolean'\ndefault_when_skipped = true\nwhen = 'true'")]
fn invalid_question_options_are_rejected(#[case] declaration: &str) {
    assert_contract(&format!("name = 'x'\n[questions.x]\n{declaration}"), false);
}

#[rstest::rstest]
#[case("modules")]
#[case("src/modules.v1")]
#[case("A_B-c")]
fn canonical_composition_paths_are_accepted(#[case] path: &str) {
    assert_contract(&composition_manifest(path), true);
}

fn composition_manifest(path: &str) -> String {
    format!(
        "name = 'x'\n[questions.modules]\ntype = 'list'\n[[compose]]\nsource = 'child'\nref = 'main'\nfrom = 'modules'\npath = '{path}'"
    )
}

#[rstest::rstest]
#[case("")]
#[case(".")]
#[case("..")]
#[case("a/../b")]
#[case("a/.GiT/b")]
#[case("/absolute")]
#[case("a//b")]
#[case("a/")]
#[case("{{ path }}")]
#[case("é")]
fn unsafe_composition_paths_are_rejected(#[case] path: &str) {
    assert_contract(&composition_manifest(path), false);
    assert_contract(&composition_manifest(&"a".repeat(241)), false);
}

#[test]
fn data_source_rules_describe_supported_declarations_before_lazy_loading() {
    let schema = generated_schema();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for (declaration, valid) in [
        ("source = 'data.yaml'\nformat = 'yml'", true),
        ("source = 'repo'\nref = 'main'\npath = 'data.json'", true),
        ("source = 'data'\nkind = 'unknown'", false),
        ("source = 'data'\nformat = 'xml'", false),
        ("source = 'repo'\nref = 'main'", false),
        ("source = 'repo'\npath = 'data.json'", false),
        (
            "source = 'repo'\nkind = 'local'\nref = 'main'\npath = 'data.json'",
            false,
        ),
        ("source = 'data'\nsha256 = 'not-a-digest'", false),
    ] {
        let text = format!("name = 'x'\n[data.x]\n{declaration}");
        // Manifest parsing intentionally defers these rules until data is used.
        assert!(Manifest::parse(&text, "template.toml").is_ok());
        assert_eq!(validator.is_valid(&input_json(&text)), valid, "{text}");
    }
    let text = format!(
        "name = 'x'\n[data.x]\nsource = 'data'\nsha256 = ' {} '",
        "A".repeat(64)
    );
    assert_contract(&text, true);
}

#[test]
fn cross_value_semantics_remain_engine_checks() {
    let text = "name = 'x'\n[questions.x]\ntype = 'integer'\nmin = 10\nmax = 1";
    assert!(jsonschema::is_valid(&generated_schema(), &input_json(text)));
    assert!(Manifest::parse(text, "template.toml").is_err());

    // JSON Schema sees numbers mathematically: TOML's `1.0` and `1` have the
    // same JSON Schema type, although the integer-bound parser distinguishes them.
    let text = "name = 'x'\n[questions.x]\ntype = 'integer'\nmin = 1.0";
    assert!(jsonschema::is_valid(&generated_schema(), &input_json(text)));
    assert!(Manifest::parse(text, "template.toml").is_err());
}

#[rstest::rstest]
#[case("[computed]\nvalue = nan")]
#[case("[computed]\nvalue = 2026-01-01")]
#[should_panic]
fn toml_only_values_cannot_silently_enter_json_parity_tests(#[case] declaration: &str) {
    input_json(&format!("name = 'x'\n{declaration}"));
}
