# Catsnack 0.1 architecture

The native implementation separates authority, planning, and rendering.

1. The CLI validates options, opens entry and named directory capabilities, and composes one bounded JSON context.
2. The planner reads each canonical source identity once, parses active Catsnack syntax, resolves includes beneath capabilities, detects cycles, gathers static references, and freezes the graph.
3. The renderer evaluates scalar expressions against that immutable graph and context. It performs no source-file I/O and appends each event only after checking the output bound.
4. The CLI commits successful output to stdout or replaces a destination through a same-directory temporary file.

The scanner is Catsnack-owned. MiniJinja is confined to expression parsing and evaluation inside active value nodes. It starts from an empty environment and cannot see includes, files, process environment, clocks, randomness, loaders, templates, or network APIs.

## Determinism boundary

A frozen plan plus the same JSON context and limits has the same ordered result. Source bytes, syntax profile, named-root resolutions, and expression-engine version are fixed before rendering. Inserted values remain opaque. Errors are fail-fast and use stable diagnostic codes.

## Provenance-aware output path

The core currently returns flattened text and an ordered `RenderEvent` stream. Events carry node and parent IDs, event kind, source identity, byte span, include request/resolution where applicable, and emitted text. That boundary lets a future output sink preserve expansion provenance or emit separate Snackplatter items without reparsing flattened output.

The 0.1 CLI emits only flattened text. Catsnack does not define a Snackplatter morsel schema, grouping policy, or publication protocol in this release.

## Trust boundary

Template text and include requests may be hostile. Direct values, JSON context files, roots, environment grants, limit overrides, and output destinations are caller-controlled authority. The operating system, the executable, approved root owners, and reviewed locked dependencies are trusted. See [the security model](security.md) for enforcement details.

