//! Steer coverage for G1_RENDER_TREE and G3_AUTHORITY at the command boundary.

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;

#[test]
fn stdin_uses_only_the_explicit_root_for_relative_includes() {
    let temp = tempfile::tempdir().expect("temporary root");
    fs::write(temp.path().join("part.md"), "included 🐈{name}").expect("include fixture");
    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");
    command
        .arg("-")
        .arg("--root-dir")
        .arg(temp.path())
        .arg("-D")
        .arg("name=cat")
        .write_stdin("start 🐈<part.md> end");

    command.assert().success().stdout("start included cat end");
}

#[test]
fn plain_stdin_needs_no_filesystem_root() {
    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");
    command
        .arg("-")
        .arg("-D")
        .arg("name=cat")
        .write_stdin("ordinary {{ braces }} and 🐈{name}");

    command
        .assert()
        .success()
        .stdout("ordinary {{ braces }} and cat");
}

#[test]
fn stdin_relative_include_without_a_root_fails_closed() {
    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");
    command.arg("-").write_stdin("🐈<part.md>");

    command
        .assert()
        .failure()
        .code(1)
        .stdout("")
        .stderr(predicate::str::contains("[E_ROOT]"));
}

#[test]
fn missing_input_is_a_usage_error() {
    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");

    command
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("Usage:"));
}

#[test]
fn ascii_profile_is_exclusive_and_named_roots_are_explicit() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    let entry_root = temp.path().join("entry");
    let skill_root = temp.path().join("skill");
    fs::create_dir(&entry_root).expect("entry root");
    fs::create_dir(&skill_root).expect("skill root");
    fs::write(
        entry_root.join("entry.md"),
        "CAT<%SKILLDIR%/part.md>|🐈{name}|CAT{name}",
    )
    .expect("entry fixture");
    fs::write(skill_root.join("part.md"), "named").expect("named include");
    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");
    command
        .arg(entry_root.join("entry.md"))
        .arg("--syntax")
        .arg("ascii")
        .arg("--root")
        .arg(format!("SKILLDIR={}", skill_root.display()))
        .arg("-D")
        .arg("name=Mattie");

    command.assert().success().stdout("named|🐈{name}|Mattie");
}

#[test]
fn check_is_silent_and_still_evaluates_values() {
    let temp = tempfile::tempdir().expect("temporary root");
    let entry = temp.path().join("entry.md");
    fs::write(&entry, "🐈{missing}").expect("entry fixture");

    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");
    command.arg("check").arg(entry);

    command
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("[E_UNDEFINED]"));
}

#[test]
fn successful_output_replaces_an_existing_file() {
    let temp = tempfile::tempdir().expect("temporary root");
    let entry = temp.path().join("entry.md");
    let output = temp.path().join("output.md");
    fs::write(&entry, "new 🐈{value}").expect("entry fixture");
    fs::write(&output, "old").expect("old output");

    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");
    command
        .arg(entry)
        .arg("-D")
        .arg("value=text")
        .arg("-o")
        .arg(&output);

    command.assert().success().stdout("");
    assert_eq!(fs::read_to_string(output).expect("new output"), "new text");
}

#[test]
fn json_diagnostics_are_one_safe_object() {
    let temp = tempfile::tempdir().expect("temporary root");
    let entry = temp.path().join("entry.md");
    fs::write(&entry, "🐈{missing}").expect("entry fixture");

    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");
    command.arg(entry).arg("--diagnostic-format").arg("json");
    let output = command.output().expect("command output");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let diagnostic: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("JSON diagnostic");
    assert_eq!(diagnostic["code"], "E_UNDEFINED");
    assert_eq!(diagnostic["source"]["line"], 1);
}

#[test]
fn direct_values_override_json_and_explicit_env_overrides_the_process() {
    let temp = tempfile::tempdir().expect("temporary root");
    let entry = temp.path().join("entry.md");
    let data = temp.path().join("context.json");
    fs::write(&entry, "🐈{name}|🐈{env.CATSNACK_PRECEDENCE}").expect("entry");
    fs::write(
        &data,
        r#"{"name":"json","env":{"CATSNACK_PRECEDENCE":"explicit"}}"#,
    )
    .expect("context");

    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");
    command
        .arg(entry)
        .arg("--data")
        .arg(data)
        .arg("-D")
        .arg("name=direct")
        .arg("--allow-env")
        .arg("CATSNACK_PRECEDENCE")
        .env("CATSNACK_PRECEDENCE", "process");

    command.assert().success().stdout("direct|explicit");
}

#[test]
fn an_allowed_absent_environment_value_can_use_default() {
    let temp = tempfile::tempdir().expect("temporary root");
    let entry = temp.path().join("entry.md");
    fs::write(
        &entry,
        "🐈{env.CATSNACK_DEFINITELY_ABSENT | default(\"fallback\")}",
    )
    .expect("entry");

    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");
    command
        .arg(entry)
        .arg("--allow-env")
        .arg("CATSNACK_DEFINITELY_ABSENT")
        .env_remove("CATSNACK_DEFINITELY_ABSENT");

    command.assert().success().stdout("fallback");
}

#[test]
fn static_authority_checks_are_conservative_across_runtime_branches() {
    let temp = tempfile::tempdir().expect("temporary root");
    let entry = temp.path().join("entry.md");
    fs::write(&entry, "🐈{false and env.CATSNACK_BRANCH_SECRET}").expect("entry");

    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");
    command.arg(entry);

    command
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("[E_ENV_DENIED]"));
}
