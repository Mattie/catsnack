# Changelog

## Unreleased

Catsnack is under initial development.

- Missing includes and undefined values now render as empty text by default. Use `-w`/`--warn-missing`, or run `catsnack check`, to report them as `W_MISSING_ENTRY` warnings.
- Cat-prefixed `#if`/`#elif`/`#else`/`#endif` sections, optional and required include policies, and line/block comments now extend the evolving 0.1 source grammar with eager all-arm planning and typed provenance.
- Opt-in local command telemetry now records full start/finish lifecycle lines in bounded rotating text logs configured through `~/.catsnack/config.toml`.
