"""Optional, lazy Chatsnack filling integration for catsnack."""

from __future__ import annotations

import importlib
import json
import math
import re
from collections.abc import Mapping
from pathlib import Path
from typing import Any

from . import (
    CatsnackFillingError, Plan, Rendered, _encode_json, _reject_reserved_context, plan,
)


_STATIC_FILLING_REFERENCE = re.compile(
    r"^(?:text|chat)\.[A-Za-z_][A-Za-z0-9_]*$"
)
_SAMPLER_REFERENCE = re.compile(
    r"^sampler\.([A-Za-z_][A-Za-z0-9_]*)\."
    r"([A-Za-z_][A-Za-z0-9_]*)\.(choice|score|confidence)$"
)


async def render(
    path,
    *,
    context: Mapping[str, Any] | None = None,
    allow_chat: bool = False,
    allow_sampler: bool = False,
    request: str | None = None,
    decisions: Mapping[str, bool] | None = None,
    sampler_bindings: Mapping[str, str | Path] | None = None,
    decision_params: Mapping[str, Any] | None = None,
    profile: str = "unicode",
    root_dir=None,
    roots=None,
    limits: Mapping[str, int] | None = None,
    target_os: str | None = None,
    **variables: Any,
) -> str:
    """Resolve marked fillings, freeze the context, and return flat text."""

    rendered = await render_result(
        path,
        context=context,
        allow_chat=allow_chat,
        allow_sampler=allow_sampler,
        request=request,
        decisions=decisions,
        sampler_bindings=sampler_bindings,
        decision_params=decision_params,
        profile=profile,
        root_dir=root_dir,
        roots=roots,
        limits=limits,
        target_os=target_os,
        **variables,
    )
    return rendered.text


async def render_result(
    path,
    *,
    context: Mapping[str, Any] | None = None,
    allow_chat: bool = False,
    allow_sampler: bool = False,
    request: str | None = None,
    decisions: Mapping[str, bool] | None = None,
    sampler_bindings: Mapping[str, str | Path] | None = None,
    decision_params: Mapping[str, Any] | None = None,
    profile: str = "unicode",
    root_dir=None,
    roots=None,
    limits: Mapping[str, int] | None = None,
    target_os: str | None = None,
    **variables: Any,
) -> Rendered:
    """Evaluate one dynamic batch and independent named assets, then render once.

    Inference requires ``allow_sampler`` and an explicit latest ``request``.
    The supplied request is passed unchanged. Named assets retain their
    authored settings; request-length failures use normal evaluation errors.
    """

    frozen_context = _merge_explicit_context(context, variables)
    _reject_reserved_context(frozen_context)
    frozen_context = json.loads(_encode_json(frozen_context, "render context"))
    if type(allow_sampler) is not bool or type(allow_chat) is not bool:
        raise TypeError("model permissions must be Boolean")
    native_plan = plan(
        path,
        profile=profile,
        root_dir=root_dir,
        roots=roots,
        limits=limits,
        target_os=target_os,
    )
    _check_context_size(native_plan, frozen_context)
    answers = _decision_answers(native_plan, decisions)
    pending = [item for item in native_plan.decisions if item["id"] not in answers]
    named = _named_requirements(native_plan, frozen_context)
    if pending or named:
        if not allow_sampler:
            _raise_filling_error(
                "E_FILLING_AUTH", "Sampler inference requires allow_sampler=True",
            )
        if not isinstance(request, str):
            _raise_filling_error(
                "E_DECISION_REQUEST",
                "unresolved decisions require the latest request as a string",
            )
        paths = _sampler_paths(native_plan, named, sampler_bindings)
        api = _sampler_api()
        if pending:
            params = json.loads(_encode_json(decision_params or {}, "decision_params"))
            try:
                dynamic = api.Sampler(
                    data=request,
                    questions=[
                        api.Question(name=item["id"], question=item["question"])
                        for item in pending
                    ],
                    expand=False,
                    params=params,
                )
            except Exception:
                _raise_filling_error("E_DECISION", "invalid dynamic Sampler configuration")
            sample = await _ask(dynamic)
            for item in pending:
                try:
                    value = sample.answers[item["id"]].yes
                except (AttributeError, KeyError, TypeError):
                    _raise_filling_error(
                        "E_DECISION",
                        "dynamic Sampler returned a missing or malformed Boolean answer",
                    )
                if type(value) is not bool:
                    _raise_filling_error(
                        "E_DECISION", "dynamic Sampler returned a non-Boolean answer",
                    )
                answers[item["id"]] = value
        # Keep Samples alive for this invocation and project only requested leaves.
        samples = {}
        for name, leaves in named.items():
            try:
                sampler = api.Sampler().load(paths[name])
            except Exception:
                _raise_filling_error("E_DECISION_ASSET", f"could not load sampler.{name}")
            samples[name] = await _ask(
                sampler,
                request=request,
                **({} if allow_chat else {"chat": _DeniedNamespace("Chat")}),
            )
            namespace = frozen_context.setdefault("sampler", {}).setdefault(name, {})
            for question, field in leaves:
                try:
                    value = getattr(samples[name].answers[question], field)
                except (AttributeError, KeyError, TypeError):
                    _raise_filling_error(
                        "E_DECISION",
                        f"missing answer field in sampler.{name}.{question}.{field}",
                    )
                _validate_answer_field(value, field)
                namespace.setdefault(question, {})[field] = value
    references = _adapter_references(native_plan, frozen_context)
    if references:
        resolved = await _resolve(
            references,
            frozen_context,
            allow_chat=allow_chat,
            allow_sampler=allow_sampler,
        )
        _merge_resolved_context(frozen_context, resolved)
    return native_plan.render(frozen_context, decisions=answers)


def _check_context_size(native_plan, context):
    """Reject invalid or oversized explicit data before any model work."""
    size = len(_encode_json(context, "render context").encode("utf-8"))
    if size > native_plan._native_plan.context_json_bytes:
        _raise_filling_error("E_LIMIT_CONTEXT", "render context exceeds the plan's byte limit")


def _decision_answers(native_plan, supplied):
    """Validate offline IDs and strictly typed Boolean answers before inference."""
    if supplied is None:
        return {}
    if not isinstance(supplied, Mapping):
        raise TypeError("decisions must be a mapping")
    known = {item["id"] for item in native_plan.decisions}
    if any(
        key not in known or type(value) is not bool
        for key, value in supplied.items()
    ):
        _raise_filling_error("E_DECISION", "decisions must map known IDs to Boolean answers")
    return dict(supplied)


def _named_requirements(native_plan, context):
    """Select unresolved named leaves; explicit values bypass their evaluation."""
    named = {}
    for reference in native_plan.required_references:
        match = _SAMPLER_REFERENCE.fullmatch(reference)
        if match is None:
            if reference == "sampler" or reference.startswith("sampler."):
                _raise_filling_error(
                    "E_DECISION", "use sampler.Name.question.choice, score, or confidence",
                )
            continue
        name, question, field = match.groups()
        value = context.get("sampler", {})
        for key in (name, question, field):
            if not isinstance(value, Mapping):
                _raise_filling_error(
                    "E_DECISION", f"supplied namespace for {reference} must be a mapping",
                )
            if key not in value:
                named.setdefault(name, set()).add((question, field))
                break
            value = value[key]
        else:
            _validate_answer_field(value, field)
    return named


def _validate_answer_field(value, field):
    """Require finite typed values instead of MiniJinja truthiness coercion."""
    if field == "choice":
        valid = isinstance(value, str) and bool(value)
    else:
        valid = type(value) in (int, float) and math.isfinite(value)
        if field == "confidence":
            valid = valid and 0 <= value <= 1
    if not valid:
        _raise_filling_error("E_DECISION", f"invalid Sampler {field} answer")


def _sampler_paths(native_plan, named, bindings):
    """Resolve each asset beside every referring Markdown before inference."""
    if bindings is not None and not isinstance(bindings, Mapping):
        raise TypeError("sampler_bindings must map names to explicit YAML paths")
    paths = {}
    locations = {}
    for site in native_plan.reference_sites:
        match = _SAMPLER_REFERENCE.fullmatch(site["name"])
        if match is None or match[1] not in named:
            continue
        name = match[1]
        path = _sampler_path(
            name, site["source_path"], bindings.get(name) if bindings else None,
        )
        if name in paths and paths[name] != path:
            _raise_filling_error(
                "E_DECISION_ASSET",
                f"sampler.{name} resolves to different files at {locations[name]} "
                f"and {site['source']}; use distinct names or sampler_bindings",
            )
        paths[name], locations[name] = path, site["source"]
    return paths


def _sampler_path(name, owner, binding):
    """Select one sibling YAML or an explicit binding, with stable I/O errors."""
    try:
        if binding is not None:
            path = Path(binding).resolve(strict=True)
            if path.suffix not in (".yml", ".yaml") or not path.is_file():
                _raise_filling_error("E_DECISION_ASSET", f"invalid YAML binding for {name}")
            return path
        if owner is None:
            _raise_filling_error(
                "E_DECISION_ASSET", f"sampler.{name} needs an explicit binding for in-memory source",
            )
        directory = Path(owner).parent
        candidates = [
            directory / (name + suffix) for suffix in (".yml", ".yaml")
            if (directory / (name + suffix)).exists()
        ]
        if len(candidates) != 1:
            _raise_filling_error(
                "E_DECISION_ASSET",
                f"sampler.{name} needs exactly one of {name}.yml or {name}.yaml beside {owner}",
            )
        path = candidates[0].resolve(strict=True)
        if not path.is_file() or not path.is_relative_to(directory.resolve()):
            _raise_filling_error(
                "E_DECISION_ASSET", f"sampler.{name} asset escapes its Markdown directory",
            )
        return path
    except CatsnackFillingError:
        raise
    except (OSError, RuntimeError):
        _raise_filling_error("E_DECISION_ASSET", f"could not access sampler.{name} YAML asset")


def _sampler_api():
    """Load the optional public Sampler/Question API only when needed."""
    try:
        api = importlib.import_module("chatsnack")
        if not hasattr(api, "Sampler") or not hasattr(api, "Question"):
            raise ImportError
        return api
    except Exception:
        _raise_filling_error("E_FILLING_RESOLVE", "decisions require chatsnack 0.9.2 or later")


class _DeniedNamespace:
    """An ordinary filling override that refuses nested model asset lookups."""

    def __init__(self, label):
        self.label = label

    def __getattr__(self, key):
        _raise_filling_error("E_FILLING_AUTH", f"nested {self.label} inference requires its separate permission")

    def __getitem__(self, key):
        return self.__getattr__(key)


async def _ask(sampler, **fillings):
    """Use normal per-Sampler retries; never split or combine evaluations."""
    try:
        return await sampler.ask_a(**fillings)
    except CatsnackFillingError:
        raise
    except Exception:
        _raise_filling_error("E_DECISION", "Sampler evaluation failed; no output was rendered")


def _adapter_references(
    native_plan: Plan,
    context: Mapping[str, Any],
) -> list[str]:
    references: list[str] = []
    for reference in native_plan.required_references:
        if _STATIC_FILLING_REFERENCE.fullmatch(reference) is None:
            continue
        vendor, name = reference.split(".", 1)
        if vendor in context and not isinstance(context[vendor], Mapping):
            continue
        if isinstance(context.get(vendor), Mapping) and name in context[vendor]:
            continue
        references.append(reference)
    return references


async def _resolve(
    references: list[str],
    context: Mapping[str, Any],
    *,
    allow_chat: bool,
    allow_sampler: bool = False,
):
    try:
        chatsnack = importlib.import_module("chatsnack")
    except Exception:
        raise CatsnackFillingError(
            "E_FILLING_RESOLVE",
            "Chatsnack is not available for filling resolution",
            {
                "code": "E_FILLING_RESOLVE",
                "message": "Chatsnack is not available for filling resolution",
            },
        ) from None

    required_api = (
        "FillingAuthorityError",
        "FillingError",
        "FillingLimitError",
        "resolve_fillings_a",
    )
    if any(not hasattr(chatsnack, name) for name in required_api):
        raise CatsnackFillingError(
            "E_FILLING_RESOLVE",
            "the installed Chatsnack does not provide the filling resolver API",
            {
                "code": "E_FILLING_RESOLVE",
                "message": (
                    "the installed Chatsnack does not provide the filling "
                    "resolver API"
                ),
            },
        )

    try:
        return await chatsnack.resolve_fillings_a(
            references,
            variables=context,
            allow_chat=allow_chat,
            **({"allow_sampler": True} if allow_sampler else {}),
        )
    except chatsnack.FillingAuthorityError as error:
        _raise_filling_error("E_FILLING_AUTH", str(error))
    except chatsnack.FillingLimitError as error:
        _raise_filling_error("E_FILLING_LIMIT", str(error))
    except chatsnack.FillingError as error:
        _raise_filling_error("E_FILLING_RESOLVE", str(error))


def _raise_filling_error(code: str, message: str):
    raise CatsnackFillingError(
        code,
        message,
        {"code": code, "message": message},
    ) from None


def _merge_explicit_context(
    context: Mapping[str, Any] | None,
    variables: Mapping[str, Any],
) -> dict[str, Any]:
    if context is None:
        merged: dict[str, Any] = {}
    elif isinstance(context, Mapping):
        merged = dict(context)
    else:
        raise TypeError("context must be a mapping")
    merged.update(variables)
    return merged


def _merge_resolved_context(
    target: dict[str, Any],
    resolved: Mapping[str, Mapping[str, Any]],
) -> None:
    for vendor, values in resolved.items():
        existing = target.get(vendor)
        if existing is None:
            target[vendor] = dict(values)
            continue
        if not isinstance(existing, Mapping):
            continue
        merged = dict(values)
        merged.update(existing)
        target[vendor] = merged


__all__ = ["render", "render_result"]
