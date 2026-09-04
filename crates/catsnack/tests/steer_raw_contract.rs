//! Steer contracts for G9_RAW_DOC, G10_RAW_INCLUDE, and G11_RAW_CAT.
mod support;

use catsnack::{DiagnosticCode, Limits, Plan, Planner, SyntaxProfile, render};
use proptest::prelude::*;
use serde_json::json;

fn plan(
    bytes: &[u8],
    profile: SyntaxProfile,
    limits: Limits,
) -> Result<Plan, catsnack::CatsnackError> {
    Planner::for_stdin(None, [], profile, limits)
        .unwrap()
        .plan_bytes(bytes)
}

#[test]
fn raw_edges_preserve_exact_bytes_for_every_profile_and_line_ending() {
    for profile in [SyntaxProfile::Unicode, SyntaxProfile::Ascii] {
        let p = profile.prefix();
        let plain = format!("{p}{{#raw}}");
        let hidden = format!("<!-- {plain} -->");
        for newline in ["\n", "\r\n", "\r"] {
            let body = format!("# Title{newline}{p}{{broken{newline}{p}{p}{{name}}{newline}");
            let header = format!("\u{feff}{plain}{newline}{body}{hidden}");
            let result = render(
                &plan(header.as_bytes(), profile, Limits::default()).unwrap(),
                &json!({}),
            )
            .unwrap();
            assert_eq!(result.text, format!("{body}{hidden}"));
            for marker in [&plain, &hidden] {
                for tail in [
                    String::new(),
                    newline.to_owned(),
                    format!("{newline} \t{newline}\t"),
                ] {
                    let source = format!("\u{feff}{body}{marker}{tail}");
                    let planned = plan(source.as_bytes(), profile, Limits::default()).unwrap();
                    assert!(planned.required_references().is_empty());
                    let result = render(&planned, &json!({})).unwrap();
                    let remainder = tail.strip_prefix(newline).unwrap_or(&tail);
                    assert_eq!(result.text, format!("{body}{remainder}"), "{source:?}");
                    assert!(result.warnings.is_empty());
                }
            }
        }
        for marker in [plain, hidden] {
            let result = render(
                &plan(marker.as_bytes(), profile, Limits::default()).unwrap(),
                &json!({}),
            )
            .unwrap();
            assert!(result.text.is_empty());
            assert!(result.events.is_empty());
        }
    }
}

#[test]
fn malformed_or_misplaced_declarations_follow_normal_parsing() {
    for source in [
        " 🐈{#raw}",
        "🐈{#raw} ",
        "🐈{#raw}\t\n",
        "🐈{#RAW}",
        "text 🐈{#raw}",
        "<!--🐈{#raw} -->",
        "<!-- 🐈{#raw}-->",
        " <!-- 🐈{#raw} -->",
        "<!-- 🐈{#raw} --> \n",
        "<!-- 🐈{#raw} -->\nbody",
        "body\n🐈{#raw}\nmore",
    ] {
        assert_eq!(
            plan(source.as_bytes(), SyntaxProfile::Unicode, Limits::default())
                .unwrap_err()
                .code,
            DiagnosticCode::Syntax,
            "{source:?}"
        );
    }
    // Escaped markers do not declare raw mode: ordinary escape collapsing still applies.
    let result = render(
        &plan(
            "🐈🐈{#raw}".as_bytes(),
            SyntaxProfile::Unicode,
            Limits::default(),
        )
        .unwrap(),
        &json!({}),
    )
    .unwrap();
    assert_eq!(result.text, "🐈{#raw}");
    let source = "🐈{name}\n<!-- 🐈🐈{#raw} -->";
    let result = render(
        &plan(source.as_bytes(), SyntaxProfile::Unicode, Limits::default()).unwrap(),
        &json!({"name":"expanded"}),
    )
    .unwrap();
    assert_eq!(result.text, "expanded\n<!-- 🐈{#raw} -->");
}

#[test]
fn inactive_declarations_do_not_disable_active_expressions() {
    for (profile, source, expected) in [
        (
            SyntaxProfile::Unicode,
            "🐈{name}\n<!-- CAT{#raw} -->",
            "value\n<!-- CAT{#raw} -->",
        ),
        (
            SyntaxProfile::Ascii,
            "CAT{name}\n<!-- 🐈{#raw} -->",
            "value\n<!-- 🐈{#raw} -->",
        ),
    ] {
        let result = render(
            &plan(source.as_bytes(), profile, Limits::default()).unwrap(),
            &json!({"name":"value"}),
        )
        .unwrap();
        assert_eq!(result.text, expected);
    }
}

#[test]
fn raw_sources_still_enforce_encoding_source_and_output_limits() {
    let source = "abc\n<!-- 🐈{#raw} -->";
    for (limits, code) in [
        (
            Limits {
                source_bytes_per_file: source.len() - 1,
                ..Limits::default()
            },
            DiagnosticCode::LimitSourceFile,
        ),
        (
            Limits {
                total_unique_source_bytes: source.len() - 1,
                ..Limits::default()
            },
            DiagnosticCode::LimitSourceTotal,
        ),
    ] {
        assert_eq!(
            plan(source.as_bytes(), SyntaxProfile::Unicode, limits)
                .unwrap_err()
                .code,
            code
        );
    }
    let planned = plan(
        source.as_bytes(),
        SyntaxProfile::Unicode,
        Limits {
            expanded_output_bytes: 3,
            ..Limits::default()
        },
    )
    .unwrap();
    assert_eq!(
        render(&planned, &json!({})).unwrap_err().code,
        DiagnosticCode::LimitOutput
    );
    assert_eq!(
        plan(
            b"\xff\n<!-- CAT{#raw} -->",
            SyntaxProfile::Ascii,
            Limits::default()
        )
        .unwrap_err()
        .code,
        DiagnosticCode::Utf8
    );
}

#[test]
fn cat_rejects_render_options_and_reports_input_failures() {
    for args in [
        vec!["cat"],
        vec!["cat", "-", "second"],
        vec!["cat", "-", "--syntax", "ascii"],
        vec!["--syntax", "ascii", "cat", "-"],
        vec!["cat", "-", "-o", "out"],
        vec!["cat", "-", "--root", "."],
        vec!["cat", "-", "-D", "name=x"],
        vec!["cat", "-", "--diagnostic-format", "json"],
    ] {
        let (mut command, _home) = support::isolated_catsnack();
        command.args(args).assert().code(2).stdout("");
    }
    let temp = tempfile::tempdir().unwrap();
    let (mut command, _home) = support::isolated_catsnack();
    command
        .arg("cat")
        .arg(temp.path().join("absent"))
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicates::str::contains("E_INPUT_IO"));
    std::fs::write(temp.path().join("cat"), "🐈{name}").unwrap();
    let (mut command, _home) = support::isolated_catsnack();
    command
        .current_dir(temp.path())
        .args(["./cat", "-D", "name=value"])
        .assert()
        .success()
        .stdout("value");
}

proptest! {
    #[test]
    fn raw_header_preserves_arbitrary_utf8_body(body in "(?s:.{0,1024})") {
        let source = format!("🐈{{#raw}}\r\n{body}");
        let rendered = render(&plan(source.as_bytes(), SyntaxProfile::Unicode, Limits::default()).unwrap(), &json!({})).unwrap();
        prop_assert_eq!(rendered.text, body);
    }
}
