"""Exercise chatsnack's actual YAML/composition/decoder with its transport mocked."""

import asyncio
from importlib.metadata import version

import pytest

import catsnack
from catsnack import chatsnack as adapter

snack = pytest.importorskip("chatsnack")
if tuple(int(part) for part in version("chatsnack").split(".")[:3]) < (0, 9, 2):
    pytest.skip("requires chatsnack 0.9.2+", allow_module_level=True)
from chatsnack.sampler import provider


@pytest.fixture
def transport(monkeypatch):
    calls = []

    async def evaluate(request, params):
        calls.append((request, params))
        return {
            "model": "jev-test",
            "usage": {"input_tokens": 10, "output_tokens": 1},
            "answers": {name: {"type": "noul", "noul": 0.9} for name in request["questions"]},
        }

    monkeypatch.setattr(provider, "evaluate", evaluate)
    return calls


def test_real_three_evaluations_keep_roots_questions_and_settings(tmp_path, transport):
    entry = tmp_path / "entry.md"
    entry.write_text("🐈{decision('Literal {chat.DoNotRun}?')}🐈{sampler.A.medical.choice}🐈{sampler.A.medical.confidence}🐈!<child/entry.md>", encoding="utf-8")
    for folder, name, model, rubric in [(tmp_path, "A", "jev-a", "Medical A?"), (tmp_path / "child", "B", "jev-b", "Medical B?")]:
        folder.mkdir(exist_ok=True)
        (folder / "questions").mkdir()
        (folder / "Rubric.txt").write_text(rubric, encoding="utf-8")
        (folder / "questions/medical.yml").write_text('question: "{text.Rubric}"\n', encoding="utf-8")
        (folder / f"{name}.yml").write_text(f'data: "authored: {{request}}"\nquestions:\n  - "{{question.medical}}"\nparams:\n  model: {model}\n  timeout: 7\n', encoding="utf-8")
    (tmp_path / "child/entry.md").write_text("🐈{sampler.B.medical.score}", encoding="utf-8")
    result = asyncio.run(adapter.render(entry, request="opaque {chat.DoNotRun}", allow_sampler=True, decision_params={"model": "jev-dynamic"}))
    assert result == "trueyes0.80.9"
    assert len(transport) == 3
    assert [params.model for _, params in transport] == ["jev-dynamic", "jev-a", "jev-b"]
    assert [request["state"] for request, _ in transport] == ["opaque {chat.DoNotRun}", "authored: opaque {chat.DoNotRun}", "authored: opaque {chat.DoNotRun}"]
    assert [list(request["questions"].values())[0]["instructions"] for request, _ in transport] == ["Literal {chat.DoNotRun}?", "Medical A?", "Medical B?"]


@pytest.mark.parametrize("source", ["{chat.Helper}", "{text.Nested}", "{question.Nested}"])
def test_real_nested_chat_permission_is_denied_transitively(tmp_path, transport, monkeypatch, source):
    entry = tmp_path / "entry.md"
    entry.write_text("🐈{sampler.Check.medical.choice}", encoding="utf-8")
    (tmp_path / "questions").mkdir()
    (tmp_path / "Nested.txt").write_text("{chat.Helper}", encoding="utf-8")
    (tmp_path / "questions/Nested.yml").write_text('name: medical\nquestion: "{chat.Helper}"\n', encoding="utf-8")
    (tmp_path / "Check.yml").write_text(f'data: "{{request}}"\nquestions:\n  - name: medical\n    question: "{source}"\n', encoding="utf-8")
    calls = []

    async def forbidden_chat(*args, **kwargs):
        calls.append(True)
        raise AssertionError("Chat dispatch escaped its permission")

    monkeypatch.setattr(snack.Chat, "ask_a", forbidden_chat)
    with pytest.raises(catsnack.CatsnackFillingError, match="E_FILLING_AUTH"):
        asyncio.run(adapter.render(entry, request="latest", allow_sampler=True))
    assert calls == []
    assert transport == []


def test_real_malformed_response_and_oversize_never_roll_over(tmp_path, monkeypatch):
    entry = tmp_path / "entry.md"
    entry.write_text("🐈{decision('Medical?')}", encoding="utf-8")
    calls = []
    latest = "long request 🦊 {chat.Opaque}" * 2000

    async def evaluate(request, params):
        calls.append(request)
        raise ValueError("provider context limit")

    monkeypatch.setattr(provider, "evaluate", evaluate)
    with pytest.raises(catsnack.CatsnackFillingError, match="E_DECISION"):
        asyncio.run(adapter.render(entry, request=latest, allow_sampler=True))
    assert len(calls) == 1
    assert calls[0]["state"] == latest

    async def malformed(request, params):
        calls.append(request)
        return {"answers": {}}

    monkeypatch.setattr(provider, "evaluate", malformed)
    with pytest.raises(catsnack.CatsnackFillingError, match="E_DECISION"):
        asyncio.run(adapter.render(entry, request=latest, allow_sampler=True))
    assert len(calls) == 2


def test_real_nested_chat_can_run_with_its_separate_permission(tmp_path, transport, monkeypatch):
    entry = tmp_path / "entry.md"
    entry.write_text("🐈{sampler.Check.medical.choice}", encoding="utf-8")
    (tmp_path / "Check.yml").write_text('data: "{chat.Helper}"\nquestions:\n  - name: medical\n    question: Medical?\n', encoding="utf-8")
    snack.Chat(name="Helper").system("Review {request}").save(tmp_path / "Helper.yml")
    chats = []

    async def ask_chat(self, **variables):
        chats.append(variables["request"])
        return "reviewed"

    monkeypatch.setattr(snack.Chat, "ask_a", ask_chat)
    assert asyncio.run(adapter.render(entry, request="latest", allow_sampler=True, allow_chat=True)) == "yes"
    assert chats == ["latest"]
    assert transport[0][0]["state"] == "reviewed"
