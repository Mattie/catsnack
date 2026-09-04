import json
import subprocess
import sys

import pytest

import catsnack


def test_ordinary_braces_and_inactive_ascii_profile_are_inert():
    source = 'Jinja {{ value }}; JSON {"x": 1}; CAT{name}; 🐈{name}'

    rendered = catsnack.plan_text(source).render({"name": "Miso"})

    assert rendered.text == (
        'Jinja {{ value }}; JSON {"x": 1}; CAT{name}; Miso'
    )
    assert any(event["kind"] == "value" for event in rendered.events)


def test_plan_exposes_static_references_before_rendering():
    planned = catsnack.plan_text("🐈{text.Voice} 🐈{task}")

    assert planned.required_references == ("text.Voice", "task")
    assert planned.render({"text": {"Voice": "terse"}, "task": "fix"}).text == (
        "terse fix"
    )


@pytest.mark.parametrize(
    ("target_os", "expected"),
    [("windows", "W"), ("linux", "L"), ("macos", "M")],
)
def test_target_os_override_selects_frozen_builtin(target_os, expected):
    source = (
        "🐈{#if os.windows}W"
        "🐈{#elif os.linux}L"
        "🐈{#elif os.macos}M"
        "🐈{#endif}"
    )

    planned = catsnack.plan_text(source, target_os=target_os)

    assert planned.required_references == (
        "os.windows",
        "os.linux",
        "os.macos",
    )
    assert planned.render().text == expected


def test_reserved_os_context_fails_with_context_diagnostic():
    planned = catsnack.plan_text("🐈{#if os.windows}W🐈{#endif}")

    with pytest.raises(catsnack.CatsnackError) as caught:
        planned.render({"os": {"windows": False}})

    assert caught.value.code == "E_CONTEXT"


def test_target_os_rejects_unsupported_public_names():
    with pytest.raises(catsnack.CatsnackError) as caught:
        catsnack.plan_text("plain", target_os="freebsd")

    assert caught.value.code == "E_CONTEXT"


def test_python_planning_defaults_to_the_native_extensions_host():
    source = (
        "🐈{#if os.windows}W"
        "🐈{#elif os.linux}L"
        "🐈{#elif os.macos}M"
        "🐈{#endif}"
    )
    expected = {"win32": "W", "linux": "L", "darwin": "M"}[sys.platform]

    assert catsnack.plan_text(source).render().text == expected


def test_convenience_render_forwards_target_os(tmp_path):
    source = tmp_path / "source.md"
    source.write_text(
        "🐈{#if os.windows}W🐈{#elif os.linux}L🐈{#endif}",
        encoding="utf-8",
    )

    assert catsnack.render(source, target_os="windows").text == "W"


def test_conditional_and_include_events_preserve_typed_provenance(tmp_path):
    source = (
        "🐈{#if primary}one"
        "🐈{#elif backup}two🐈?<missing.md>"
        "🐈{#else}three"
        "🐈{#endif}"
    )

    rendered = catsnack.plan_text(source, root_dir=tmp_path).render(
        {"primary": False, "backup": True}
    )

    assert rendered.text == "two"
    conditional, literal, include = rendered.events
    assert conditional["kind"] == "conditional"
    assert conditional["conditional_selection"] == {"kind": "elif", "index": 0}
    assert conditional["request"] == "backup"
    assert literal["parent_id"] == conditional["node_id"]
    assert include["include_policy"] == "optional"
    assert include["parent_id"] == conditional["node_id"]


def test_relative_include_requires_an_explicit_root(tmp_path):
    (tmp_path / "child.md").write_text("child", encoding="utf-8")

    with pytest.raises(catsnack.CatsnackError) as caught:
        catsnack.plan_text("🐈<child.md>")
    assert caught.value.code == "E_ROOT"

    assert (
        catsnack.plan_text("🐈<child.md>", root_dir=tmp_path)
        .render()
        .text
        == "child"
    )


def test_hard_limit_ceiling_is_enforced_at_the_library_boundary():
    with pytest.raises(catsnack.CatsnackError) as caught:
        catsnack.plan_text("plain", limits={"include_depth": 257})

    assert caught.value.code == "E_CONTEXT"

    with pytest.raises(catsnack.CatsnackError) as caught:
        catsnack.plan_text("plain", limits={"conditional_depth": 257})

    assert caught.value.code == "E_CONTEXT"


@pytest.mark.parametrize(
    "context",
    [
        {1: "converted by permissive JSON encoders"},
        {"value": float("nan")},
        {"value": 2**64},
        {"value": ("host", "tuple")},
    ],
)
def test_context_freeze_rejects_nonportable_host_values(context):
    with pytest.raises(TypeError, match="finite JSON-like"):
        catsnack.plan_text("plain").render(context)


def test_context_freeze_rejects_cycles():
    context = {}
    context["self"] = context

    with pytest.raises(TypeError, match="finite JSON-like"):
        catsnack.plan_text("plain").render(context)


def test_falsey_non_mapping_context_is_not_silently_replaced():
    with pytest.raises(TypeError, match="must be a mapping"):
        catsnack.plan_text("plain").render([])


def test_importing_optional_adapter_does_not_import_chatsnack_or_create_files(tmp_path):
    code = """
import json
import os
import sys
before = sorted(os.listdir('.'))
import catsnack.chatsnack
after = sorted(os.listdir('.'))
print(json.dumps({'loaded': 'chatsnack' in sys.modules, 'same': before == after}))
"""
    process = subprocess.run(
        [sys.executable, "-c", code],
        cwd=tmp_path,
        check=True,
        capture_output=True,
        text=True,
    )

    assert json.loads(process.stdout) == {"loaded": False, "same": True}
