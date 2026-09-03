//! Steer coverage for bounded planning, root authority, and provenance.

use catsnack::{DiagnosticCode, FileRoot, Limits, Planner, RenderEventKind, SyntaxProfile, render};
use serde_json::json;
use std::fs;

#[test]
fn include_cycles_report_the_complete_call_chain() {
    let temp = tempfile::tempdir().expect("temporary root");
    fs::write(temp.path().join("a.md"), "🐈<b.md>").expect("a");
    fs::write(temp.path().join("b.md"), "🐈<a.md>").expect("b");

    let error = planner(temp.path(), Limits::default())
        .plan("a.md")
        .expect_err("cycle must fail");

    assert_eq!(error.code, DiagnosticCode::Cycle);
    assert_eq!(error.include_stack.len(), 2);
    assert!(error.message.contains("a.md"));
}

#[test]
fn include_depth_counts_the_entry_as_depth_one() {
    let temp = tempfile::tempdir().expect("temporary root");
    fs::write(temp.path().join("a.md"), "🐈<b.md>").expect("a");
    fs::write(temp.path().join("b.md"), "b").expect("b");
    let limits = Limits {
        include_depth: 1,
        ..Limits::default()
    };

    let error = planner(temp.path(), limits)
        .plan("a.md")
        .expect_err("depth two must fail");

    assert_eq!(error.code, DiagnosticCode::LimitIncludeDepth);
}

#[test]
fn in_root_parent_segments_are_allowed_after_capability_resolution() {
    let temp = tempfile::tempdir().expect("temporary root");
    let nested = temp.path().join("nested");
    fs::create_dir(&nested).expect("nested directory");
    fs::write(nested.join("entry.md"), "🐈<../part.md>").expect("entry");
    fs::write(temp.path().join("part.md"), "inside").expect("part");

    let plan = planner(temp.path(), Limits::default())
        .plan("nested/entry.md")
        .expect("in-root parent include");

    assert_eq!(render(&plan, &json!({})).expect("render").text, "inside");
}

#[test]
fn source_and_output_limits_fail_before_crossing_the_boundary() {
    let temp = tempfile::tempdir().expect("temporary root");
    fs::write(temp.path().join("entry.md"), "four").expect("entry");
    let source_limits = Limits {
        source_bytes_per_file: 3,
        ..Limits::default()
    };
    let error = planner(temp.path(), source_limits)
        .plan("entry.md")
        .expect_err("source limit");
    assert_eq!(error.code, DiagnosticCode::LimitSourceFile);

    let output_limits = Limits {
        expanded_output_bytes: 3,
        ..Limits::default()
    };
    let plan = planner(temp.path(), output_limits)
        .plan("entry.md")
        .expect("plan");
    let error = render(&plan, &json!({})).expect_err("output limit");
    assert_eq!(error.code, DiagnosticCode::LimitOutput);
}

#[test]
fn conditional_arm_and_expanded_depth_limits_fail_during_planning() {
    let temp = tempfile::tempdir().expect("temporary root");
    fs::write(
        temp.path().join("entry.md"),
        "🐈{#if first}one🐈{#else}two🐈{#endif}",
    )
    .expect("arm fixture");
    let arm_limits = Limits {
        conditional_arms: 1,
        ..Limits::default()
    };
    let error = planner(temp.path(), arm_limits)
        .plan("entry.md")
        .expect_err("second arm must exceed the limit");
    assert_eq!(error.code, DiagnosticCode::LimitConditionalArms);

    fs::write(
        temp.path().join("entry.md"),
        "🐈{#if true}🐈<child.md>🐈{#endif}",
    )
    .expect("entry depth fixture");
    fs::write(temp.path().join("child.md"), "🐈{#if true}child🐈{#endif}")
        .expect("child depth fixture");
    let depth_limits = Limits {
        conditional_depth: 1,
        ..Limits::default()
    };
    let error = planner(temp.path(), depth_limits)
        .plan("entry.md")
        .expect_err("expanded conditional depth must include child sources");
    assert_eq!(error.code, DiagnosticCode::LimitConditionalDepth);
}

#[test]
fn conditional_arm_limit_is_cumulative_across_included_sources() {
    let temp = tempfile::tempdir().expect("temporary root");
    fs::write(
        temp.path().join("entry.md"),
        "🐈{#if true}🐈<child.md>🐈{#endif}",
    )
    .expect("entry fixture");
    let child = "🐈{#if false}if🐈{#else}else🐈{#endif}";
    fs::write(temp.path().join("child.md"), child).expect("child fixture");
    let limits = Limits {
        conditional_arms: 2,
        ..Limits::default()
    };

    let error = planner(temp.path(), limits)
        .plan("entry.md")
        .expect_err("the child else arm crosses the expanded limit");

    assert_eq!(error.code, DiagnosticCode::LimitConditionalArms);
    let source = error.source.expect("overflowing arm location");
    assert!(source.path.ends_with("child.md"));
    assert_eq!(source.byte_offset, child.find("🐈{#else}").unwrap());
    assert_eq!((source.line, source.column), (1, 15));
    assert_eq!(error.include_stack.len(), 1);
    assert!(error.include_stack[0].path.ends_with("entry.md"));
}

#[test]
fn invalid_utf8_reports_the_first_invalid_byte() {
    let temp = tempfile::tempdir().expect("temporary root");
    fs::write(temp.path().join("entry.md"), [b'a', b'\n', 0xFF]).expect("entry");

    let error = planner(temp.path(), Limits::default())
        .plan("entry.md")
        .expect_err("UTF-8 must fail");

    assert_eq!(error.code, DiagnosticCode::Utf8);
    let source = error.source.expect("source location");
    assert_eq!((source.line, source.column, source.byte_offset), (2, 1, 2));
}

#[test]
fn include_and_child_events_preserve_parent_provenance() {
    let temp = tempfile::tempdir().expect("temporary root");
    fs::write(temp.path().join("entry.md"), "🐈<part.md>").expect("entry");
    fs::write(temp.path().join("part.md"), "🐈{name}").expect("part");
    let plan = planner(temp.path(), Limits::default())
        .plan("entry.md")
        .expect("plan");

    let rendered = render(&plan, &json!({"name": "M"})).expect("render");

    assert_eq!(rendered.text, "M");
    assert_eq!(rendered.events[0].kind, RenderEventKind::Include);
    assert_eq!(rendered.events[1].kind, RenderEventKind::Value);
    assert_eq!(
        rendered.events[1].parent_id,
        Some(rendered.events[0].node_id)
    );
    assert_eq!(rendered.events[0].request.as_deref(), Some("part.md"));
}

#[test]
fn symlinks_can_resolve_inside_the_root_and_cannot_escape_it() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    let root = temp.path().join("root");
    fs::create_dir(&root).expect("root");
    fs::write(root.join("inside.md"), "inside").expect("inside target");
    fs::write(temp.path().join("outside.md"), "outside canary").expect("outside target");
    if let Err(error) = create_file_symlink(
        std::path::Path::new("inside.md"),
        &root.join("inside-link.md"),
    ) {
        eprintln!("symlink fixture unavailable on this runner: {error}");
        return;
    }
    create_file_symlink(
        std::path::Path::new("../outside.md"),
        &root.join("outside-link.md"),
    )
    .expect("outside symlink");

    fs::write(root.join("entry.md"), "🐈<inside-link.md>").expect("entry");
    let plan = planner(&root, Limits::default())
        .plan("entry.md")
        .expect("in-root symlink");
    assert_eq!(render(&plan, &json!({})).expect("render").text, "inside");

    fs::write(root.join("entry.md"), "🐈<outside-link.md>").expect("entry update");
    let error = planner(&root, Limits::default())
        .plan("entry.md")
        .expect_err("escaping symlink must fail");
    assert_eq!(error.code, DiagnosticCode::IncludePath);
    assert!(!error.message.contains("outside canary"));
}

fn planner(path: &std::path::Path, limits: Limits) -> Planner {
    Planner::new(
        FileRoot::entry(path).expect("entry root"),
        [],
        SyntaxProfile::Unicode,
        limits,
    )
    .expect("planner")
}

#[cfg(unix)]
fn create_file_symlink(target: &std::path::Path, link: &std::path::Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(windows)]
fn create_file_symlink(target: &std::path::Path, link: &std::path::Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_file(target, link)
}
