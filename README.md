# catsnack

catsnack reads text files like `cat` does, but templates the files using `🐈`-related tags beforehand.

## **Why use `catsnack` over `cat`?**
To save tokens and avoid context rot. There's so much wasted fluff in your skills, `AGENTS.md`, `SOUL.md`, and `CLAUDE.md`. And many of those are read into *every single chat* you start. See the [best practices](docs/best-practices.md) to see how to save thousands of tokens.

## **Why a `🐈`?**
There's lots of code in skill and markdown documents, and escaping {{{{{ makes a mess of editing/reading.

Besides, it's 2026, no one edits text files by hand anymore. Your agent has a `🐈` on its keyboard, so why restrict ourselves to ASCII?

## What does that look like?

Your Windows agent doesn't need the macOS setup instructions. Keep both in the source and let catsnack pick:

```markdown
# Working in this repo

Run the tests before opening a PR.

🐈{#if os.windows}
Use PowerShell for shell commands.
🐈{#elif os.linux or os.macos}
Use bash for shell commands.
🐈{#endif}

🐈// Maintainers: update the shell instructions when our tooling changes.
```

Save that as `instructions.md` and run `catsnack instructions.md`. The agent gets the shared rule and the shell instructions for its platform. The maintainer comment stays out of the output. Values and includes work too: `🐈{name}` fills a value, and `🐈<rules.md>` brings in another file.

One catch: the file has to go through catsnack. If your chat app injects `AGENTS.md` directly, adding tags won't change that read. Keep the auto-loaded file short and have it direct the agent to read the rest with catsnack. The [best practices](docs/best-practices.md) cover that setup.

## Install from GitHub

You'll need Rust 1.85 or newer and Cargo. If `cargo --version` doesn't work, install Rust with [`rustup`](https://rustup.rs/).

Once this repository is publicly available at the URL below, install from `main`:

```console
cargo install --git https://github.com/Mattie/catsnack.git --branch main --locked catsnack
```

Cargo puts the executable in `$CARGO_HOME/bin`, usually `~/.cargo/bin` on macOS and Linux or `%USERPROFILE%\.cargo\bin` on Windows. `rustup` normally adds that directory to `PATH`. Try a fresh shell if the command isn't found.

```console
catsnack --version
```

While the package version stays at `0.1.0`, use `--force` to replace an older install with a newer commit from `main`:

```console
cargo install --force --git https://github.com/Mattie/catsnack.git --branch main --locked catsnack
```

To install a specific revision, replace `<COMMIT>` with its full Git commit SHA:

```console
cargo install --git https://github.com/Mattie/catsnack.git --rev <COMMIT> --locked catsnack
```

Give your agent the lightweight [Markdown reader skill](skills/catsnack-md-reader) for read-only Markdown. Add the [fluency skill](skills/catsnack-fluency) when it also authors or validates catsnack templates. Link each chosen directory under `~/.agents/skills/` for user-wide discovery, with the repository copies as the source of truth. Installing the executable alone won't change which command your agent uses to read files.

## Quick start

Start with the file your agent keeps reading. A file with no active tags passes through as text; then you can add the bits that should vary:

```console
catsnack mylog.log
catsnack prompt.md -D name=Mattie
catsnack prompt.md -D name=Mattie -o rendered.md
```

Read several files with the same options in one call: `catsnack AGENTS.md docs/architecture.md`. After each file except the last, catsnack adds one LF if its rendered text does not already end in LF. For repeated reads, the launcher can set [session identity defaults](docs/security.md#environment-and-network).

Normal reads stay quiet. A missing value or missing standard include contributes no text, so use `check` while editing to catch instructions you accidentally left out. Add `--warn-missing` when you want warnings alongside the rendered output:

```console
catsnack prompt.md --warn-missing
catsnack check prompt.md --data context.json
```

Use `catsnack cat README.md` to copy source bytes unchanged. For documentation that should stay literal, add `<!-- 🐈{#raw} -->` as a hidden footer; see [raw source declarations](docs/language.md#raw-source-declarations).

## Syntax

Unicode is the default. Choose `--syntax ascii` to use `CAT` instead; the selected profile applies to the whole file and every include.

| Meaning | Unicode, default | ASCII |
| --- | --- | --- |
| Value | `🐈{name}` | `CAT{name}` |
| Conditional | `🐈{#if enabled}` … `🐈{#endif}` | `CAT{#if enabled}` … `CAT{#endif}` |
| Standard include | `🐈<part.md>` | `CAT<part.md>` |
| Optional include | `🐈?<part.md>` | `CAT?<part.md>` |
| Required include | `🐈!<part.md>` | `CAT!<part.md>` |
| Line comment | `🐈// ignored` | `CAT// ignored` |
| Block comment | `🐈/* ignored 🐈*/` | `CAT/* ignored CAT*/` |
| Literal opener | `🐈🐈{name}` | `CATCAT{name}` |
| Raw source declaration | `🐈{#raw}` | `CAT{#raw}` |

Ordinary `{name}`, `{{ name }}`, `{% if %}`, JSON, and GitHub expressions pass through unchanged. Tags from the inactive profile do too. An inserted value is emitted as text: tags inside it never become another round of expansion.

Start with plain `🐈<part.md>` for includes. A missing file contributes no text. The `!` and `?` variants let you choose different missing-file behavior; see the [include rules](docs/language.md#includes).

`-w` (or `--warn-missing`) reports missing standard includes and undefined values on the path that renders. `check` also reports missing standard includes in conditional arms that won't render. These warnings use `W_MISSING_ENTRY`; the `default` filter can supply a fallback for an undefined value.

### Conditions and platform instructions

Conditional sections start with `#if`, accept `#elif` and an optional `#else`, and end with `#endif`. The first condition that MiniJinja considers true supplies the output. An undefined condition acts false and produces a warning; use `default` when you want an explicit fallback.

The built-in `os.windows`, `os.linux`, and `os.macos` booleans select the platform instructions. Use separate arms when the commands differ:

```text
🐈{#if os.windows}
PowerShell instructions
🐈{#elif os.linux}
Linux instructions
🐈{#elif os.macos}
macOS instructions
🐈{#endif}
```

The target defaults to the platform the executable was built for. To produce instructions for another platform:

```console
catsnack instructions.md --target-os windows
```

Exactly one OS boolean is true on a supported target. On other targets, all three are false; add an `#else` for a portable fallback. These values are fixed by catsnack and can't be replaced through the render context.

A smaller result doesn't mean catsnack skipped reading the other branches. Planning visits every arm, including its files and static references. Files that exist must parse, and an unselected branch can still need environment, filling, or model authority. The savings here are in what reaches the agent's context.

### Values

Values use a restricted MiniJinja 2.24 expression environment with strict undefined detection, the fixed `os` object, and the `default` filter.

Watch out for `-D enabled=false`: it passes the string `"false"`, which is truthy. Use `--data` with a JSON boolean when you mean false.

catsnack 0.1 rejects `+`, `*`, and `~` outside string literals because they can allocate large intermediate values before the output limit is checked. The [language contract](docs/language.md) has the full rules.

## File and environment access

Includes must stay inside their configured roots. By default, the entry file's parent directory is the root; path traversal and links can't take an include outside it. Grant another directory explicitly with a named root:

```powershell
catsnack .\prompt.md --root SKILLDIR=C:\approved\skill
```

Process environment values need an individual `--allow-env NAME` grant. The native core makes no network requests, and limits apply to source sizes, include expansion, expressions, context, and output. See the [security model](docs/security.md) for the boundaries.

## Local telemetry

Want to see which commands actually ran? Local command history is off by default. Enable it in `~/.catsnack/config.toml`:

```toml
[telemetry]
mode = "full"
max_file_bytes = 5242880
max_files = 5
```

Logs rotate under `~/.catsnack/telemetry/commands.log`. Full capture includes every argument value and the working directory, so secrets passed on the command line end up in the log too.

Logging failures don't affect the command's output or status. Telemetry makes no network requests. The [telemetry design](docs/local-cli-telemetry.md) describes the format and retention rules.

## Python

If you're building the agent's read path yourself, the optional Python package gives you the same planner and renderer. It uses a native ABI3 extension built without the default `cli` feature, so CLI-only dependencies stay out of the Python build.

```python
from catsnack import plan

document = plan("prompt.md", target_os="linux")
print(document.required_references)
print(document.render({"name": "Mattie"}).text)
```

The Chatsnack adapter resolves fillings before rendering:

```python
from catsnack.chatsnack import render

text = await render("prompt.md", task=task)
```

The adapter handles statically discovered, cat-prefixed `text.Name` and `chat.Name` references from every conditional arm. Explicit values take precedence and skip the catalog lookup. Unresolved chat fillings need `allow_chat=True` on each invocation. Chatsnack expands the names through its normal filling engine.

## Development

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

Rust and Python share the [language-neutral byte corpus](conformance/cases.json). Goal tests exercise the released command, Steer tests cover behavior rules, and Unit tests cover parser mechanics.

The library records where each rendered piece came from, so future output sinks can use that provenance. The 0.1 CLI prints one flattened byte stream. See the [architecture note](docs/architecture.md).

## Status

The 0.1 Rust library and CLI share one unpublished Cargo package. Distribution is intended to use builds from the GitHub source tree; crates.io and native binary publication remain disabled. The [Git installation readiness gates](docs/release-readiness.md) track what remains before that path is ready.

## License

catsnack is licensed under the [MIT License](LICENSE.md). Third-party terms are listed in [THIRD_PARTY.md](THIRD_PARTY.md).

## See Also

Like saving on tokens? Check out qurtail on Github
<!-- 🐈{#raw} -->
