# Catsnack

Catsnack assembles UTF-8 text from explicit values and recursive files while ordinary braces stay inert. Its rare marker is useful in Markdown, JSON, Jinja examples, GitHub expressions, prompts, and skill files that already use braces for other meanings.

```text
Hello 🐈{name}
🐈<partials/rules.md>
```

```powershell
cargo run --release -- .\prompt.md -D name=Mattie
cargo run --release -- check .\prompt.md --data .\context.json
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

## Development

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

The optional Python package uses the same Rust core through a native ABI3
extension:

```python
from catsnack import plan

document = plan("prompt.md")
print(document.required_references)
print(document.render({"name": "Mattie"}).text)
```

Chatsnack filling resolution is a separate, lazy phase:

```python
from catsnack.chatsnack import render

text = await render("prompt.md", task=task)
```

Only statically discovered, cat-prefixed `text.Name` and `chat.Name`
references enter that adapter. Explicit values win without a catalog lookup,
and unresolved chat fillings require `allow_chat=True` for each invocation.

The language-neutral byte corpus is in [`conformance/cases.json`](conformance/cases.json). Goal tests exercise the released command, Steer tests cover meaningful rules, and Unit tests stay close to parser mechanics.

The core also records ordered render provenance for future output sinks while the 0.1 CLI emits one flattened byte stream. See [the architecture note](docs/architecture.md).

## Status

The 0.1 native core, CLI, Python binding, Chatsnack adapter, and agent skill are implemented and unreleased. Publication follows the [release-readiness gates](docs/release-readiness.md), including hosted cross-platform conformance and artifact verification.

## License

Catsnack is licensed under the [MIT License](LICENSE-MIT). Third-party terms are listed in [THIRD_PARTY.md](THIRD_PARTY.md).
