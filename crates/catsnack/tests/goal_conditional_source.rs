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

#[test]
fn cross_renders_only_the_requested_platform_instructions() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    fs::write(
        temp.path().join("entry.md"),
        concat!(
            "🐈{#if os.windows}🐈!<windows.md>",
            "🐈{#elif os.linux}🐈!<linux.md>",
            "🐈{#elif os.macos}🐈!<macos.md>",
            "🐈{#endif}",
        ),
    )
    .expect("entry fixture");
    fs::write(temp.path().join("windows.md"), "windows-only").expect("windows fixture");
    fs::write(temp.path().join("linux.md"), "linux-only").expect("linux fixture");
    fs::write(temp.path().join("macos.md"), "macos-only").expect("macOS fixture");

    let (mut command, _home) = support::isolated_catsnack();
    command
        .arg(temp.path().join("entry.md"))
        .arg("--target-os")
        .arg("macos");

    command.assert().success().stdout("macos-only");
}

#[test]
fn released_command_defaults_to_its_compiled_host() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    fs::write(
        temp.path().join("entry.md"),
        concat!(
            "🐈{#if os.windows}windows",
            "🐈{#elif os.linux}linux",
            "🐈{#elif os.macos}macos",
            "🐈{#else}other",
            "🐈{#endif}",
        ),
    )
    .expect("entry fixture");
    let expected = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "other"
    };

    let (mut command, _home) = support::isolated_catsnack();
    command.arg(temp.path().join("entry.md"));

    command.assert().success().stdout(expected);
}
