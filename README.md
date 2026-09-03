# Catsnack

Catsnack assembles UTF-8 text from explicit values and recursive files while ordinary braces stay inert. Its rare marker is useful in Markdown, JSON, Jinja examples, GitHub expressions, prompts, and skill files that already use braces for other meanings.

```text
Hello 🐈{name}
🐈<partials/rules.md>
```

## Install from GitHub

Catsnack requires Rust 1.85 or newer and Cargo. Install Rust with
[`rustup`](https://rustup.rs/) if `cargo --version` is unavailable. After this
repository is available publicly at the URL below, install the current `main`
branch:

```console
cargo install --git https://github.com/Mattie/catsnack.git --branch main --locked catsnack
```

Cargo places commands in `$CARGO_HOME/bin`, normally `~/.cargo/bin` on macOS
and Linux or `%USERPROFILE%\.cargo\bin` on Windows. `rustup` normally adds that
directory to `PATH`; open a fresh shell if the command is initially unavailable.

```console
catsnack --version
catsnack mylog.log
catsnack prompt.md -D name=Mattie -o rendered.md
```

While the version remains `0.1.0`, use `--force` to update an existing install
from a newer `main` commit:

```console
cargo install --force --git https://github.com/Mattie/catsnack.git --branch main --locked catsnack
```

For a reproducible install, replace `<COMMIT>` with a full Git commit SHA:

```console
cargo install --git https://github.com/Mattie/catsnack.git --rev <COMMIT> --locked catsnack
```

## Quick start

```console
catsnack prompt.md -D name=Mattie
catsnack check prompt.md --data context.json
```

## Syntax

One profile is active for the entire invocation.

| Profile | Value | Include | Literal opener |
| --- | --- | --- | --- |
| Unicode, default | `🐈{name}` | `🐈<part.md>` | `🐈🐈{name}` |
| ASCII | `CAT{name}` | `CAT<part.md>` | `CATCAT{name}` |

Ordinary `{name}`, `{{ name }}`, `{% if %}`, JSON objects, and the inactive Catsnack profile pass through unchanged. Included files inherit the selected profile. Inserted values are opaque and are never reparsed.

Values use a restricted MiniJinja 2.24 expression environment with strict undefined behavior and the `default` filter. Catsnack 0.1 rejects `+`, `*`, and `~` outside string literals because those operators can amplify allocations before the output cap is checked. See [the language contract](docs/language.md) for exact behavior.

## Authority

The entry file's parent is its default capability root. Includes cannot escape registered roots through absolute paths, `..`, symlinks, or junctions. Named roots are explicit:

```powershell
catsnack .\prompt.md --root SKILLDIR=C:\approved\skill
```

Process environment values are unavailable until individually granted with `--allow-env NAME`. The native core performs no network requests. Resource limits apply to sources, include expansion, expressions, context, and output. See [the security model](docs/security.md).

## Local telemetry

Catsnack can keep an opt-in local history of command invocations and their
normal exit status. Create `~/.catsnack/config.toml` to enable full capture:

```toml
[telemetry]
mode = "full"
max_file_bytes = 5242880
max_files = 5
```

Logs rotate under `~/.catsnack/telemetry/commands.log`. Full mode records every
argument value and the working directory, so command-line secrets also appear
in this local file. Telemetry is best effort, stays quiet when unavailable,
and performs no network requests. See the [local telemetry design](docs/local-cli-telemetry.md)
for the text format, privacy boundary, and retention behavior.

## Development

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

The optional Python package uses the same Rust library through a native ABI3
extension. Its build disables the default `cli` feature, so CLI-only
dependencies stay out of Python-only builds:

```python
from catsnack import plan

document = plan("prompt.md")
print(document.required_references)
print(document.render({"name": "Mattie"}).text)
```

Chatsnack filling resolution is a separate pre-render phase:

```python
from catsnack.chatsnack import render

text = await render("prompt.md", task=task)
```

Only statically discovered, cat-prefixed `text.Name` and `chat.Name`
references enter that adapter. Explicit values win without a catalog lookup,
and unresolved chat fillings require `allow_chat=True` for each invocation.
Chatsnack expands those names through its normal filling engine.

The language-neutral byte corpus is in [`conformance/cases.json`](conformance/cases.json). Goal tests exercise the released command, Steer tests cover meaningful rules, and Unit tests stay close to parser mechanics.

The library also records ordered render provenance for future output sinks while the 0.1 CLI emits one flattened byte stream. See [the architecture note](docs/architecture.md).

## Status

The 0.1 Rust library and CLI now share one unpublished Cargo package. The
intended distribution path is compilation from the GitHub source tree;
crates.io and native binary publication remain disabled. See the
[Git installation readiness gates](docs/release-readiness.md).

## License

Catsnack is licensed under the [MIT License](LICENSE.md). Third-party terms are listed in [THIRD_PARTY.md](THIRD_PARTY.md).
