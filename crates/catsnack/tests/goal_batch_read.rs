//! One batch-read Goal and two companion Goals at the CLI boundary.
mod support;

use predicates::prelude::*;
use std::fs;

#[test]
fn batch_reads_documents_in_order_with_shared_identity_and_local_includes() {
    let temp = tempfile::tempdir().unwrap();
    for (directory, text) in [("one", "first"), ("two", "second")] {
        let root = temp.path().join(directory);
        fs::create_dir(&root).unwrap();
        fs::write(root.join("part.md"), text).unwrap();
        fs::write(root.join("entry.md"), "🐈!<part.md> 🐈{agent_harness}").unwrap();
    }
    let (mut command, _home) = support::isolated_catsnack();
    command.current_dir(temp.path()).args([
        "one/entry.md",
        "two/entry.md",
        "-D",
        "agent_harness=codex",
    ]);
    command
        .assert()
        .success()
        .stderr("")
        .stdout("first codex\nsecond codex");
}

#[test]
fn a_later_failure_retains_only_the_successful_prefix() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("good.md"), "good").unwrap();
    fs::write(temp.path().join("bad.md"), "🐈!<missing.md>").unwrap();
    let (mut command, _home) = support::isolated_catsnack();
    command.current_dir(temp.path()).args(["good.md", "bad.md"]);
    command
        .assert()
        .failure()
        .code(1)
        .stdout("good\n")
        .stderr(predicate::str::contains("[E_REQUIRED_INCLUDE]"));
}

#[test]
fn batching_does_not_grant_one_document_access_to_another_root() {
    let temp = tempfile::tempdir().unwrap();
    fs::create_dir(temp.path().join("one")).unwrap();
    fs::create_dir(temp.path().join("two")).unwrap();
    fs::write(temp.path().join("one/entry.md"), "🐈!<../two/entry.md>").unwrap();
    fs::write(temp.path().join("two/entry.md"), "private").unwrap();
    let (mut command, _home) = support::isolated_catsnack();
    command
        .current_dir(temp.path())
        .args(["one/entry.md", "two/entry.md"]);
    command
        .assert()
        .failure()
        .code(1)
        .stdout("")
        .stderr(predicate::str::contains("[E_INCLUDE_PATH]"));
}
