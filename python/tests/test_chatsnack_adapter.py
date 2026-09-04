import asyncio
import sys
from types import ModuleType

import pytest

from catsnack import CatsnackError, CatsnackFillingError
from catsnack.chatsnack import render


class FillingError(RuntimeError):
    pass


class FillingAuthorityError(FillingError):
    pass


class FillingLimitError(FillingError):
    pass


def fake_chatsnack(resolver):
    module = ModuleType("chatsnack")
    module.FillingError = FillingError
    module.FillingAuthorityError = FillingAuthorityError
    module.FillingLimitError = FillingLimitError
    module.resolve_fillings_a = resolver
    return module


def test_adapter_uses_explicit_values_without_importing_chatsnack(tmp_path, monkeypatch):
    source = tmp_path / "source.md"
    source.write_text("🐈{text.Voice}", encoding="utf-8")
    monkeypatch.delitem(sys.modules, "chatsnack", raising=False)

    result = asyncio.run(render(source, context={"text": {"Voice": "explicit"}}))

    assert result == "explicit"
    assert "chatsnack" not in sys.modules


def test_adapter_passes_only_static_refs_and_merges_resolved_values(
    tmp_path, monkeypatch
):
    source = tmp_path / "source.md"
    source.write_text(
        "🐈{text.Voice} 🐈{text[name] | default('none')}",
        encoding="utf-8",
    )
    captured = {}

    async def resolver(references, **kwargs):
        captured["references"] = references
        captured["kwargs"] = {
            **kwargs,
            "variables": dict(kwargs["variables"]),
        }
        return {"text": {"Voice": "catalog"}}

    monkeypatch.setitem(sys.modules, "chatsnack", fake_chatsnack(resolver))

    result = asyncio.run(render(source, name="Missing"))

    assert result == "catalog none"
    assert captured["references"] == ["text.Voice"]
    assert captured["kwargs"] == {
        "variables": {"name": "Missing"},
        "allow_chat": False,
    }


def test_dynamic_readme_keeps_unmarked_braces_and_resolved_values_opaque(
    tmp_path,
    monkeypatch,
):
    source = tmp_path / "README.md"
    source.write_bytes(
        (
            '# Skill\n{"type": "object"}\n'
            "{{ jinja_name }}\n${{ github.expression }}\n"
            "🐈{text.Dynamic}\n"
        ).encode("utf-8")
    )
    captured = {}

    async def resolver(references, **kwargs):
        captured["references"] = references
        return {"text": {"Dynamic": "generated 🐈{chat.NotRescanned}"}}

    monkeypatch.setitem(sys.modules, "chatsnack", fake_chatsnack(resolver))

    result = asyncio.run(render(source))

    assert result == (
        '# Skill\n{"type": "object"}\n'
        "{{ jinja_name }}\n${{ github.expression }}\n"
        "generated 🐈{chat.NotRescanned}\n"
    )
    assert captured["references"] == ["text.Dynamic"]


def test_adapter_resolves_static_fillings_from_every_conditional_arm(
    tmp_path, monkeypatch
):
    source = tmp_path / "source.md"
    source.write_text(
        (
            "🐈{#if enabled}🐈{text.Selected}"
            "🐈{#else}🐈{chat.Unselected}"
            "🐈{#endif}"
        ),
        encoding="utf-8",
    )
    captured = {}

    async def resolver(references, **kwargs):
        captured["references"] = references
        return {
            "text": {"Selected": "selected"},
            "chat": {"Unselected": "unselected"},
        }

    monkeypatch.setitem(sys.modules, "chatsnack", fake_chatsnack(resolver))

    result = asyncio.run(render(source, enabled=True))

    assert result == "selected"
    assert captured["references"] == ["text.Selected", "chat.Unselected"]


def test_comments_request_no_filling_authority(tmp_path, monkeypatch):
    source = tmp_path / "source.md"
    source.write_text("🐈/*🐈{chat.Costly}🐈*/safe", encoding="utf-8")
    monkeypatch.delitem(sys.modules, "chatsnack", raising=False)

    result = asyncio.run(render(source))

    assert result == "safe"
    assert "chatsnack" not in sys.modules


def test_reserved_os_context_fails_before_filling_resolution(tmp_path, monkeypatch):
    source = tmp_path / "source.md"
    source.write_text("🐈{text.Voice}", encoding="utf-8")
    calls = []

    async def resolver(references, **kwargs):
        calls.append((references, kwargs))
        return {"text": {"Voice": "should not resolve"}}

    monkeypatch.setitem(sys.modules, "chatsnack", fake_chatsnack(resolver))

    with pytest.raises(CatsnackError) as caught:
        asyncio.run(render(source, context={"os": {"windows": False}}))

    assert getattr(caught.value, "code", None) == "E_CONTEXT"
    assert calls == []


def test_adapter_forwards_target_os_without_requesting_fillings(tmp_path, monkeypatch):
    source = tmp_path / "source.md"
    source.write_text(
        "🐈{#if os.windows}W🐈{#elif os.linux}L🐈{#else}M🐈{#endif}",
        encoding="utf-8",
    )
    monkeypatch.delitem(sys.modules, "chatsnack", raising=False)

    result = asyncio.run(render(source, target_os="linux"))

    assert result == "L"
    assert "chatsnack" not in sys.modules


def test_adapter_translates_chat_authority_without_rendering(tmp_path, monkeypatch):
    source = tmp_path / "source.md"
    source.write_text("🐈{chat.Costly}", encoding="utf-8")

    async def resolver(references, **kwargs):
        raise FillingAuthorityError("chat filling authority is required for chat.Costly")

    monkeypatch.setitem(sys.modules, "chatsnack", fake_chatsnack(resolver))

    with pytest.raises(CatsnackFillingError) as caught:
        asyncio.run(render(source))

    assert caught.value.code == "E_FILLING_AUTH"
    assert "chat.Costly" in caught.value.message


def test_adapter_rejects_an_incompatible_chatsnack_version(tmp_path, monkeypatch):
    source = tmp_path / "source.md"
    source.write_text("🐈{text.Voice}", encoding="utf-8")
    monkeypatch.setitem(sys.modules, "chatsnack", ModuleType("chatsnack"))

    with pytest.raises(CatsnackFillingError) as caught:
        asyncio.run(render(source))

    assert caught.value.code == "E_FILLING_RESOLVE"
    assert "does not provide the filling resolver API" in caught.value.message
