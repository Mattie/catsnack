//! Steer coverage for G8_CONDITIONAL_SOURCE at the library boundary.

use catsnack::{
    ConditionalSelection, DiagnosticCode, FileRoot, IncludePolicy, Limits, Planner,
    RenderEventKind, SyntaxProfile, render,
};
use serde_json::json;
use std::fs;

#[test]
fn conditions_use_minijinja_truthiness_for_json_values() {
    let plan = plan_text("🐈{#if value}truthy🐈{#else}falsey🐈{#endif}");
    let cases = [
        (json!(false), "falsey"),
        (json!(null), "falsey"),
        (json!(0), "falsey"),
        (json!(""), "falsey"),
        (json!([]), "falsey"),
        (json!({}), "falsey"),
        (json!(true), "truthy"),
        (json!(1), "truthy"),
        (json!("false"), "truthy"),
        (json!([0]), "truthy"),
        (json!({"present": false}), "truthy"),
    ];

    for (value, expected) in cases {
        let rendered = render(&plan, &json!({"value": value})).expect("render condition");
        assert_eq!(rendered.text, expected, "condition value {value}");
    }
}

#[test]
fn undefined_conditions_warn_and_select_the_fallback_unless_defaulted() {
    let missing = plan_text("🐈{#if missing}yes🐈{#else}no🐈{#endif}");
    let rendered = render(&missing, &json!({})).expect("undefined condition");
    assert_eq!(rendered.text, "no");
    assert_eq!(rendered.warnings.len(), 1);
    assert_eq!(rendered.warnings[0].code, DiagnosticCode::MissingEntry);

    let defaulted = plan_text("🐈{#if missing | default(false)}yes🐈{#else}no🐈{#endif}");
    let rendered = render(&defaulted, &json!({})).expect("defaulted condition");
    assert_eq!(rendered.text, "no");
    assert!(rendered.warnings.is_empty());
}

#[test]
fn control_markers_remove_only_their_own_bytes() {
    let plan = plan_text(concat!(
        "before\r\n",
        "🐈{#if true}\r\n",
        "inside\r\n",
        "🐈{#endif}\r\n",
        "after",
    ));

    let rendered = render(&plan, &json!({})).expect("exact whitespace render");

    assert_eq!(rendered.text, "before\r\n\r\ninside\r\n\r\nafter");
}

#[test]
fn planning_collects_every_arm_but_rendering_stops_after_the_first_match() {
    let plan = plan_text(concat!(
        "🐈{#if enabled}🐈{text.First}",
        "🐈{#elif env.SECOND}🐈{chat.Third}",
        "🐈{#else}🐈{fallback}",
        "🐈{#endif}",
    ));
    let references: Vec<_> = plan
        .required_references()
        .iter()
        .map(|reference| reference.name.as_str())
        .collect();
    assert_eq!(
        references,
        [
            "enabled",
            "text.First",
            "env.SECOND",
            "chat.Third",
            "fallback"
        ]
    );

    let rendered = render(
        &plan,
        &json!({
            "enabled": true,
            "text": {"First": "first"}
        }),
    )
    .expect("first arm");
    assert_eq!(rendered.text, "first");
    assert!(rendered.warnings.is_empty());
}

#[test]
fn conditional_and_include_events_expose_selection_policy_and_parentage() {
    let cases = [
        (
            "🐈{#if true}if🐈{#endif}",
            ConditionalSelection::If,
            Some("true"),
            "if",
        ),
        (
            "🐈{#if false}if🐈{#elif true}elif🐈{#endif}",
            ConditionalSelection::Elif { index: 0 },
            Some("true"),
            "elif",
        ),
        (
            concat!(
                "🐈{#if false}if",
                "🐈{#elif false}first",
                "🐈{#elif true}second",
                "🐈{#endif}",
            ),
            ConditionalSelection::Elif { index: 1 },
            Some("true"),
            "second",
        ),
        (
            "🐈{#if false}if🐈{#else}else🐈{#endif}",
            ConditionalSelection::Else,
            None,
            "else",
        ),
        (
            "🐈{#if false}if🐈{#endif}",
            ConditionalSelection::None,
            None,
            "",
        ),
    ];

    for (source, expected_selection, expected_request, expected_text) in cases {
        let rendered = render(&plan_text(source), &json!({})).expect("render selection case");
        let conditional = &rendered.events[0];
        assert_eq!(rendered.text, expected_text, "source: {source}");
        assert_eq!(conditional.kind, RenderEventKind::Conditional);
        assert_eq!(conditional.conditional_selection, Some(expected_selection));
        assert_eq!(conditional.request.as_deref(), expected_request);
        assert_eq!(
            (conditional.span_start, conditional.span_end),
            (0, source.len())
        );
        if expected_text.is_empty() {
            assert_eq!(rendered.events.len(), 1);
        } else {
            assert_eq!(rendered.events[1].parent_id, Some(conditional.node_id));
        }
    }

    let plan = plan_text("🐈{#if true}two🐈?<missing.md>🐈{#endif}");
    let rendered = render(&plan, &json!({})).expect("render optional include event");
    let conditional = &rendered.events[0];
    let include = &rendered.events[2];
    assert_eq!(include.kind, RenderEventKind::Include);
    assert_eq!(include.include_policy, Some(IncludePolicy::Optional));
    assert_eq!(include.parent_id, Some(conditional.node_id));
    assert!(rendered.warnings.is_empty());
}

#[test]
fn optional_policy_suppresses_only_a_genuinely_missing_source() {
    let temp = tempfile::tempdir().expect("temporary root");
    fs::write(
        temp.path().join("entry.md"),
        "🐈{#if false}🐈?<bad.md>🐈{#endif}",
    )
    .expect("entry fixture");
    fs::write(temp.path().join("bad.md"), "🐈{#if}").expect("malformed child");

    let error = Planner::new(
        FileRoot::entry(temp.path()).expect("entry root"),
        [],
        SyntaxProfile::Unicode,
        Limits::default(),
    )
    .expect("planner")
    .plan("entry.md")
    .expect_err("existing malformed optional source must fail");
    assert_eq!(error.code, DiagnosticCode::Syntax);

    fs::write(temp.path().join("entry.md"), "🐈?</absolute.md>").expect("invalid path fixture");
    let error = Planner::new(
        FileRoot::entry(temp.path()).expect("entry root"),
        [],
        SyntaxProfile::Unicode,
        Limits::default(),
    )
    .expect("planner")
    .plan("entry.md")
    .expect_err("optional policy must not weaken path validation");
    assert_eq!(error.code, DiagnosticCode::IncludePath);
}

fn plan_text(source: &str) -> catsnack::Plan {
    let temp = tempfile::tempdir().expect("temporary root");
    fs::write(temp.path().join("entry.md"), source).expect("entry fixture");
    Planner::new(
        FileRoot::entry(temp.path()).expect("entry root"),
        [],
        SyntaxProfile::Unicode,
        Limits::default(),
    )
    .expect("planner")
    .plan("entry.md")
    .expect("plan")
}
