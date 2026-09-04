//! Goals G9_RAW_DOC, G10_RAW_INCLUDE, and G11_RAW_CAT.
//! Steer coverage: edge grammar, provenance, limits, and CLI errors.

mod support;

use catsnack::{FileRoot, Limits, Planner, RenderEventKind, SyntaxProfile, render};
use serde_json::json;
use std::fs;

#[test]
fn raw_document_preserves_frontmatter_and_examples_without_authority() {
    let temp = tempfile::tempdir().unwrap();
    let body = "---\nname: example\n---\n# Examples\n🐈{env.SECRET}\n🐈!<missing.md>\n🐈{broken\n🐈🐈{name}\n";
    let path = temp.path().join("SKILL.md");
    fs::write(&path, format!("{body}<!-- 🐈{{#raw}} -->\n\t\n")).unwrap();
    let (mut command, _home) = support::isolated_catsnack();
    command
        .arg(&path)
        .assert()
        .success()
        .stdout(format!("{body}\t\n"))
        .stderr("");
    let (mut command, _home) = support::isolated_catsnack();
    command
        .arg("check")
        .arg(&path)
        .assert()
        .success()
        .stdout("")
        .stderr("");
}

#[test]
fn raw_child_stays_frozen_while_parent_expands_with_exact_provenance() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("entry.md"), "🐈{name}|🐈!<child.md>|end").unwrap();
    let body = "🐈{env.SECRET}\n🐈!<missing.md>\n";
    let child = format!("{body}<!-- 🐈{{#raw}} -->\r\n \t\n");
    fs::write(temp.path().join("child.md"), &child).unwrap();
    let plan = Planner::new(
        FileRoot::entry(temp.path()).unwrap(),
        [],
        SyntaxProfile::Unicode,
        Limits::default(),
    )
    .unwrap()
    .plan("entry.md")
    .unwrap();
    assert_eq!(
        plan.required_references()
            .iter()
            .map(|r| r.name.as_str())
            .collect::<Vec<_>>(),
        ["name"]
    );
    assert_eq!(plan.source_paths().len(), 2);
    fs::write(temp.path().join("child.md"), "changed").unwrap();
    let result = render(&plan, &json!({"name": "parent"})).unwrap();
    assert_eq!(result.text, format!("parent|{body} \t\n|end"));
    let literals: Vec<_> = result
        .events
        .iter()
        .filter(|e| e.kind == RenderEventKind::Literal && e.source.ends_with("child.md"))
        .collect();
    assert_eq!(literals.len(), 2);
    assert_eq!(literals[0].span_start, 0);
    assert_eq!(literals[0].span_end, body.len());
    assert_eq!(literals[1].span_start, child.len() - 3);
    assert_eq!(literals[1].span_end, child.len());
    let include = result
        .events
        .iter()
        .find(|e| e.kind == RenderEventKind::Include)
        .unwrap();
    assert!(
        literals
            .iter()
            .all(|e| e.parent_id == Some(include.node_id))
    );
    assert!(result.warnings.is_empty());
}

#[test]
fn cat_copies_file_and_stdin_as_arbitrary_bytes() {
    let temp = tempfile::tempdir().unwrap();
    let mut bytes = b"\xef\xbb\xbf\xff\0\r\nCAT{#raw}\n".to_vec();
    // Cross several copy-buffer boundaries and exercise every byte value.
    bytes.extend((0..=255).cycle().take(150_000));
    let path = temp.path().join("bytes.bin");
    fs::write(&path, &bytes).unwrap();
    let (mut command, _home) = support::isolated_catsnack();
    command
        .arg("cat")
        .arg(path)
        .assert()
        .success()
        .stdout(bytes.clone())
        .stderr("");
    let (mut command, _home) = support::isolated_catsnack();
    command
        .args(["cat", "-"])
        .write_stdin(bytes.as_slice())
        .assert()
        .success()
        .stdout(bytes)
        .stderr("");
}
