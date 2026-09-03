//! Goal G8_CONDITIONAL_SOURCE: the released command renders controlled source sections.

mod support;

use std::fs;

#[test]
fn renders_conditionals_include_policies_and_comments_byte_for_byte() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    fs::write(
        temp.path().join("entry.md"),
        concat!(
            "🐈// ignored line\r\n",
            "A",
            "🐈{#if enabled}IF",
            "🐈{#elif fallback}ELIF",
            "🐈{#if nested}N🐈{#else}n🐈{#endif}",
            "🐈{#else}ELSE🐈{#endif}",
            "|🐈?<missing.md>",
            "|🐈<standard.md>",
            "|🐈!<required.md>",
            "🐈/*ignored 🐈<not-read.md>🐈*/",
            "Z",
        ),
    )
    .expect("entry fixture");
    fs::write(temp.path().join("standard.md"), "S").expect("standard include");
    fs::write(temp.path().join("required.md"), "R").expect("required include");
    fs::write(
        temp.path().join("context.json"),
        r#"{"enabled":false,"fallback":true,"nested":true}"#,
    )
    .expect("context fixture");

    let (mut command, _home) = support::isolated_catsnack();
    command
        .arg(temp.path().join("entry.md"))
        .arg("--data")
        .arg(temp.path().join("context.json"));

    command.assert().success().stdout("\r\nAELIFN||S|RZ");
}
