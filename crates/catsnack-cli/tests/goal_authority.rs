//! Goal G3_AUTHORITY: ambient authority is denied and failed output is uncommitted.

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;

#[test]
fn traversal_outside_the_entry_root_is_rejected() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    let root = temp.path().join("root");
    fs::create_dir(&root).expect("root directory");
    fs::write(temp.path().join("outside.md"), "outside canary").expect("outside canary");
    let entry = root.join("entry.md");
    fs::write(&entry, "🐈<../outside.md>").expect("entry fixture");

    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");
    command.arg(entry);

    command
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("outside canary").not())
        .stderr(predicate::str::contains("[E_INCLUDE_PATH]"));
}

#[test]
fn denied_environment_reference_leaves_existing_output_unchanged_and_secret_free() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    let entry = temp.path().join("entry.md");
    let output = temp.path().join("output.md");
    fs::write(&entry, "Secret: 🐈{env.CATSNACK_TEST_SECRET}").expect("entry fixture");
    fs::write(&output, "previous output").expect("existing output");

    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");
    command
        .arg(entry)
        .arg("-o")
        .arg(&output)
        .env("CATSNACK_TEST_SECRET", "canary-value-must-not-leak");

    command
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("[E_ENV_DENIED]"))
        .stderr(predicate::str::contains("canary-value-must-not-leak").not());
    assert_eq!(
        fs::read_to_string(output).expect("output remains readable"),
        "previous output"
    );
}

#[test]
fn output_hard_linked_to_a_source_is_rejected() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    let entry = temp.path().join("entry.md");
    let output = temp.path().join("alias.md");
    fs::write(&entry, "source").expect("entry fixture");
    fs::hard_link(&entry, &output).expect("hard-link fixture");

    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");
    command.arg(&entry).arg("-o").arg(&output);

    command
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("[E_OUTPUT_IDENTITY]"));
    assert_eq!(fs::read_to_string(entry).expect("source intact"), "source");
}
