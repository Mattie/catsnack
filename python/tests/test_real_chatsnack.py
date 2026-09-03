import asyncio
from contextlib import contextmanager
from importlib.metadata import version

import pytest

from catsnack import CatsnackFillingError
from catsnack.chatsnack import render


chatsnack = pytest.importorskip("chatsnack")
version_parts = tuple(int(part) for part in version("chatsnack").split(".")[:3])
if version_parts < (0, 8, 1):
    pytest.skip("Chatsnack 0.8.1 or newer is required", allow_module_level=True)

from chatsnack import Chat, Text  # noqa: E402
from chatsnack.fillings import active_filling_stash  # noqa: E402
from snapclass import Stash  # noqa: E402


@contextmanager
def use_filling_stash(path):
    token = active_filling_stash.set(Stash(path))
    try:
        yield
    finally:
        active_filling_stash.reset(token)


def save_text(path, name, content):
    Text(name=name, content=content).save(path / f"{name}.txt")


def save_chat(path, name, content):
    Chat(name=name).system(content).save(path / f"{name}.yml")


def test_real_public_resolver_expands_recursive_text(tmp_path):
    source_path = tmp_path / "source.md"
    source_path.write_text("🐈{text.Voice}", encoding="utf-8")
    save_text(tmp_path, "Voice", "Use {text.Tone}.")
    save_text(tmp_path, "Tone", "short sentences")

    with use_filling_stash(tmp_path):
        result = asyncio.run(render(source_path))

    assert result == "Use short sentences."


def test_real_public_resolver_leaves_missing_names_for_core_default(tmp_path):
    source_path = tmp_path / "source.md"
    source_path.write_text(
        "🐈{text.Missing | default('fallback')}",
        encoding="utf-8",
    )

    with use_filling_stash(tmp_path):
        result = asyncio.run(render(source_path))

    assert result == "fallback"


def test_real_public_resolver_enforces_transitive_chat_authority(
    tmp_path,
    monkeypatch,
):
    source_path = tmp_path / "source.md"
    source_path.write_text("🐈{text.Escalate}", encoding="utf-8")
    save_text(tmp_path, "Escalate", "Ask {chat.Reviewer}")
    save_chat(tmp_path, "Reviewer", "review this")
    chat_calls = []

    async def fake_provider(self, **variables):
        chat_calls.append(self.name)
        return "reviewed"

    monkeypatch.setattr(Chat, "ask_a", fake_provider)

    with use_filling_stash(tmp_path):
        with pytest.raises(CatsnackFillingError) as caught:
            asyncio.run(render(source_path))

        assert caught.value.code == "E_FILLING_AUTH"
        assert chat_calls == []

        assert asyncio.run(render(source_path, allow_chat=True)) == "Ask reviewed"

    assert chat_calls == ["Reviewer"]
