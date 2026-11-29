//! Shared test-only checks for published configuration schemas.

use serde_json::{Value, json};

/// Intersect constraints so Draft 7 `$ref` siblings cannot silently discard them.
pub(crate) fn constrain(schema: &mut Value, field: &str, constraint: Value) {
    let property = &mut schema["properties"][field];
    assert!(!property.is_null(), "unknown schema field {field}");
    *property = json!({ "allOf": [property.take(), constraint] });
}

pub(crate) fn bytes(schema: &Value) -> String {
    format!("{}\n", serde_json::to_string_pretty(schema).unwrap())
}

pub(crate) fn assert_published(path: &str, schema: &Value, keys: &[&str]) {
    // Ignore Git's Windows checkout conversion, but no semantic or formatting drift.
    let published = std::fs::read_to_string(path)
        .expect("run mise run schema:generate")
        .replace("\r\n", "\n");
    assert_eq!(published, bytes(schema), "run mise run schema:generate");
    jsonschema::draft7::meta::validate(schema).unwrap();
    fn references(value: &Value) {
        match value {
            Value::Object(object) => {
                if let Some(reference) = object.get("$ref") {
                    assert!(reference.as_str().unwrap().starts_with("#/definitions/"));
                }
                object.values().for_each(references);
            }
            Value::Array(array) => array.iter().for_each(references),
            _ => {}
        }
    }
    references(schema);
    // Remote resolution is disabled in the dependency; editor schemas must be self-contained.
    jsonschema::validator_for(schema).unwrap();
    let mut actual: Vec<_> = schema["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    actual.sort_unstable();
    assert_eq!(actual, keys);
}

/// Test original input, not a parsed struct whose defaults could conceal missing-field bugs.
pub(crate) fn input(text: &str) -> Value {
    let value: toml::Value = toml::from_str(text).unwrap();
    fn representable(value: &toml::Value) {
        match value {
            toml::Value::Float(value) => {
                assert!(value.is_finite(), "JSON has no nonfinite numbers")
            }
            toml::Value::Datetime(_) => panic!("JSON has no native TOML datetime"),
            toml::Value::Array(values) => values.iter().for_each(representable),
            toml::Value::Table(values) => values.values().for_each(representable),
            _ => {}
        }
    }
    representable(&value);
    serde_json::to_value(value).unwrap()
}
