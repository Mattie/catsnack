//! Steer coverage for G8_CONDITIONAL_SOURCE at the library boundary.

use catsnack::{
    ConditionalSelection, DiagnosticCode, FileRoot, IncludePolicy, Limits, Planner,
    RenderEventKind, SyntaxProfile, TargetOs, render,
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
fn frozen_os_defines_select_exactly_one_supported_target_or_the_fallback() {
    let source = concat!(
        "🐈{#if os.windows}windows",
        "🐈{#elif os.linux}linux",
        "🐈{#elif os.macos}macos",
        "🐈{#else}other",
        "🐈{#endif}",
    );
    let cases = [
        (TargetOs::Windows, "windows", "os.windows"),
        (TargetOs::Linux, "linux", "os.linux"),
        (TargetOs::Macos, "macos", "os.macos"),
        (TargetOs::Other, "other", ""),
    ];

    for (target, expected_text, expected_request) in cases {
        let plan = plan_text_for_target(source, target);
        let references: Vec<_> = plan
            .required_references()
            .iter()
            .map(|reference| reference.name.as_str())
            .collect();
        assert_eq!(references, ["os.windows", "os.linux", "os.macos"]);

        let rendered = render(&plan, &json!({})).expect("render OS target");
        assert_eq!(rendered.text, expected_text);
        assert_eq!(
            rendered.events[0].request.as_deref().unwrap_or_default(),
            expected_request
        );
        assert!(rendered.warnings.is_empty());
    }
}

#[test]
fn planner_defaults_to_the_compiled_host_without_charging_context_bytes_for_os() {
    let source = concat!(
        "🐈{#if os.windows}windows",
        "🐈{#elif os.linux}linux",
        "🐈{#elif os.macos}macos",
        "🐈{#else}other",
        "🐈{#endif}",
    );
    let expected = match TargetOs::current() {
        TargetOs::Windows => "windows",
        TargetOs::Linux => "linux",
        TargetOs::Macos => "macos",
        TargetOs::Other => "other",
    };
    let limits = Limits {
        context_json_bytes: 2,
        ..Limits::default()
    };
    let temp = tempfile::tempdir().expect("temporary root");
    fs::write(temp.path().join("entry.md"), source).expect("entry fixture");
    let plan = Planner::new(
        FileRoot::entry(temp.path()).expect("entry root"),
        [],
        SyntaxProfile::Unicode,
        limits,
    )
    .expect("planner")
    .plan("entry.md")
    .expect("plan");

    let rendered = render(&plan, &json!({})).expect("render host default");
    assert_eq!(rendered.text, expected);
}

#[test]
fn every_os_include_is_planned_but_only_the_selected_source_renders() {
    let temp = tempfile::tempdir().expect("temporary root");
    fs::write(
        temp.path().join("entry.md"),
        concat!(
            "🐈{#if os.windows}🐈!<windows.md>",
            "🐈{#elif os.linux}🐈!<linux.md>",
            "🐈{#elif os.macos}🐈!<macos.md>",
            "🐈{#endif}",
        ),
    )
    .expect("entry fixture");
    for (name, text) in [
        ("windows.md", "windows"),
        ("linux.md", "linux"),
        ("macos.md", "macos"),
    ] {
        fs::write(temp.path().join(name), text).expect("OS fixture");
    }

    let plan = Planner::new(
        FileRoot::entry(temp.path()).expect("entry root"),
        [],
        SyntaxProfile::Unicode,
        Limits::default(),
    )
    .expect("planner")
    .with_target_os(TargetOs::Linux)
    .plan("entry.md")
    .expect("plan");
    assert_eq!(plan.source_paths().len(), 4);

    let rendered = render(&plan, &json!({})).expect("render selected source");
    assert_eq!(rendered.text, "linux");
    assert_eq!(
        rendered
            .events
            .iter()
            .filter(|event| event.kind == RenderEventKind::Include)
            .count(),
        1
    );
}

#[test]
fn caller_context_cannot_replace_the_frozen_os_object() {
    let plan = plan_text_for_target("🐈{#if os.windows}yes🐈{#endif}", TargetOs::Windows);
    let error =
        render(&plan, &json!({"os": {"windows": false}})).expect_err("reserved context must fail");
    assert_eq!(error.code, DiagnosticCode::Context);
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
    plan_text_for_target(source, TargetOs::current())
}

fn plan_text_for_target(source: &str, target_os: TargetOs) -> catsnack::Plan {
    let temp = tempfile::tempdir().expect("temporary root");
    fs::write(temp.path().join("entry.md"), source).expect("entry fixture");
    Planner::new(
        FileRoot::entry(temp.path()).expect("entry root"),
        [],
        SyntaxProfile::Unicode,
        Limits::default(),
    )
    .expect("planner")
    .with_target_os(target_os)
    .plan("entry.md")
    .expect("plan")
}
