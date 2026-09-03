//! Goal G3_AUTHORITY: ambient authority is denied and failed output is uncommitted.

mod support;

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

    let (mut command, _home) = support::isolated_catsnack();
    command.arg(entry);

    command
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("outside canary").not())
        .stderr(predicate::str::contains("[E_INCLUDE_PATH]"));
}

#[test]
fn traversal_to_a_missing_outside_entry_is_still_rejected() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    let root = temp.path().join("root");
    fs::create_dir(&root).expect("root directory");
    let entry = root.join("entry.md");
    for source in [
        "🐈?<../missing-outside.md>",
        "🐈<../missing-outside.md>",
        "🐈!<../missing-outside.md>",
    ] {
        fs::write(&entry, source).expect("entry fixture");
        let (mut command, _home) = support::isolated_catsnack();
        command.arg(&entry);

        command
            .assert()
            .failure()
            .stdout("")
            .stderr(predicate::str::contains("[E_INCLUDE_PATH]"));
    }
}

#[test]
fn denied_environment_reference_leaves_existing_output_unchanged_and_secret_free() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    let entry = temp.path().join("entry.md");
    let output = temp.path().join("output.md");
    fs::write(&entry, "Secret: 🐈{env.CATSNACK_TEST_SECRET}").expect("entry fixture");
    fs::write(&output, "previous output").expect("existing output");

    let (mut command, _home) = support::isolated_catsnack();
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

    let (mut command, _home) = support::isolated_catsnack();
    command.arg(&entry).arg("-o").arg(&output);

    command
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("[E_OUTPUT_IDENTITY]"));
    assert_eq!(fs::read_to_string(entry).expect("source intact"), "source");
}

#[test]
fn a_required_include_in_an_unselected_arm_fails_before_output() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    let entry = temp.path().join("entry.md");
    fs::write(
        &entry,
        "🐈{#if false}🐈!<missing-required.md>🐈{#endif}safe",
    )
    .expect("entry fixture");

    let (mut command, _home) = support::isolated_catsnack();
    command.arg(entry);

    command
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("[E_REQUIRED_INCLUDE]"))
        .stderr(predicate::str::contains("missing-required.md"));
}

#[test]
fn an_environment_reference_in_an_unselected_arm_still_requires_authority() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    let entry = temp.path().join("entry.md");
    fs::write(
        &entry,
        concat!(
            "🐈{#if true}safe",
            "🐈{#else}🐈{env.CATSNACK_UNSELECTED_SECRET}",
            "🐈{#endif}",
        ),
    )
    .expect("entry fixture");

    let (mut command, _home) = support::isolated_catsnack();
    command
        .arg(entry)
        .env("CATSNACK_UNSELECTED_SECRET", "unselected-secret-canary");

    command
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("[E_ENV_DENIED]"))
        .stderr(predicate::str::contains("unselected-secret-canary").not());
}
