//! Steer coverage for the restricted MiniJinja expression boundary.

use catsnack_core::{DiagnosticCode, FileRoot, Limits, Planner, SyntaxProfile, render};
use serde_json::json;
use std::fs;

#[test]
fn default_distinguishes_undefined_from_falsey_values() {
    assert_eq!(
        render_text(
            "🐈{missing | default(\"fallback\")}|🐈{zero | default(\"fallback\")}|🐈{zero | default(\"fallback\", true)}",
            json!({"zero": 0}),
        )
        .expect("render"),
        "fallback|0|fallback"
    );
}

#[test]
fn a_missing_dotted_root_stays_strict_before_leaf_default() {
    let error = render_text("🐈{missing.child | default(\"fallback\")}", json!({}))
        .expect_err("missing root must fail");
    assert_eq!(error.code, DiagnosticCode::Undefined);
}

#[test]
fn dynamic_indexing_uses_only_the_supplied_primitive_map() {
    assert_eq!(
        render_text(
            "🐈{values[key]}",
            json!({"values": {"selected": "yes"}, "key": "selected"}),
        )
        .expect("render"),
        "yes"
    );
}

#[test]
fn unknown_filters_and_methods_are_unavailable() {
    let filter_error =
        render_text("🐈{name | upper}", json!({"name": "cat"})).expect_err("filter unavailable");
    assert_eq!(filter_error.code, DiagnosticCode::Expression);

    let method_error =
        render_text("🐈{name.upper()}", json!({"name": "cat"})).expect_err("method unavailable");
    assert_eq!(method_error.code, DiagnosticCode::Expression);
}

#[test]
fn allocation_amplifying_operators_fail_during_planning() {
    for expression in ["value + value", "value * 100000000", "value ~ value"] {
        let error =
            plan_text(&format!("🐈{{{expression}}}")).expect_err("amplifying operator must fail");
        assert_eq!(error.code, DiagnosticCode::Expression);
        assert!(error.message.contains("amplify allocations"));
    }
}

fn render_text(
    source: &str,
    context: serde_json::Value,
) -> Result<String, catsnack_core::CatsnackError> {
    let plan = plan_text(source)?;
    Ok(render(&plan, &context)?.text)
}

fn plan_text(source: &str) -> Result<catsnack_core::Plan, catsnack_core::CatsnackError> {
    let temp = tempfile::tempdir().expect("temporary root");
    fs::write(temp.path().join("entry.md"), source).expect("entry fixture");
    Planner::new(
        FileRoot::entry(temp.path()).expect("entry root"),
        [],
        SyntaxProfile::Unicode,
        Limits::default(),
    )?
    .plan("entry.md")
}
