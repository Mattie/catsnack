//! Grouped invocation and CLI identity contracts.
mod support;

use predicates::prelude::*;
use std::fs;

#[test]
fn grouped_input_conflicts_fail_before_io() {
    let dir = tempfile::tempdir().unwrap();
    for args in [
        &["missing", "-"][..],
        &["-", "-"],
        &["missing", "b", "-o", "out"],
    ] {
        let (mut cmd, _home) = support::isolated_catsnack();
        cmd.current_dir(dir.path())
            .args(args)
            .assert()
            .code(2)
            .stdout("");
        assert!(!dir.path().join("out").exists());
    }
}

#[test]
fn identity_precedence_is_per_key_for_grouped_reads() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("entry"),
        "🐈{agent_harness}|🐈{agent_orchestrator}|🐈{agent_model}",
    )
    .unwrap();
    fs::write(
        dir.path().join("data"),
        r#"{"agent_orchestrator":"json","agent_model":"json"}"#,
    )
    .unwrap();
    let (mut cmd, _home) = support::isolated_catsnack();
    cmd.current_dir(dir.path())
        .args(["entry", "entry", "--data", "data", "-D", "agent_model=cli"])
        .env("CATSNACK_AGENT_HARNESS", "Mixed Case")
        .env("CATSNACK_AGENT_ORCHESTRATOR", "ignored")
        .env("CATSNACK_AGENT_MODEL", "ignored")
        .assert()
        .success()
        .stdout("Mixed Case|json|cli\nMixed Case|json|cli");
}

#[test]
fn check_uses_identity_defaults_but_requires_a_separate_environment_grant() {
    let (mut check, _home) = support::isolated_catsnack();
    check
        .args(["check", "-"])
        .env("CATSNACK_AGENT_MODEL", "model")
        .write_stdin("🐈{agent_model}")
        .assert()
        .success()
        .stderr("")
        .stdout("");
    let (mut denied, _home) = support::isolated_catsnack();
    denied
        .arg("-")
        .env("CATSNACK_AGENT_MODEL", "model")
        .write_stdin("🐈{env.CATSNACK_AGENT_MODEL}")
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("[E_ENV_DENIED]"));
}

#[test]
fn absent_and_empty_defaults_leave_keys_undefined() {
    let (mut cmd, _home) = support::isolated_catsnack();
    cmd.arg("-")
        .env("CATSNACK_AGENT_MODEL", "")
        .write_stdin("🐈{agent_model | default('empty')}|🐈{agent_harness | default('absent')}")
        .assert()
        .success()
        .stdout("empty|absent");
}

#[test]
fn labels_are_optional_and_start_on_their_own_line() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a"), "one").unwrap();
    fs::write(dir.path().join("b"), "two\r\n").unwrap();
    let (mut cmd, _home) = support::isolated_catsnack();
    cmd.current_dir(dir.path())
        .args(["--label", "a", "b", "a"])
        .assert()
        .success()
        .stdout("--- \"a\" ---\none\n--- \"b\" ---\ntwo\r\n--- \"a\" ---\none");
}

#[test]
fn grouped_reads_supply_only_missing_intermediate_lfs() {
    let dir = tempfile::tempdir().unwrap();
    for (name, body) in [
        ("a", "A"),
        ("empty", ""),
        ("b", "B\r\n"),
        ("c", "C\n"),
        ("last", "D"),
    ] {
        fs::write(dir.path().join(name), body).unwrap();
    }
    let (mut cmd, _home) = support::isolated_catsnack();
    cmd.current_dir(dir.path())
        .args(["a", "empty", "b", "c", "last"])
        .assert()
        .success()
        .stdout("A\n\nB\r\nC\nD");
}
