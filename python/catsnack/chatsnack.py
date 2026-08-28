"""Optional, lazy Chatsnack filling integration for Catsnack."""

from __future__ import annotations

import importlib
import re
from collections.abc import Mapping
from typing import Any

from . import CatsnackFillingError, Plan, Rendered, plan


_STATIC_FILLING_REFERENCE = re.compile(
    r"^(?:text|chat)\.[A-Za-z_][A-Za-z0-9_]*$"
)


async def render(
    path,
    *,
    context: Mapping[str, Any] | None = None,
    allow_chat: bool = False,
    profile: str = "unicode",
    root_dir=None,
    roots=None,
    limits: Mapping[str, int] | None = None,
    filling_limits: Mapping[str, int] | Any | None = None,
    filling_source: Any | None = None,
    **variables: Any,
) -> str:
    """Resolve marked fillings, freeze the context, and return flat text."""

    rendered = await render_result(
        path,
        context=context,
        allow_chat=allow_chat,
        profile=profile,
        root_dir=root_dir,
        roots=roots,
        limits=limits,
        filling_limits=filling_limits,
        filling_source=filling_source,
        **variables,
    )
    return rendered.text


async def render_result(
    path,
    *,
    context: Mapping[str, Any] | None = None,
    allow_chat: bool = False,
    profile: str = "unicode",
    root_dir=None,
    roots=None,
    limits: Mapping[str, int] | None = None,
    filling_limits: Mapping[str, int] | Any | None = None,
    filling_source: Any | None = None,
    **variables: Any,
) -> Rendered:
    """Return text plus provenance after one bounded filling phase."""

    native_plan = plan(
        path,
        profile=profile,
        root_dir=root_dir,
        roots=roots,
        limits=limits,
    )
    frozen_context = _merge_explicit_context(context, variables)
    references = _adapter_references(native_plan, frozen_context)
    if references:
        resolved = await _resolve(
            references,
            frozen_context,
            allow_chat=allow_chat,
            filling_limits=filling_limits,
            filling_source=filling_source,
        )
        _merge_resolved_context(frozen_context, resolved.context)
    return native_plan.render(frozen_context)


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
    filling_limits,
    filling_source,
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
        "FillingLimits",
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

    if isinstance(filling_limits, Mapping):
        try:
            filling_limits = chatsnack.FillingLimits(**dict(filling_limits))
        except (TypeError, ValueError):
            raise CatsnackFillingError(
                "E_FILLING_LIMIT",
                "invalid Chatsnack filling limits",
                {
                    "code": "E_FILLING_LIMIT",
                    "message": "invalid Chatsnack filling limits",
                },
            ) from None

    try:
        return await chatsnack.resolve_fillings_a(
            references,
            variables=context,
            allow_chat=allow_chat,
            limits=filling_limits,
            source=filling_source,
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
