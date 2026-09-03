//! Goal G7_LOCAL_TELEMETRY: opted-in command lifecycles are recorded locally.

mod support;

use std::fs;

#[test]
fn full_mode_records_one_complete_command_lifecycle() {
    let temp = tempfile::tempdir().expect("temporary home");
    let config_root = temp.path().join(".catsnack");
    fs::create_dir(&config_root).expect("configuration directory");
    fs::write(
        config_root.join("config.toml"),
        "[telemetry]\nmode = \"full\"\nmax_file_bytes = 5242880\nmax_files = 5\n",
    )
    .expect("telemetry configuration");
    let entry = temp.path().join("entry.md");
    fs::write(&entry, "hello 🐈{name}").expect("entry fixture");

    let mut command = support::catsnack_command(temp.path());
    command.arg(&entry).arg("-D").arg("name=full value");

    command
        .assert()
        .success()
        .stdout("hello full value")
        .stderr("");

    let log =
        fs::read_to_string(config_root.join("telemetry/commands.log")).expect("telemetry log");
    let lines: Vec<_> = log.lines().collect();
    assert_eq!(lines.len(), 2, "one start and one finish record");
    assert!(lines[0].contains("format=1 event=START"));
    assert!(lines[0].contains("tool=catsnack version=0.1.0"));
    assert!(lines[0].contains("\"-D\",\"name=full value\""));
    assert!(lines[0].contains("lossy=false"));
    assert!(lines[1].contains("format=1 event=FINISH"));
    assert!(lines[1].contains("exit=0 duration_ms="));

    let invocation = field(lines[0], "invocation").expect("start invocation id");
    assert_eq!(field(lines[1], "invocation"), Some(invocation));
}

#[test]
fn absent_configuration_preserves_output_without_creating_profile_state() {
    let temp = tempfile::tempdir().expect("temporary home");
    let entry = temp.path().join("entry.md");
    fs::write(&entry, "unchanged").expect("entry fixture");

    let mut command = support::catsnack_command(temp.path());
    command.arg(entry);

    command.assert().success().stdout("unchanged").stderr("");
    assert!(!temp.path().join(".catsnack").exists());
}

#[test]
fn malformed_configuration_is_quiet_and_leaves_the_command_unchanged() {
    let temp = tempfile::tempdir().expect("temporary home");
    let config_root = temp.path().join(".catsnack");
    fs::create_dir(&config_root).expect("configuration directory");
    fs::write(config_root.join("config.toml"), "[telemetry\nmode = full")
        .expect("malformed configuration");
    let entry = temp.path().join("entry.md");
    fs::write(&entry, "still unchanged").expect("entry fixture");

    let mut command = support::catsnack_command(temp.path());
    command.arg(entry);

    command
        .assert()
        .success()
        .stdout("still unchanged")
        .stderr("");
    assert!(!config_root.join("telemetry").exists());
}

fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let prefix = format!("{name}=");
    line.split_whitespace()
        .find_map(|field| field.strip_prefix(&prefix))
}
