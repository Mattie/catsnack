# Catsnack 0.1 language contract

## Profiles and prefix runs

The Unicode profile uses U+1F408 CAT (`🐈`). A variation selector is separate text. The ASCII profile uses exact uppercase `CAT`. Select one profile once with `--syntax unicode|ascii`; every include and named root inherits it.

An active prefix must immediately precede `{` or `<`. For a maximal prefix run followed by an opener, each pair emits one literal prefix. An odd final prefix activates the opener. An even run emits the opener literally and scanning resumes after it.

With `name=Mattie`:

```text
🐈{name}       -> Mattie
🐈🐈{name}     -> 🐈{name}
🐈🐈🐈{name}   -> 🐈Mattie
🐈🐈🐈🐈{name} -> 🐈🐈{name}
```

Emitted literal text is never rescanned. Later source remains active, so nested examples must double each prefix that needs to survive.

## Values

The value scanner balances `()`, `[]`, and `{}` outside single- and double-quoted strings. Newlines are allowed. The body is one MiniJinja 2.24 expression with:

- strict undefined behavior;
- one registered filter, `default`;
- an immutable JSON-like context;
- fuel and recursion limits;
- no globals, functions, methods, loaders, templates, time, randomness, environment access, or network access;
- no `+`, `*`, or `~` operator outside a string literal.

Supported results are strings, null, booleans, integers, and finite floats. Strings are emitted raw; null is `null`; booleans are lowercase; numbers use stable JSON spelling. Collections, iterables, bytes, undefined values, and host objects fail. Inserted strings remain opaque.

## Includes

`🐈<relative/path.md>` reads source relative to the including file inside the same capability root. `🐈<%SKILLDIR%/path.md>` switches to an explicitly registered named root. Root names match `[A-Z][A-Z0-9_]*` and never read process environment variables.

Include specs are static. Catsnack trims surrounding ASCII space and tab, uses `/` as the portable separator, and rejects empty paths, absolute paths, Windows drive prefixes, backslashes, NUL, and control characters. Capability-relative resolution decides whether `.` and `..` stay inside the root.

Planning reads and parses every canonical source identity once, detects active-stack cycles, and freezes source bytes before rendering. Repeated include sites can reuse a frozen source. Rendering walks the plan depth-first in source order.

## Encoding

Every source must be UTF-8. One BOM is accepted only at offset zero of each source and is removed. Output has no BOM. Literal CRLF, LF, and trailing newlines are preserved exactly. A BOM-free file without the active prefix is byte-identical after rendering.

## CLI precedence

`--data` supplies one typed JSON object. `-D KEY=VALUE` supplies top-level strings and wins over matching JSON keys. Explicit `env` context wins over allowed process environment. An allowed missing process value stays undefined so `default` can handle it.

The command is fail-fast: CLI/context validation, local source parsing, depth-first include planning, static authority checks, value resolution, then depth-first rendering. Diagnostics go to stderr. Successful stdout and file output receive no added newline.

`INPUT` is a path or `-` for stdin. Plain stdin needs no filesystem root. Relative includes from stdin require `--root-dir`; named-root includes require their matching `--root NAME=PATH`. Usage failures exit 2. Planning, rendering, authority, and I/O failures exit 1.
