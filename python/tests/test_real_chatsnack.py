import asyncio

import pytest

from catsnack import CatsnackFillingError
from catsnack.chatsnack import render


chatsnack = pytest.importorskip("chatsnack")


class LocalSource:
    def __init__(self):
        self.texts = {
            "Voice": "Use {text.Tone}.",
            "Tone": "short sentences",
            "Escalate": "Ask {chat.Reviewer}",
        }
        self.chat_calls = []

    def load_text(self, name):
        return self.texts.get(name)

    async def resolve_chat(self, name, variables):
        self.chat_calls.append(name)
        return "reviewed"


def test_real_public_resolver_expands_recursive_text(tmp_path):
    source_path = tmp_path / "source.md"
    source_path.write_text("🐈{text.Voice}", encoding="utf-8")

    result = asyncio.run(render(source_path, filling_source=LocalSource()))

    assert result == "Use short sentences."


def test_real_public_resolver_leaves_missing_names_for_core_default(tmp_path):
    source_path = tmp_path / "source.md"
    source_path.write_text(
        "🐈{text.Missing | default('fallback')}",
        encoding="utf-8",
    )

    result = asyncio.run(render(source_path, filling_source=LocalSource()))

    assert result == "fallback"


def test_real_public_resolver_enforces_transitive_chat_authority(tmp_path):
    source_path = tmp_path / "source.md"
    source_path.write_text("🐈{text.Escalate}", encoding="utf-8")
    source = LocalSource()

    with pytest.raises(CatsnackFillingError) as caught:
        asyncio.run(render(source_path, filling_source=source))

    assert caught.value.code == "E_FILLING_AUTH"
    assert source.chat_calls == []

    assert (
        asyncio.run(
            render(source_path, filling_source=source, allow_chat=True)
        )
        == "Ask reviewed"
    )
    assert source.chat_calls == ["Reviewer"]
