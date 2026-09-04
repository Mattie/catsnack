//! Steer coverage for G1_RENDER_TREE and G3_AUTHORITY at the command boundary.

mod support;

use predicates::prelude::*;
use std::fs;

#[test]
fn stdin_uses_only_the_explicit_root_for_relative_includes() {
    let temp = tempfile::tempdir().expect("temporary root");
    fs::write(temp.path().join("part.md"), "included 🐈{name}").expect("include fixture");
    let (mut command, _home) = support::isolated_catsnack();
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
    let (mut command, _home) = support::isolated_catsnack();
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
    let (mut command, _home) = support::isolated_catsnack();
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
    let (mut command, _home) = support::isolated_catsnack();

    command
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("Usage:"));
}

#[test]
fn missing_top_level_entry_remains_an_error() {
    let temp = tempfile::tempdir().expect("temporary root");
    let missing = temp.path().join("missing.md");

    let (mut command, _home) = support::isolated_catsnack();
    command.arg(missing);

    command
        .assert()
        .failure()
        .code(1)
        .stdout("")
        .stderr(predicate::str::contains("[E_INCLUDE_PATH]"));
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
    let (mut command, _home) = support::isolated_catsnack();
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
fn check_reports_missing_values_as_warnings() {
    let temp = tempfile::tempdir().expect("temporary root");
    let entry = temp.path().join("entry.md");
    fs::write(&entry, "🐈{missing}").expect("entry fixture");

    let (mut command, _home) = support::isolated_catsnack();
    command.arg("check").arg(entry);

    command
        .assert()
        .success()
        .stdout("")
        .stderr(predicate::str::contains("[W_MISSING_ENTRY]"));
}

#[test]
fn warn_missing_reports_omitted_entries_without_failing_render() {
    let temp = tempfile::tempdir().expect("temporary root");
    let entry = temp.path().join("entry.md");
    fs::write(&entry, "before🐈<missing.md>🐈{missing_value}after").expect("entry fixture");

    let (mut command, _home) = support::isolated_catsnack();
    command.arg(&entry).arg("--warn-missing");

    command
        .assert()
        .success()
        .stdout("beforeafter")
        .stderr(predicate::str::contains("[W_MISSING_ENTRY]").count(2))
        .stderr(predicate::str::contains("missing.md"));
}

#[test]
fn check_reports_missing_entries_as_warnings() {
    let temp = tempfile::tempdir().expect("temporary root");
    let entry = temp.path().join("entry.md");
    fs::write(&entry, "🐈<missing.md>").expect("entry fixture");

    let (mut command, _home) = support::isolated_catsnack();
    command.arg("check").arg(&entry);

    command
        .assert()
        .success()
        .stdout("")
        .stderr(predicate::str::contains("[W_MISSING_ENTRY]"))
        .stderr(predicate::str::contains("missing.md"));
}

#[test]
fn check_reports_standard_missing_includes_from_every_planned_arm_once() {
    let temp = tempfile::tempdir().expect("temporary root");
    let entry = temp.path().join("entry.md");
    fs::write(
        &entry,
        concat!(
            "🐈{#if true}🐈<missing-selected.md>selected",
            "🐈{#else}🐈<missing-unselected.md>🐈{missing_unselected_value}",
            "🐈{#endif}",
        ),
    )
    .expect("entry fixture");

    let (mut command, _home) = support::isolated_catsnack();
    command.arg("check").arg(entry);

    command
        .assert()
        .success()
        .stdout("")
        .stderr(predicate::str::contains("missing-selected.md").count(1))
        .stderr(predicate::str::contains("missing-unselected.md").count(1))
        .stderr(predicate::str::contains("missing_unselected_value").not());
}

#[test]
fn check_orders_plan_warnings_before_render_warnings_and_deduplicates() {
    let temp = tempfile::tempdir().expect("temporary root");
    let entry = temp.path().join("entry.md");
    let source = concat!(
        "🐈<missing-first.md>",
        "🐈{#if missing_condition}not selected",
        "🐈{#else}🐈<missing-second.md>selected",
        "🐈{#endif}",
    );
    fs::write(&entry, source).expect("entry fixture");

    let (mut command, _home) = support::isolated_catsnack();
    command
        .arg("check")
        .arg(entry)
        .arg("--diagnostic-format")
        .arg("json");

    let output = command.assert().success().stdout("").get_output().clone();
    let stderr = std::str::from_utf8(&output.stderr).expect("UTF-8 diagnostics");
    let diagnostics: Vec<serde_json::Value> = stderr
        .lines()
        .map(|line| serde_json::from_str(line).expect("one JSON diagnostic per line"))
        .collect();

    assert_eq!(diagnostics.len(), 3);
    assert!(
        diagnostics[0]["message"]
            .as_str()
            .unwrap()
            .contains("missing-first.md")
    );
    assert!(
        diagnostics[1]["message"]
            .as_str()
            .unwrap()
            .contains("missing-second.md")
    );
    assert_eq!(
        diagnostics[2]["message"],
        "condition evaluated to an undefined value"
    );
    assert_eq!(diagnostics[0]["code"], "W_MISSING_ENTRY");
    assert_eq!(diagnostics[1]["code"], "W_MISSING_ENTRY");
    assert_eq!(diagnostics[2]["code"], "W_MISSING_ENTRY");
}

#[test]
fn warn_missing_reports_only_selected_standard_includes() {
    let temp = tempfile::tempdir().expect("temporary root");
    let entry = temp.path().join("entry.md");
    fs::write(
        &entry,
        concat!(
            "🐈{#if true}",
            "🐈?<missing-optional.md>🐈<missing-selected.md>selected",
            "🐈{#else}🐈<missing-unselected.md>",
            "🐈{#endif}",
        ),
    )
    .expect("entry fixture");

    let (mut command, _home) = support::isolated_catsnack();
    command.arg(entry).arg("--warn-missing");

    command
        .assert()
        .success()
        .stdout("selected")
        .stderr(predicate::str::contains("missing-selected.md").count(1))
        .stderr(predicate::str::contains("missing-optional.md").not())
        .stderr(predicate::str::contains("missing-unselected.md").not());
}

#[test]
fn cli_exposes_conditional_arm_and_depth_limits() {
    let temp = tempfile::tempdir().expect("temporary root");
    let entry = temp.path().join("entry.md");
    fs::write(&entry, "🐈{#if first}one🐈{#else}two🐈{#endif}").expect("arm fixture");

    let (mut arm_command, _home) = support::isolated_catsnack();
    arm_command
        .arg(&entry)
        .arg("--max-conditional-arms")
        .arg("1");
    arm_command
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("[E_LIMIT_CONDITIONAL_ARMS]"));

    fs::write(&entry, "🐈{#if true}🐈{#if true}nested🐈{#endif}🐈{#endif}").expect("depth fixture");
    let (mut depth_command, _home) = support::isolated_catsnack();
    depth_command
        .arg(entry)
        .arg("--max-conditional-depth")
        .arg("1");
    depth_command
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("[E_LIMIT_CONDITIONAL_DEPTH]"));
}

#[test]
fn successful_output_replaces_an_existing_file() {
    let temp = tempfile::tempdir().expect("temporary root");
    let entry = temp.path().join("entry.md");
    let output = temp.path().join("output.md");
    fs::write(&entry, "new 🐈{value}").expect("entry fixture");
    fs::write(&output, "old").expect("old output");

    let (mut command, _home) = support::isolated_catsnack();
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
    fs::write(&entry, "🐈{value + value}").expect("entry fixture");

    let (mut command, _home) = support::isolated_catsnack();
    command.arg(entry).arg("--diagnostic-format").arg("json");
    let output = command.output().expect("command output");

    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let diagnostic: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("JSON diagnostic");
    assert_eq!(diagnostic["code"], "E_EXPR");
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

    let (mut command, _home) = support::isolated_catsnack();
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
fn caller_context_cannot_replace_the_builtin_os_object() {
    let temp = tempfile::tempdir().expect("temporary root");
    let entry = temp.path().join("entry.md");
    let data = temp.path().join("context.json");
    fs::write(&entry, "🐈{#if os.windows}windows🐈{#endif}").expect("entry");
    fs::write(&data, r#"{"os":{"windows":false}}"#).expect("context");

    let (mut command, _home) = support::isolated_catsnack();
    command.arg(entry).arg("--data").arg(data);

    command
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("[E_CONTEXT]"))
        .stderr(predicate::str::contains("reserved by catsnack"));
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

    let (mut command, _home) = support::isolated_catsnack();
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

    let (mut command, _home) = support::isolated_catsnack();
    command.arg(entry);

    command
        .assert()
        .failure()
        .stdout("")
        .stderr(predicate::str::contains("[E_ENV_DENIED]"));
}
