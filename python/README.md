# catsnack for Python

The Python package exposes catsnack's native two-phase planner and renderer.
Its optional `catsnack.chatsnack` module resolves explicitly marked Chatsnack
fillings through chatsnack 0.9.2 or newer without importing chatsnack during
ordinary catsnack use.

Planning accepts `target_os="windows"`, `"linux"`, or `"macos"` to
cross-render immutable `os.*` condition values. Omit it to use the platform
for which the native extension was compiled.

See the repository-level README for the language and security contract.

The adapter supports one dynamic batch of `decision("…")` questions and
independent named YAML Samplers. See [decisions](../docs/decisions.md) for
`request=`, explicit inference permission, deferred request windowing, and offline
answer inputs.

<!-- 🐈{#raw} -->
