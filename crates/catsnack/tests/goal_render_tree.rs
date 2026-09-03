//! Goal G1_RENDER_TREE: the released command renders a real document tree.

mod support;

use std::fs;

#[test]
fn renders_values_defaults_and_recursive_includes_byte_for_byte() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    let parts = temp.path().join("parts");
    fs::create_dir(&parts).expect("parts directory");
    fs::write(
        temp.path().join("entry.md"),
        "# Hello 🐈{name}\r\n🐈<parts/details.md>\r\n",
    )
    .expect("entry fixture");
    fs::write(
        parts.join("details.md"),
        "Owner: 🐈{owner | default(\"Anonymous Cat\")}\r\n🐈<tail.md>",
    )
    .expect("details fixture");
    fs::write(parts.join("tail.md"), "Tail: 🐈{count}").expect("tail fixture");
    fs::write(
        temp.path().join("context.json"),
        r#"{"name":"Mattie","count":3}"#,
    )
    .expect("context fixture");

    let (mut command, _home) = support::isolated_catsnack();
    command
        .arg(temp.path().join("entry.md"))
        .arg("--data")
        .arg(temp.path().join("context.json"));

    command
        .assert()
        .success()
        .stdout("# Hello Mattie\r\nOwner: Anonymous Cat\r\nTail: 3\r\n");
}

#[test]
fn missing_entries_render_as_empty_text_by_default() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    let entry = temp.path().join("entry.md");
    fs::write(&entry, "before🐈<missing.md>middle🐈{missing_value}after").expect("entry fixture");

    let (mut command, _home) = support::isolated_catsnack();
    command.arg(entry);

    command
        .assert()
        .success()
        .stdout("beforemiddleafter")
        .stderr("");
}
