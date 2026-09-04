# catsnack

catsnack assembles UTF-8 text from explicit values and recursive files while ordinary braces stay inert. Its rare marker is useful in Markdown, JSON, Jinja examples, GitHub expressions, prompts, and skill files that already use braces for other meanings.

```text
Hello 🐈{name}
🐈<partials/rules.md>
```

## Install from GitHub

catsnack requires Rust 1.85 or newer and Cargo. Install Rust with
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

The canonical agent skill lives at [`skills/catsnack-fluency`](skills/catsnack-fluency). For user-wide discovery, link that directory at `~/.agents/skills/catsnack-fluency`; keep the repository directory as the source of truth.

## Quick start

```console
catsnack prompt.md -D name=Mattie
catsnack prompt.md --warn-missing
catsnack check prompt.md --data context.json
catsnack instructions.md --target-os windows
catsnack cat README.md
```

`catsnack cat` copies source bytes unchanged. For literal documentation, add
`<!-- 🐈{#raw} -->` as a hidden footer; see [raw source declarations](docs/language.md#raw-source-declarations).

## Syntax

One profile is active for the entire invocation.

| Meaning | Unicode, default | ASCII |
| --- | --- | --- |
| Value | `🐈{name}` | `CAT{name}` |
| Conditional | `🐈{#if enabled}` … `🐈{#endif}` | `CAT{#if enabled}` … `CAT{#endif}` |
| Optional include | `🐈?<part.md>` | `CAT?<part.md>` |
| Standard include | `🐈<part.md>` | `CAT<part.md>` |
| Required include | `🐈!<part.md>` | `CAT!<part.md>` |
| Line comment | `🐈// ignored` | `CAT// ignored` |
| Block comment | `🐈/* ignored 🐈*/` | `CAT/* ignored CAT*/` |
| Literal opener | `🐈🐈{name}` | `CATCAT{name}` |
| Raw source declaration | `🐈{#raw}` | `CAT{#raw}` |

Conditional sections support ordered `#if`, `#elif`, optional `#else`, and matching `#endif` directives. The first MiniJinja-truthy arm renders. An undefined evaluated condition warns as `W_MISSING_ENTRY` and acts false; `default` can provide an explicit fallback.

catsnack provides immutable `os.windows`, `os.linux`, and `os.macos` booleans. Exactly one is true on a supported target; all three are false on an unsupported target, where an ordinary `#else` can supply generic instructions. The target defaults to the compiled host and `--target-os windows|linux|macos` deliberately cross-renders another platform:

```text
🐈{#if os.windows}
PowerShell instructions
🐈{#elif os.linux}
Linux instructions
🐈{#elif os.macos}
macOS instructions
🐈{#endif}
```

Ordinary `{name}`, `{{ name }}`, `{% if %}`, JSON objects, and the inactive catsnack profile pass through unchanged. Included files inherit the selected profile. Inserted values are opaque and are never reparsed.

An optional missing include is silent, a standard missing include is warning-capable, and a required missing include fails with `E_REQUIRED_INCLUDE`. Every conditional arm is planned before rendering, so includes and static references in an unselected arm still require their filesystem, environment, filling, or model authority.

Missing standard includes and undefined evaluated expressions contribute no text and stay quiet during a normal render. Pass `-w` or `--warn-missing` to report selected-path warnings on stderr. The `check` command reports standard missing includes from every planned arm plus undefined expressions reached by rendering. The `default` filter still supplies its fallback before missing-value behavior applies.

Values use a restricted MiniJinja 2.24 expression environment with strict undefined detection, the fixed `os` object, and the `default` filter. catsnack 0.1 rejects `+`, `*`, and `~` outside string literals because those operators can amplify allocations before the output cap is checked. `-D enabled=false` supplies the truthy string `"false"`; use `--data` for typed booleans. See [the language contract](docs/language.md) for exact behavior.

## Authority

The entry file's parent is its default capability root. Includes cannot escape registered roots through absolute paths, `..`, symlinks, or junctions. Named roots are explicit:

```powershell
catsnack .\prompt.md --root SKILLDIR=C:\approved\skill
```

Process environment values are unavailable until individually granted with `--allow-env NAME`. The native core performs no network requests. Resource limits apply to sources, include expansion, expressions, context, and output. See [the security model](docs/security.md).

## Local telemetry

catsnack can keep an opt-in local history of command invocations and their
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

document = plan("prompt.md", target_os="linux")
print(document.required_references)
print(document.render({"name": "Mattie"}).text)
```

Chatsnack filling resolution is a separate pre-render phase:

```python
from catsnack.chatsnack import render

text = await render("prompt.md", task=task)
```

Only statically discovered, cat-prefixed `text.Name` and `chat.Name`
references enter that adapter. Discovery covers every conditional arm, including
arms that will not render. Explicit values win without a catalog lookup, and
unresolved chat fillings require `allow_chat=True` for each invocation.
Chatsnack expands those names through its normal filling engine.

The language-neutral byte corpus is in [`conformance/cases.json`](conformance/cases.json). Goal tests exercise the released command, Steer tests cover meaningful rules, and Unit tests stay close to parser mechanics.

The library also records ordered render provenance for future output sinks while the 0.1 CLI emits one flattened byte stream. See [the architecture note](docs/architecture.md).

## Status

The 0.1 Rust library and CLI now share one unpublished Cargo package. The
intended distribution path is compilation from the GitHub source tree;
crates.io and native binary publication remain disabled. See the
[Git installation readiness gates](docs/release-readiness.md).

## License

catsnack is licensed under the [MIT License](LICENSE.md). Third-party terms are listed in [THIRD_PARTY.md](THIRD_PARTY.md).

<!-- 🐈{#raw} -->
