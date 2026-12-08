"""Three acceptance Goals for independent Sampler evaluation."""

import asyncio
from types import SimpleNamespace

import pytest

import catsnack
from catsnack import chatsnack as adapter


@pytest.fixture
def sampler_api(monkeypatch):
    calls = []

    class Question:
        def __init__(self, **kwargs):
            self.__dict__.update(kwargs)

    class Sampler:
        def __init__(self, **kwargs):
            self.kwargs = kwargs
            self.path = None

        def load(self, path):
            self.path = path
            return self

        async def ask_a(self, **fillings):
            calls.append((self, fillings))
            names = [q.name for q in self.kwargs.get("questions", [])] if self.path is None else ["medical"]
            return SimpleNamespace(answers={name: SimpleNamespace(yes=True, choice="yes", score=0.9, confidence=0.9) for name in names})

    api = SimpleNamespace(Sampler=Sampler, Question=Question)
    monkeypatch.setattr(adapter.importlib, "import_module", lambda _: api)
    return calls


def test_goal_dynamic_questions_share_one_sampler(tmp_path, sampler_api):
    entry = tmp_path / "entry.md"
    entry.write_text("🐈!<child.md>🐈{#if false}🐈{decision('Other?')}🐈{#endif}🐈{#if decision('Medical?')}yes🐈{#endif}", encoding="utf-8")
    (tmp_path / "child.md").write_text("🐈{#if decision('Medical?')}first🐈{#endif}", encoding="utf-8")
    result = asyncio.run(adapter.render(entry, request="x" * 20001, allow_sampler=True))
    assert result == "firstyes"
    assert len(sampler_api) == 1
    sampler, _ = sampler_api[0]
    assert sampler.kwargs["expand"] is False
    assert sampler.kwargs["data"] == "x" * 20001
    assert [q.question for q in sampler.kwargs["questions"]] == ["Medical?", "Other?"]


def test_goal_named_assets_run_independently(tmp_path, sampler_api):
    entry = tmp_path / "entry.md"
    entry.write_text("🐈{decision('Inline?')}🐈{sampler.A.medical.choice}🐈{sampler.A.medical.score}🐈!<child/entry.md>", encoding="utf-8")
    (tmp_path / "A.yml").write_text('data: "{request}"\nquestions: []\n', encoding="utf-8")
    (tmp_path / "child").mkdir()
    (tmp_path / "child/entry.md").write_text("🐈{sampler.B.medical.choice}", encoding="utf-8")
    (tmp_path / "child/B.yaml").write_text('data: "{request}"\nquestions: []\n', encoding="utf-8")
    result = asyncio.run(adapter.render(entry, request="latest", allow_sampler=True))
    assert result == "trueyes0.9yes"
    assert len(sampler_api) == 3
    named = [(s, f) for s, f in sampler_api if s.path is not None]
    assert {s.path.name for s, _ in named} == {"A.yml", "B.yaml"}
    assert all(f["request"] == "latest" for _, f in named)


def test_goal_failure_authority_and_offline_answers(tmp_path, sampler_api):
    entry = tmp_path / "entry.md"
    entry.write_text("🐈{#if decision('Medical?')}yes🐈{#endif}", encoding="utf-8")
    with pytest.raises(catsnack.CatsnackFillingError, match="E_FILLING_AUTH"):
        asyncio.run(adapter.render(entry, request="latest"))
    assert sampler_api == []
    decision_id = catsnack.plan(entry).decisions[0]["id"]
    assert asyncio.run(adapter.render(entry, decisions={decision_id: True})) == "yes"
    assert sampler_api == []
