# Catsnack for Python

The Python package exposes Catsnack's native two-phase planner and renderer.
Its optional `catsnack.chatsnack` module resolves explicitly marked Chatsnack
fillings through Chatsnack 0.8.1 or newer without importing Chatsnack during
ordinary Catsnack use.

Planning accepts `target_os="windows"`, `"linux"`, or `"macos"` to
cross-render immutable `os.*` condition values. Omit it to use the platform
for which the native extension was compiled.

See the repository-level README for the language and security contract.
