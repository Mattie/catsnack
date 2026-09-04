"""Native Catsnack planning and deterministic rendering."""

from __future__ import annotations

import json
import math
import os
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Mapping

from . import _native


class CatsnackError(RuntimeError):
    """A safe, structured Catsnack diagnostic."""

    def __init__(self, code: str, message: str, diagnostic: Mapping[str, Any]):
        super().__init__(f"[{code}] {message}")
        self.code = code
        self.message = message
        self.diagnostic = dict(diagnostic)


class CatsnackFillingError(CatsnackError):
    """A filling authority, limit, or resolution failure."""


@dataclass(frozen=True)
class Rendered:
    """Flattened text and its ordered provenance events."""

    text: str
    events: tuple[Mapping[str, Any], ...]


class Plan:
    """An immutable source graph that can be rendered repeatedly."""

    def __init__(self, native_plan: _native.Plan):
        self._native_plan = native_plan

    @property
    def required_references(self) -> tuple[str, ...]:
        """Static references from every planned conditional arm."""
        return tuple(self._native_plan.required_references)

    @property
    def source_paths(self) -> tuple[str, ...]:
        return tuple(self._native_plan.source_paths)

    def render(self, context: Mapping[str, Any] | None = None) -> Rendered:
        if context is not None and not isinstance(context, Mapping):
            raise TypeError("render context must be a mapping")
        _reject_reserved_context({} if context is None else context)
        encoded = _encode_json(
            {} if context is None else context,
            "render context",
        )
        payload = _native_call(self._native_plan.render_json, encoded)
        decoded = json.loads(payload)
        return Rendered(
            text=decoded["text"],
            events=tuple(decoded["events"]),
        )


def plan(
    path: str | os.PathLike[str],
    *,
    root_dir: str | os.PathLike[str] | None = None,
    roots: Mapping[str, str | os.PathLike[str]] | None = None,
    profile: str = "unicode",
    limits: Mapping[str, int] | None = None,
    target_os: str | None = None,
) -> Plan:
    """Plan one file under an explicit or minimally inferred entry root."""

    entry_path = Path(os.path.abspath(os.fspath(path)))
    if root_dir is None:
        entry_root = entry_path.parent
        entry_relative = entry_path.name
    else:
        entry_root = Path(os.path.abspath(os.fspath(root_dir)))
        entry_relative = os.path.relpath(entry_path, entry_root)
    native_plan = _native_call(
        _native.plan_file,
        os.fspath(entry_root),
        entry_relative,
        _named_roots(roots),
        profile,
        _encode_json(limits, "limits") if limits is not None else None,
        target_os,
    )
    return Plan(native_plan)


def plan_text(
    source: str,
    *,
    root_dir: str | os.PathLike[str] | None = None,
    roots: Mapping[str, str | os.PathLike[str]] | None = None,
    profile: str = "unicode",
    limits: Mapping[str, int] | None = None,
    target_os: str | None = None,
) -> Plan:
    """Plan in-memory text; relative includes require ``root_dir``."""

    if not isinstance(source, str):
        raise TypeError("source must be a string")
    native_plan = _native_call(
        _native.plan_text,
        source,
        os.path.abspath(os.fspath(root_dir)) if root_dir is not None else None,
        _named_roots(roots),
        profile,
        _encode_json(limits, "limits") if limits is not None else None,
        target_os,
    )
    return Plan(native_plan)


def render(
    path: str | os.PathLike[str],
    context: Mapping[str, Any] | None = None,
    **plan_options: Any,
) -> Rendered:
    """Plan and render a file without filling adapters."""

    return plan(path, **plan_options).render(context)


def _named_roots(
    roots: Mapping[str, str | os.PathLike[str]] | None,
) -> list[tuple[str, str]]:
    if roots is None:
        return []
    if not isinstance(roots, Mapping):
        raise TypeError("roots must be a mapping of NAME to path")
    return [
        (name, os.path.abspath(os.fspath(path)))
        for name, path in roots.items()
    ]


def _reject_reserved_context(context: Mapping[str, Any]) -> None:
    if "os" in context:
        raise CatsnackError(
            "E_CONTEXT",
            "render context key 'os' is reserved by Catsnack",
            {
                "code": "E_CONTEXT",
                "message": "render context key 'os' is reserved by Catsnack",
            },
        )


def _encode_json(value: Any, label: str) -> str:
    try:
        return json.dumps(
            _freeze_json_like(value, set()),
            allow_nan=False,
            ensure_ascii=False,
            separators=(",", ":"),
            sort_keys=True,
        )
    except (TypeError, ValueError) as error:
        raise TypeError(f"{label} must contain only finite JSON-like values") from error


def _freeze_json_like(value: Any, active: set[int]) -> Any:
    if value is None or isinstance(value, (str, bool)):
        return value
    if isinstance(value, int):
        if -(2**63) <= value <= 2**64 - 1:
            return value
        raise ValueError("integer is outside Catsnack's JSON range")
    if isinstance(value, float):
        if math.isfinite(value):
            return value
        raise ValueError("floating-point value must be finite")
    if isinstance(value, Mapping):
        identity = id(value)
        if identity in active:
            raise ValueError("context contains a cycle")
        active.add(identity)
        try:
            frozen = {}
            for key, child in value.items():
                if not isinstance(key, str):
                    raise TypeError("JSON object keys must be strings")
                frozen[key] = _freeze_json_like(child, active)
            return frozen
        finally:
            active.remove(identity)
    if isinstance(value, list):
        identity = id(value)
        if identity in active:
            raise ValueError("context contains a cycle")
        active.add(identity)
        try:
            return [_freeze_json_like(child, active) for child in value]
        finally:
            active.remove(identity)
    raise TypeError(f"unsupported context value {type(value).__name__}")


def _native_call(function, *args):
    try:
        return function(*args)
    except _native.CatsnackNativeError as error:
        code = "E_CONTEXT"
        message = "native Catsnack operation failed"
        diagnostic: Mapping[str, Any] = {"code": code, "message": message}
        if len(error.args) >= 2:
            code, message = str(error.args[0]), str(error.args[1])
        if len(error.args) >= 3:
            try:
                loaded = json.loads(error.args[2])
                if isinstance(loaded, dict):
                    diagnostic = loaded
            except (TypeError, ValueError, json.JSONDecodeError):
                pass
        raise CatsnackError(code, message, diagnostic) from None


__all__ = [
    "CatsnackError",
    "CatsnackFillingError",
    "Plan",
    "Rendered",
    "plan",
    "plan_text",
    "render",
]
