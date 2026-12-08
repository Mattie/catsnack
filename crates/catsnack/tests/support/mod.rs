use assert_cmd::Command;
use std::path::Path;

pub fn catsnack_command(home: &Path) -> Command {
    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");
    command.env("HOME", home).env("USERPROFILE", home);
    command
        .env_remove("CATSNACK_AGENT_HARNESS")
        .env_remove("CATSNACK_AGENT_ORCHESTRATOR")
        .env_remove("CATSNACK_AGENT_MODEL");
    command
}

#[allow(dead_code)]
pub fn isolated_catsnack() -> (Command, tempfile::TempDir) {
    let home = tempfile::tempdir().expect("temporary command home");
    let command = catsnack_command(home.path());
    (command, home)
}
