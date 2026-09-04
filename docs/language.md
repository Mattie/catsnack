# catsnack 0.1 language contract

## Profiles and prefix runs

The Unicode profile uses U+1F408 CAT (`🐈`). A variation selector is separate text. The ASCII profile uses exact uppercase `CAT`. Select one profile once with `--syntax unicode|ascii`; every include and named root inherits it.

An active prefix must immediately precede `{`, `<`, `?<`, `!<`, `//`, `/*`, or `*/`. For a maximal prefix run followed by one of those marker leads, each pair emits one literal prefix. An odd final prefix activates the marker. An even run emits the marker lead literally and scanning resumes after it. A prefix followed by anything else is ordinary text.

With `name=Mattie`:

```text
🐈{name}       -> Mattie
🐈🐈{name}     -> 🐈{name}
🐈🐈🐈{name}   -> 🐈Mattie
🐈🐈🐈🐈{name} -> 🐈🐈{name}
```

The same prefix-run rule escapes includes, comment openers, and comment closers. Emitted literal text is never rescanned. Later source remains active, so nested examples must double each prefix that needs to survive.

## Values

The value scanner balances `()`, `[]`, and `{}` outside single- and double-quoted strings. Newlines are allowed. The body is one MiniJinja 2.24 expression with:

- strict undefined detection;
- one registered filter, `default`;
- one immutable built-in object, `os`;
- an immutable JSON-like context;
- fuel and recursion limits;
- no other globals, functions, methods, loaders, templates, time, randomness, environment access, or network access;
- no `+`, `*`, or `~` operator outside a string literal.

Supported results are strings, null, booleans, integers, and finite floats. Strings are emitted raw; null is `null`; booleans are lowercase; numbers use stable JSON spelling. Collections, iterables, bytes, and host objects fail. An undefined expression emits no text after filters have had a chance to supply a value. Inserted strings remain opaque.

## Target OS defines

The built-in `os` object has exactly three boolean members: `os.windows`, `os.linux`, and `os.macos`. For a supported target exactly one is true. On any other compiled target all three are false, so sources can use an ordinary `#else` for generic instructions.

The target defaults to the operating system for which the catsnack executable was compiled. `--target-os windows|linux|macos` selects another target deliberately; Rust uses `Planner::with_target_os`, and Python planning functions accept `target_os="windows"|"linux"|"macos"`. The selected target is frozen into the plan. A caller-supplied top-level `os` context key fails with `E_CONTEXT` and cannot replace or extend the built-in. The fixed object does not count against the caller context-byte limit.

Static reference discovery still reports `os.*` expressions from every conditional arm. catsnack handles the three supported references internally; unknown members remain undefined, and none require environment, filling, filesystem, or model authority.

## Conditional sections

`🐈{#if expression}` starts a conditional section. It can be followed by zero or more `🐈{#elif expression}` arms, one optional `🐈{#else}` arm, and one required `🐈{#endif}`. Directive keywords are lowercase and exact. Surrounding ASCII spaces and tabs inside the braces are allowed; `#if` and `#elif` require a non-empty expression. Any other cat-prefixed brace body whose trimmed text starts with `#` is a reserved control directive and fails with `E_SYNTAX`.

Conditions use the same restricted MiniJinja environment as values, but all JSON-like result types participate in MiniJinja truthiness. catsnack evaluates conditions in source order and renders the first truthy arm, otherwise the fallback when present. An evaluated undefined condition emits `W_MISSING_ENTRY` and acts false; `default` can handle it without a warning. Conditions after a match and values in unselected bodies are not evaluated.

Planning still parses every arm, discovers every static reference, and recursively resolves every include before rendering. Required missing sources, invalid child syntax, denied static environment references, and Chatsnack filling authority in an unselected arm can therefore fail or incur authorized work before branch selection.

## Includes

`🐈?<relative/path.md>`, `🐈<relative/path.md>`, and `🐈!<relative/path.md>` are optional, standard, and required includes. They read source relative to the including file inside the same capability root. The same modifiers work with named-root requests such as `🐈?<%SKILLDIR%/path.md>`. Root names match `[A-Z][A-Z0-9_]*` and never read process environment variables.

Include specs are static. catsnack trims surrounding ASCII space and tab, uses `/` as the portable separator, and rejects empty paths, absolute paths, Windows drive prefixes, backslashes, NUL, and control characters. Capability-relative resolution decides whether `.` and `..` stay inside the root.

Planning reads and parses every canonical source identity once, detects active-stack cycles, and freezes source bytes before rendering. Repeated include sites can reuse a frozen source. Rendering walks the selected plan depth-first in source order.

Only genuine source absence varies by include policy. An optional missing include emits no text and no warning. A standard missing include emits no text and records `W_MISSING_ENTRY`. A required missing include fails planning with `E_REQUIRED_INCLUDE`, including in an unselected arm. Invalid paths, root escapes, cycles, permission or I/O failures, invalid UTF-8, and child syntax errors remain fatal for every policy.

Normal rendering is quiet. `-w`/`--warn-missing` reports standard missing includes and undefined expressions encountered on the selected render path. `check` reports standard missing includes from every planned arm, followed by render-path undefined warnings, with exact duplicate diagnostics removed. A missing top-level input remains an error.

## Comments

`🐈//` removes bytes through the end of the current line but preserves its exact `CRLF`, `LF`, or lone `CR` terminator. `🐈/*` removes itself and every byte through the first active `🐈*/`. Block comments do not nest; another opener inside one is comment text. A doubled prefix neutralizes a closer, while an unterminated block or an active closer outside a block fails with `E_SYNTAX`.

Comment contents are opaque: markers, directives, include requests, malformed expressions, and filling references inside them are never parsed, planned, evaluated, or represented by render events.

## Encoding

Every source must be UTF-8. One BOM is accepted only at offset zero of each source and is removed. Output has no BOM. Literal CRLF, LF, and trailing newlines are preserved exactly. A BOM-free file without the active prefix is byte-identical after rendering.

## CLI precedence

`--data` supplies one typed JSON object. `-D KEY=VALUE` supplies top-level strings and wins over matching JSON keys. Consequently, `-D enabled=false` supplies the truthy string `"false"`; use a typed JSON boolean through `--data` or compare the string explicitly. Explicit `env` context wins over allowed process environment. An allowed missing process value stays undefined so `default` can handle it.

`env.NAME` conditions follow the same authority rule as value expressions: put a typed `env` object in `--data`, or grant an individual process value with `--allow-env NAME`. The target-OS built-in is independent of process environment. A top-level `os` key from `--data` or `-D` is reserved and fails with `E_CONTEXT`.

The command is fail-fast for errors: CLI/context validation, local source parsing, depth-first include planning, static authority checks, value resolution, then depth-first rendering. Diagnostics and requested missing-entry warnings go to stderr. Successful stdout and file output receive no added newline.

`INPUT` is a path or `-` for stdin. Plain stdin needs no filesystem root. Relative includes from stdin require `--root-dir`; named-root includes require their matching `--root NAME=PATH`. Usage failures exit 2. Planning, rendering, authority, and I/O failures exit 1.
