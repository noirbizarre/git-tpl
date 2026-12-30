//! What MiniJinja expressions produce, recorded so that an engine upgrade
//! shows every difference it makes to a user's rendered files.
//!
//! A changed line here is a changed file in somebody's project. Such a change
//! needs a breaking-change commit and an entry in
//! `docs/reference/templates/context.md`.

use std::collections::BTreeMap;
use std::fmt::Write;

use tpl::context::Context;
use tpl::eval::{evaluate, no_partials, render_string};
use tpl::template::Value;

fn context() -> Context {
    let mut context = Context::new();
    context.set_answer(
        "items",
        Value::Array(vec![
            Value::String("a".into()),
            Value::String("it's".into()),
            Value::Bool(true),
            Value::Integer(1),
        ]),
    );
    context.set_answer(
        "table",
        Value::Table(BTreeMap::from([
            ("name".to_string(), Value::String("demo".into())),
            ("count".to_string(), Value::Integer(2)),
            ("ratio".to_string(), Value::Float(1.5)),
        ])),
    );
    context
}

/// Each expression as a rendered file shows it, one per line.
fn report(expressions: &[&str]) -> String {
    let context = context();
    let mut report = String::new();
    for expression in expressions {
        let rendered = match render_string(expression, &context, "test", no_partials()) {
            Ok(text) => format!("{text:?}"),
            // The wording belongs to MiniJinja; only the failure is ours to pin.
            Err(_) => "error".to_string(),
        };
        writeln!(report, "{expression} => {rendered}").unwrap();
    }
    report
}

#[test]
fn collections_render_the_same_text() {
    insta::assert_snapshot!(report(&[
        "{{ items }}",
        "{{ table }}",
        "{{ ['x', none, 1.0] }}",
        "{{ (1, 2) }}",
        "{{ table | items }}",
        "{{ items | tojson }}",
        "{{ table | tojson }}",
        "{{ table | tojson(indent=2) }}",
        "{{ 'a \"b\" <c> & \\\\ d' | tojson }}",
        "{{ items | join(', ') }}",
    ]));
}

#[test]
fn arithmetic_renders_the_same_numbers() {
    insta::assert_snapshot!(report(&[
        "{{ 7 // 2 }}",
        "{{ -7 // 2 }}",
        "{{ 7 // -2 }}",
        "{{ -7 % 3 }}",
        "{{ 7 % -3 }}",
        "{{ 7 / 2 }}",
        "{{ 1 / 0 }}",
        "{{ 1 // 0 }}",
        "{{ 1 % 0 }}",
        "{{ 2 ** -1 }}",
        "{{ true + 1 }}",
        "{{ 0.5 | round }}",
        "{{ 1.5 | round }}",
        "{{ 2.5 | round }}",
        "{{ 2.675 | round(2) }}",
        "{{ 15 | round(-1) }}",
    ]));
}

#[test]
fn text_filters_and_ordering_render_the_same_text() {
    insta::assert_snapshot!(report(&[
        "{{ \"don't stop\" | title }}",
        "{{ 'foo.bar_baz-qux' | title }}",
        "{{ 'foo/bar' | title }}",
        "{{ ['b', 'P', 'n'] | max }}",
        "{{ ['b', 'P', 'n'] | min }}",
        "{{ ['b', 'P', 'n'] | sort }}",
        "{{ [2, true, 0] | sort }}",
        "{{ 'a\\r\\n\\r\\nb' | indent(2) }}",
        "{{ missing is sequence }}",
        "{{ 1 is upper }}",
        "{{ none | first }}",
        "{{ none | length }}",
        "{{ 'final\n' }}\n",
    ]));
}

#[test]
fn computed_values_keep_the_same_type() {
    let context = context();
    let mut report = String::new();
    for expression in [
        "{{ items }}",
        "{{ table }}",
        "{{ (1, 2) }}",
        "{{ table | items | list }}",
        "{{ dict(a=1) }}",
        "{{ items[:2] }}",
        "{{ items | map('string') }}",
        "{{ 7 // 2 }}",
        "{{ 2.5 | round }}",
        "{{ 1 == 1 and 'yes' }}",
        "{{ missing }}",
        "{{ none }}",
    ] {
        let value = match evaluate(expression, &context, "test", no_partials()) {
            Ok(value) => format!("{value:?}"),
            Err(_) => "error".to_string(),
        };
        writeln!(report, "{expression} => {value}").unwrap();
    }
    insta::assert_snapshot!(report);
}
