# Changelog

## Unreleased

catsnack is under initial development.

- Added `🐈{#raw}` headers and footers, plus hidden `<!-- 🐈{#raw} -->` footers, to preserve literal documentation.
- `catsnack cat INPUT` copies one file or stdin (`-`) to stdout as arbitrary bytes, with separate `E_INPUT_IO` and `E_OUTPUT_IO` diagnostics.

- Missing includes and undefined values now render as empty text by default. Use `-w`/`--warn-missing`, or run `catsnack check`, to report them as `W_MISSING_ENTRY` warnings.
- Added conditional sections (`🐈{#if …}`, `🐈{#elif …}`, `🐈{#else}`, `🐈{#endif}`), optional/required includes (`🐈?<…>`, `🐈!<…>`), and comments (`🐈//`, `🐈/* … 🐈*/`), with eager all-arm planning and typed provenance.
- Immutable `os.windows`, `os.linux`, and `os.macos` condition values now default to the compiled host and support deliberate cross-target rendering through Rust, CLI, and Python planning options. The top-level render-context name `os` is now reserved and fails with `E_CONTEXT`.
- Opt-in local command telemetry now records full start/finish lifecycle lines in bounded rotating text logs configured through `~/.catsnack/config.toml`.

<!-- 🐈{#raw} -->
