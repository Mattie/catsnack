"""Decision authority, source lookup, opaque requests, and offline contracts."""

import asyncio
import pytest

import catsnack
from catsnack import chatsnack as adapter
from .test_goal_decisions import sampler_api


def write(tmp_path, text):
    entry = tmp_path / "entry.md"
    entry.write_text(text, encoding="utf-8")
    return entry


def test_supplied_named_fields_need_no_asset_request_or_import(tmp_path, monkeypatch):
    entry = write(tmp_path, "🐈{sampler.Absent.medical.choice}🐈{sampler.Absent.medical.score}")
    monkeypatch.setattr(adapter.importlib, "import_module", lambda _: pytest.fail("unexpected import"))
    context = {"sampler": {"Absent": {"medical": {"choice": "yes", "score": 0.7}}}}
    assert asyncio.run(adapter.render(entry, context=context)) == "yes0.7"


@pytest.mark.parametrize("answer", ["false", 0, 1, None])
def test_inline_answers_are_strict_booleans(tmp_path, answer):
    entry = write(tmp_path, "🐈{decision('Q?')}")
    with pytest.raises(catsnack.CatsnackError, match="E_DECISION"):
        catsnack.plan(entry).render(decisions={"decision_0": answer})
    with pytest.raises(catsnack.CatsnackError, match="E_DECISION"):
        asyncio.run(adapter.render(entry, decisions={"decision_0": answer}))


def test_partial_supplied_answers_evaluate_only_missing_questions(tmp_path, sampler_api):
    entry = write(tmp_path, "🐈{decision('A?')}🐈{decision('B?')}")
    assert asyncio.run(adapter.render(entry, decisions={"decision_0": False}, request="x", allow_sampler=True)) == "falsetrue"
    assert [q.question for q in sampler_api[0][0].kwargs["questions"]] == ["B?"]


@pytest.mark.parametrize("failure", ["ambiguous", "missing", "conflicting"])
def test_named_lookup_failures_precede_all_evaluation(tmp_path, sampler_api, failure):
    entry = write(tmp_path, "🐈{decision('Q?')}🐈{sampler.Check.medical.choice}")
    if failure != "missing":
        (tmp_path / "Check.yml").write_text("{}", encoding="utf-8")
    if failure == "ambiguous":
        (tmp_path / "Check.yaml").write_text("{}", encoding="utf-8")
    if failure == "conflicting":
        (tmp_path / "child").mkdir()
        (tmp_path / "child/Check.yml").write_text("{}", encoding="utf-8")
        (tmp_path / "child/entry.md").write_text("🐈{sampler.Check.medical.score}", encoding="utf-8")
        entry.write_text(entry.read_text(encoding="utf-8") + "🐈!<child/entry.md>", encoding="utf-8")
    with pytest.raises(catsnack.CatsnackError, match="E_DECISION_ASSET"):
        asyncio.run(adapter.render(entry, request="latest", allow_sampler=True))
    assert sampler_api == []


def test_explicit_binding_resolves_conflicting_names(tmp_path, sampler_api):
    entry = write(tmp_path, "🐈{sampler.Check.medical.choice}🐈!<child/entry.md>")
    (tmp_path / "child").mkdir()
    (tmp_path / "child/entry.md").write_text("🐈{sampler.Check.medical.score}", encoding="utf-8")
    binding = tmp_path / "explicit.yaml"
    binding.write_text("{}", encoding="utf-8")
    assert asyncio.run(adapter.render(entry, sampler_bindings={"Check": binding}, request="x", allow_sampler=True)) == "yes0.9"
    assert len(sampler_api) == 1


def test_named_root_include_uses_its_physical_owner(tmp_path, sampler_api):
    entry = write(tmp_path, "🐈!<%OTHER%/entry.md>")
    other = tmp_path / "other"
    other.mkdir()
    (other / "entry.md").write_text("🐈{sampler.Check.medical.choice}", encoding="utf-8")
    asset = other / "Check.yml"
    asset.write_text("{}", encoding="utf-8")
    assert asyncio.run(adapter.render(entry, roots={"OTHER": other}, request="x", allow_sampler=True)) == "yes"
    assert sampler_api[0][0].path == asset.resolve()


def test_missing_explicit_binding_reports_a_stable_error(tmp_path, sampler_api):
    entry = write(tmp_path, "🐈{sampler.Check.medical.choice}")
    with pytest.raises(catsnack.CatsnackError, match="E_DECISION_ASSET"):
        asyncio.run(adapter.render(entry, sampler_bindings={"Check": tmp_path / "missing.yml"}, request="x", allow_sampler=True))
    assert sampler_api == []


@pytest.mark.parametrize("latest_request", [None, 123, {"text": "original"}])
def test_missing_or_invalid_request_fails_before_inference(tmp_path, sampler_api, latest_request):
    entry = write(tmp_path, "🐈{decision('Q?')}")
    with pytest.raises(catsnack.CatsnackError, match="E_DECISION_REQUEST"):
        asyncio.run(adapter.render(entry, request=latest_request, allow_sampler=True))
    assert sampler_api == []


def test_unicode_request_is_passed_unchanged_to_each_sampler(tmp_path, sampler_api):
    entry = write(tmp_path, "🐈{decision('Q?')}🐈{sampler.Check.medical.choice}")
    (tmp_path / "Check.yml").write_text("{}", encoding="utf-8")

    latest = "old {chat.Opaque}" + "🦊e\u0301" * 10000
    asyncio.run(adapter.render(entry, request=latest, allow_sampler=True))
    assert sampler_api[0][0].kwargs["data"] == latest
    assert sampler_api[1][1]["request"] == latest


def test_invalid_context_fails_before_inference(tmp_path, sampler_api):
    entry = write(tmp_path, "🐈{decision('Q?')}")
    with pytest.raises(catsnack.CatsnackError, match="E_LIMIT_CONTEXT"):
        asyncio.run(adapter.render(entry, context={"big": "x" * 100}, limits={"context_json_bytes": 20}, request="x", allow_sampler=True))
    assert sampler_api == []


@pytest.mark.parametrize("context", [{"sampler": False}, {"sampler": {"Check": None}}, {"sampler": {"Check": {"medical": {"score": True}}}}])
def test_malformed_supplied_named_data_precedes_inference(tmp_path, sampler_api, context):
    entry = write(tmp_path, "🐈{sampler.Check.medical.score}")
    with pytest.raises(catsnack.CatsnackError, match="E_DECISION"):
        asyncio.run(adapter.render(entry, context=context, request="x", allow_sampler=True))
    assert sampler_api == []
