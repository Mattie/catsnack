use catsnack::{FileRoot, Limits, Planner, SyntaxProfile, render_with_decisions};
use serde_json::json;
use std::collections::BTreeMap;

#[test]
fn goal_decisions_are_discovered_in_every_arm_and_render_offline() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("entry.md"), "🐈!<child.md>🐈{#if false}🐈{#if decision('Other?')}unused🐈{#endif}🐈{#endif}🐈{#if decision('Medical?')}yes🐈{#endif}").unwrap();
    std::fs::write(
        dir.path().join("child.md"),
        "🐈{#if decision('Medical?')}first🐈{#endif}",
    )
    .unwrap();
    let plan = Planner::new(
        FileRoot::entry(dir.path()).unwrap(),
        [],
        SyntaxProfile::Unicode,
        Limits::default(),
    )
    .unwrap()
    .plan("entry.md")
    .unwrap();
    assert_eq!(plan.decisions().len(), 2);
    assert_eq!(plan.decisions()[0].question, "Medical?");
    assert_eq!(plan.decisions()[0].sources.len(), 2);
    assert!(plan.required_references().is_empty());
    let answers = plan
        .decisions()
        .iter()
        .map(|decision| (decision.id.clone(), decision.question == "Medical?"))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(
        render_with_decisions(&plan, &json!({}), &answers)
            .unwrap()
            .text,
        "firstyes"
    );
    assert_eq!(
        render_with_decisions(&plan, &json!({}), &BTreeMap::new())
            .unwrap_err()
            .code
            .as_str(),
        "E_DECISION"
    );
}
