//! Shared byte-level conformance corpus runner for the native CLI.

mod support;

use base64::Engine;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;

#[derive(Deserialize)]
struct Corpus {
    format_version: u32,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    syntax: String,
    target_os: Option<String>,
    entry: String,
    files: BTreeMap<String, String>,
    #[serde(default)]
    roots: BTreeMap<String, String>,
    context: serde_json::Value,
    decisions: Option<BTreeMap<String, bool>>,
    expected_output: Option<String>,
    expected_error: Option<String>,
}

#[test]
fn native_cli_matches_the_shared_conformance_corpus() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let corpus_path = manifest.join("../../conformance/cases.json");
    let corpus: Corpus =
        serde_json::from_slice(&fs::read(&corpus_path).expect("read conformance corpus"))
            .expect("parse conformance corpus");
    assert_eq!(corpus.format_version, 1);

    for case in corpus.cases {
        if case.decisions.is_some() {
            run_decision_case(case);
        } else {
            run_case(case);
        }
    }
}

fn run_decision_case(case: Case) {
    use catsnack::{FileRoot, Limits, Planner, SyntaxProfile, render_with_decisions};
    let temp = tempfile::tempdir().unwrap();
    for (relative, encoded) in &case.files {
        let path = temp.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            path,
            base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .unwrap(),
        )
        .unwrap();
    }
    let roots = case
        .roots
        .iter()
        .map(|(name, relative)| FileRoot::named(name, temp.path().join(relative)).unwrap())
        .collect::<Vec<_>>();
    let profile = if case.syntax == "ascii" {
        SyntaxProfile::Ascii
    } else {
        SyntaxProfile::Unicode
    };
    let result = Planner::new(
        FileRoot::entry(temp.path()).unwrap(),
        roots,
        profile,
        Limits::default(),
    )
    .unwrap()
    .plan(&case.entry)
    .and_then(|plan| render_with_decisions(&plan, &case.context, case.decisions.as_ref().unwrap()));
    match (result, case.expected_output, case.expected_error) {
        (Ok(rendered), Some(encoded), None) => assert_eq!(
            rendered.text.as_bytes(),
            base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .unwrap(),
            "{} output",
            case.id
        ),
        (Err(error), None, Some(code)) => {
            assert_eq!(error.code.as_str(), code, "{} diagnostic", case.id)
        }
        (result, _, _) => panic!("{} unexpected result: {result:?}", case.id),
    }
}

fn run_case(case: Case) {
    let temp = tempfile::tempdir().expect("temporary case root");
    for (relative, encoded) in &case.files {
        let path = temp.path().join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("fixture parent");
        }
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .expect("base64 source");
        fs::write(path, bytes).expect("source fixture");
    }
    let context_path = temp.path().join("context.json");
    fs::write(
        &context_path,
        serde_json::to_vec(&case.context).expect("context JSON"),
    )
    .expect("context fixture");

    let (mut command, _home) = support::isolated_catsnack();
    command
        .arg(temp.path().join(&case.entry))
        .arg("--syntax")
        .arg(&case.syntax)
        .arg("--data")
        .arg(&context_path);
    if let Some(target_os) = &case.target_os {
        command.arg("--target-os").arg(target_os);
    }
    for (name, relative) in &case.roots {
        command
            .arg("--root")
            .arg(format!("{name}={}", temp.path().join(relative).display()));
    }
    let output = command.output().expect("run conformance case");

    match (case.expected_output, case.expected_error) {
        (Some(encoded), None) => {
            assert!(
                output.status.success(),
                "{} failed: {}",
                case.id,
                String::from_utf8_lossy(&output.stderr)
            );
            let expected = base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .expect("base64 expected output");
            assert_eq!(output.stdout, expected, "{} output", case.id);
            assert!(output.stderr.is_empty(), "{} stderr", case.id);
        }
        (None, Some(code)) => {
            assert!(!output.status.success(), "{} unexpectedly passed", case.id);
            assert!(output.stdout.is_empty(), "{} stdout", case.id);
            assert!(
                String::from_utf8_lossy(&output.stderr).contains(&format!("[{code}]")),
                "{} diagnostic: {}",
                case.id,
                String::from_utf8_lossy(&output.stderr)
            );
        }
        _ => panic!("{} must declare exactly one expectation", case.id),
    }
}
