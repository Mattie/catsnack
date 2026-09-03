//! Goal G2_COLLISION: brace-heavy source remains inert without the active prefix.

use assert_cmd::Command;
use std::fs;

#[test]
fn preserves_json_jinja_github_markdown_and_the_inactive_profile() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    let source = concat!(
        "JSON: {\"name\": \"{{ordinary}}\"}\n",
        "Jinja: {{ name }} and {% if ready %}yes{% endif %}\n",
        "GitHub: ${{ github.ref }}\n",
        "Fence: ```json\n{\"x\": \"{{x}}\"}\n```\n",
        "Inactive: CAT{name}\n",
        "Escaped: 🐈🐈{name}\n",
        "Active: 🐈{name}\n",
    );
    let expected = concat!(
        "JSON: {\"name\": \"{{ordinary}}\"}\n",
        "Jinja: {{ name }} and {% if ready %}yes{% endif %}\n",
        "GitHub: ${{ github.ref }}\n",
        "Fence: ```json\n{\"x\": \"{{x}}\"}\n```\n",
        "Inactive: CAT{name}\n",
        "Escaped: 🐈{name}\n",
        "Active: Mattie\n",
    );
    let entry = temp.path().join("entry.md");
    fs::write(&entry, source).expect("entry fixture");

    let mut command = Command::cargo_bin("catsnack").expect("catsnack binary");
    command.arg(entry).arg("-D").arg("name=Mattie");

    command.assert().success().stdout(expected);
}
