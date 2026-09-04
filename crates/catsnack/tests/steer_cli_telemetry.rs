//! Steer coverage for G7_LOCAL_TELEMETRY at the command boundary.

mod support;

use predicates::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::process::{Command, Stdio};

#[test]
fn normal_clap_and_runtime_exits_finish_their_lifecycles() {
    let temp = configured_home(5 * 1024 * 1024, 5);

    let mut help = support::catsnack_command(temp.path());
    help.arg("--help");
    help.assert()
        .success()
        .stdout(predicate::str::contains("Usage:"));

    let mut version = support::catsnack_command(temp.path());
    version.arg("--version");
    version.assert().success().stdout("catsnack 0.1.0\n");

    let mut parse_error = support::catsnack_command(temp.path());
    parse_error.arg("--definitely-invalid");
    parse_error
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("unexpected argument"));

    let mut missing_input = support::catsnack_command(temp.path());
    missing_input
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("Usage:"));

    let mut runtime_error = support::catsnack_command(temp.path());
    runtime_error.arg(temp.path().join("missing.md"));
    runtime_error
        .assert()
        .failure()
        .code(1)
        .stderr(predicate::str::contains("[E_INCLUDE_PATH]"));

    let lines = current_log_lines(temp.path());
    assert_eq!(lines.len(), 10);
    assert_lifecycle_pairs(&lines, &[0, 0, 2, 2, 1]);
}

#[test]
fn raw_cat_records_success_and_input_failure_without_recording_body() {
    let temp = configured_home(5 * 1024 * 1024, 5);
    let mut command = support::catsnack_command(temp.path());
    command
        .args(["cat", "-"])
        .write_stdin("raw-body-canary")
        .assert()
        .success()
        .stdout("raw-body-canary");
    let mut command = support::catsnack_command(temp.path());
    command
        .arg("cat")
        .arg(temp.path().join("absent.bin"))
        .assert()
        .code(1);
    let lines = current_log_lines(temp.path());
    assert_eq!(lines.len(), 4);
    assert_lifecycle_pairs(&lines, &[0, 1]);
    assert!(!lines.join("\n").contains("raw-body-canary"));
}

#[test]
fn off_mode_creates_no_telemetry_directory() {
    let temp = tempfile::tempdir().expect("temporary home");
    let config_root = temp.path().join(".catsnack");
    fs::create_dir(&config_root).expect("configuration directory");
    fs::write(
        config_root.join("config.toml"),
        "[telemetry]\nmode = \"off\"\n",
    )
    .expect("configuration fixture");

    let mut command = support::catsnack_command(temp.path());
    command.arg("--version");
    command.assert().success().stdout("catsnack 0.1.0\n");

    assert!(!config_root.join("telemetry").exists());
}

#[test]
fn rotation_keeps_complete_lines_within_the_configured_file_count() {
    let temp = configured_home(300, 3);

    for _ in 0..12 {
        let mut command = support::catsnack_command(temp.path());
        command.arg("--version");
        command.assert().success().stdout("catsnack 0.1.0\n");
    }

    let telemetry = temp.path().join(".catsnack/telemetry");
    assert!(telemetry.join("commands.log").is_file());
    assert!(telemetry.join("commands.log.1").is_file());
    assert!(telemetry.join("commands.log.2").is_file());
    assert!(!telemetry.join("commands.log.3").exists());
    for path in [
        telemetry.join("commands.log"),
        telemetry.join("commands.log.1"),
        telemetry.join("commands.log.2"),
    ] {
        let text = fs::read_to_string(path).expect("rotated text log");
        assert!(text.ends_with('\n'));
        assert!(text.lines().all(|line| line.contains(" format=1 event=")));
    }
}

#[test]
fn lowering_file_count_prunes_excess_archives_without_waiting_for_rotation() {
    let temp = configured_home(5 * 1024 * 1024, 2);
    let telemetry = temp.path().join(".catsnack/telemetry");
    fs::create_dir(&telemetry).expect("telemetry directory");
    for name in [
        "commands.log",
        "commands.log.1",
        "commands.log.2",
        "commands.log.3",
    ] {
        fs::write(telemetry.join(name), "old record\n").expect("existing telemetry log");
    }

    let mut command = support::catsnack_command(temp.path());
    command.arg("--version");
    command.assert().success().stdout("catsnack 0.1.0\n");

    assert!(telemetry.join("commands.log").is_file());
    assert!(telemetry.join("commands.log.1").is_file());
    assert!(!telemetry.join("commands.log.2").exists());
    assert!(!telemetry.join("commands.log.3").exists());
}

#[test]
fn concurrent_processes_write_complete_paired_lifecycles() {
    let temp = configured_home(128, 32);
    let executable = env!("CARGO_BIN_EXE_catsnack");
    let mut children = Vec::new();
    for _ in 0..8 {
        children.push(
            Command::new(executable)
                .env("HOME", temp.path())
                .env("USERPROFILE", temp.path())
                .arg("--version")
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("concurrent catsnack process"),
        );
    }
    for child in children {
        let output = child.wait_with_output().expect("process output");
        assert!(output.status.success());
        assert_eq!(output.stdout, b"catsnack 0.1.0\n");
        assert!(output.stderr.is_empty());
    }

    let lines = all_log_lines(temp.path());
    assert_eq!(lines.len(), 16);
    assert_lifecycle_pairs(&lines, &[0; 8]);
}

#[test]
fn telemetry_filesystem_failure_is_silent() {
    let temp = configured_home(5 * 1024 * 1024, 5);
    let telemetry = temp.path().join(".catsnack/telemetry");
    fs::write(&telemetry, "blocks directory creation").expect("blocking fixture");

    let mut command = support::catsnack_command(temp.path());
    command.arg("--version");
    command
        .assert()
        .success()
        .stdout("catsnack 0.1.0\n")
        .stderr("");
}

#[test]
fn telemetry_rotation_path_conflict_is_silent() {
    let temp = configured_home(1, 5);
    let telemetry = temp.path().join(".catsnack/telemetry");
    fs::create_dir(&telemetry).expect("telemetry directory");
    fs::write(telemetry.join("commands.log"), "already over the limit")
        .expect("existing active log");
    fs::create_dir(telemetry.join("commands.log.1")).expect("blocking archive directory");

    let mut command = support::catsnack_command(temp.path());
    command.arg("--version");
    command
        .assert()
        .success()
        .stdout("catsnack 0.1.0\n")
        .stderr("");
}

fn configured_home(max_file_bytes: usize, max_files: usize) -> tempfile::TempDir {
    let temp = tempfile::tempdir().expect("temporary home");
    let config_root = temp.path().join(".catsnack");
    fs::create_dir(&config_root).expect("configuration directory");
    fs::write(
        config_root.join("config.toml"),
        format!(
            "[telemetry]\nmode = \"full\"\nmax_file_bytes = {max_file_bytes}\nmax_files = {max_files}\n"
        ),
    )
    .expect("telemetry configuration");
    temp
}

fn current_log_lines(home: &std::path::Path) -> Vec<String> {
    fs::read_to_string(home.join(".catsnack/telemetry/commands.log"))
        .expect("telemetry log")
        .lines()
        .map(str::to_owned)
        .collect()
}

fn all_log_lines(home: &std::path::Path) -> Vec<String> {
    let telemetry = home.join(".catsnack/telemetry");
    fs::read_dir(&telemetry)
        .expect("telemetry directory")
        .filter_map(Result::ok)
        .filter(|entry| {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                return false;
            };
            name == "commands.log"
                || name
                    .strip_prefix("commands.log.")
                    .is_some_and(|suffix| suffix.parse::<usize>().is_ok())
        })
        .flat_map(|entry| {
            fs::read_to_string(entry.path())
                .expect("telemetry log")
                .lines()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn assert_lifecycle_pairs(lines: &[String], expected_exit_codes: &[i32]) {
    assert!(lines.iter().all(|line| !line.contains(['\r', '\n'])));
    let mut starts = HashSet::new();
    let mut finishes = HashMap::new();
    for line in lines {
        let invocation = field(line, "invocation").expect("invocation id");
        if line.contains("event=START") {
            assert!(starts.insert(invocation.to_owned()));
        } else if line.contains("event=FINISH") {
            let exit = field(line, "exit")
                .expect("exit field")
                .parse::<i32>()
                .expect("numeric exit code");
            assert!(finishes.insert(invocation.to_owned(), exit).is_none());
        } else {
            panic!("unexpected telemetry line: {line}");
        }
    }
    assert_eq!(starts, finishes.keys().cloned().collect());
    let mut actual_exit_codes: Vec<_> = finishes.into_values().collect();
    actual_exit_codes.sort_unstable();
    let mut expected_exit_codes = expected_exit_codes.to_vec();
    expected_exit_codes.sort_unstable();
    assert_eq!(actual_exit_codes, expected_exit_codes);
}

fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let prefix = format!("{name}=");
    line.split_whitespace()
        .find_map(|field| field.strip_prefix(&prefix))
}
