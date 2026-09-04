# Changelog

## Unreleased

Catsnack is under initial development.

- Missing includes and undefined values now render as empty text by default. Use `-w`/`--warn-missing`, or run `catsnack check`, to report them as `W_MISSING_ENTRY` warnings.
- Cat-prefixed `#if`/`#elif`/`#else`/`#endif` sections, optional and required include policies, and line/block comments now extend the evolving 0.1 source grammar with eager all-arm planning and typed provenance.
- Immutable `os.windows`, `os.linux`, and `os.macos` condition values now default to the compiled host and support deliberate cross-target rendering through Rust, CLI, and Python planning options. The top-level render-context name `os` is now reserved and fails with `E_CONTEXT`.
- Opt-in local command telemetry now records full start/finish lifecycle lines in bounded rotating text logs configured through `~/.catsnack/config.toml`.
