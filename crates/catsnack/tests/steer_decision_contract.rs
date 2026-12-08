use catsnack::{Limits, Planner, SyntaxProfile, render_with_decisions};
use serde_json::json;
use std::collections::BTreeMap;

fn plan(source: &str, profile: SyntaxProfile) -> Result<catsnack::Plan, catsnack::CatsnackError> {
    Planner::for_stdin(None, [], profile, Limits::default())
        .unwrap()
        .plan_bytes(source.as_bytes())
}

#[test]
fn steer_only_literal_questions_are_decisions() {
    assert_eq!(
        plan(
            "🐈{__catsnack_decisions.decision_0}",
            SyntaxProfile::Unicode
        )
        .unwrap_err()
        .code
        .as_str(),
        "E_DECISION"
    );
    for expression in [
        "decision(variable)",
        "decision()",
        "decision('')",
        "decision('  ')",
        "decision('a', 'b')",
        "decision(question='a')",
        "decision('a' 'b')",
        "decision",
    ] {
        let error = plan(&format!("🐈{{{expression}}}"), SyntaxProfile::Unicode).unwrap_err();
        assert_eq!(error.code.as_str(), "E_DECISION", "{expression}");
    }
    let valid = plan(
        "🐈{decision('It\\'s {chat.Opaque} 🐈{x}?')}🐈{\"decision('ignored')\"}",
        SyntaxProfile::Unicode,
    )
    .unwrap();
    assert_eq!(valid.decisions()[0].question, "It's {chat.Opaque} 🐈{x}?");
    assert_eq!(valid.decisions().len(), 1);
}

#[test]
fn steer_profiles_opacity_and_provenance_stay_intact() {
    for (profile, prefix, inactive) in [
        (SyntaxProfile::Unicode, "🐈", "CAT"),
        (SyntaxProfile::Ascii, "CAT", "🐈"),
    ] {
        let source = format!(
            "{prefix}{{#if decision('Unicode 🦊?')}}A\r\n{prefix}{{#else}}B{prefix}{{#endif}}{inactive}{{decision('inert')}}"
        );
        let planned = plan(&source, profile).unwrap();
        assert_eq!(planned.decisions().len(), 1);
        let answers = BTreeMap::from([(planned.decisions()[0].id.clone(), true)]);
        let rendered = render_with_decisions(&planned, &json!({}), &answers).unwrap();
        assert_eq!(
            rendered.text,
            format!("A\r\n{inactive}{{decision('inert')}}")
        );
        assert!(
            serde_json::to_string(&rendered.events)
                .unwrap()
                .contains("decision('Unicode 🦊?')")
        );
        assert_eq!(
            render_with_decisions(&planned, &json!({"__catsnack_decisions": {}}), &answers)
                .unwrap_err()
                .code
                .as_str(),
            "E_CONTEXT"
        );
        assert_eq!(
            render_with_decisions(
                &planned,
                &json!({}),
                &BTreeMap::from([("unknown".into(), true)])
            )
            .unwrap_err()
            .code
            .as_str(),
            "E_DECISION"
        );
    }
    for source in [
        "🐈// 🐈{decision('ignored')}\n",
        "🐈{#raw}\n🐈{decision('ignored')}",
        "🐈🐈{decision('ignored')}",
    ] {
        assert!(
            plan(source, SyntaxProfile::Unicode)
                .unwrap()
                .decisions()
                .is_empty()
        );
    }
}
