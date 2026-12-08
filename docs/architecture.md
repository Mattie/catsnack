# catsnack 0.1 architecture

The native implementation is one Cargo package with a reusable `catsnack`
library target and a `catsnack` binary target. The default `cli` feature builds
the command; library-only consumers such as the Python extension disable it.
Within that package, authority, planning, and rendering remain separate.

1. The CLI optionally starts a best-effort local telemetry session before argument parsing.
2. The CLI validates options, selects a target OS, opens entry and named directory capabilities, and composes one bounded JSON context.
3. The planner reads each canonical source identity once, removes lexical comments, builds structural conditional nodes, resolves includes beneath capabilities from every arm, detects cycles, gathers all static references, and freezes the graph with the selected target OS.
4. The renderer registers the plan's fixed `os` booleans, evaluates conditions and scalar values against that immutable graph and context, selects the first truthy conditional arm, performs no source-file I/O, and appends each event only after checking the output bound.
5. The CLI commits successful output to stdout or replaces a destination through a same-directory temporary file, then records the normal process exit when telemetry is active.

Local telemetry is confined to the binary target and its optional `cli`
dependencies. It reads `~/.catsnack/config.toml`, writes versioned command
lifecycle lines beneath `~/.catsnack/telemetry/`, and cannot change command
output or status when configuration or logging fails. The library and Python
extension do not initialize it. See [the reusable local CLI telemetry design](local-cli-telemetry.md).

The Python extension exposes the same immutable `Plan`, its ordered static
references, rendering, diagnostics, and provenance events. Its wrapper freezes
only portable JSON-like values and rejects cycles, non-string keys, non-finite
numbers, out-of-range integers, and host objects before crossing the native
boundary.

`catsnack.chatsnack` is a thin optional adapter. It plans first, sends unresolved
static `text.Name` and `chat.Name` references from every conditional arm to
Chatsnack's public resolver, merges the returned primitive namespaces without
overriding explicit values, and renders once. Imports are lazy and the adapter
never reaches Chatsnack's private prompt-building methods. Chatsnack resolves
each requested name through the same formatter and filling callbacks used by
its normal Chat API.

The scanner and conditional structure are catsnack-owned. MiniJinja is confined to expression parsing and evaluation inside active value and condition nodes. Its built-in data is the fixed `os` object and private precomputed Boolean decisions. It cannot see includes, files, process environment, clocks, randomness, loaders, templates, or network APIs.

Literal decision calls are discovered and lowered to private Boolean lookups
while preserving authored expression text for provenance. Plans expose question
IDs and every static reference site, including its physical Markdown owner.
Native rendering requires precomputed answers. The optional adapter evaluates
one dynamic Sampler and each distinct named sibling YAML independently with
the same supplied request, then renders once. Named assets keep normal
chatsnack loading, composition, and execution settings; no private preparation
hooks are used. See [decisions](decisions.md).

## Determinism boundary

Raw source declarations are detected at the parser boundary after UTF-8 and
source-size validation, before scanning any body markers. A first-line header
takes precedence over a footer on the last nonblank line. Preserved body ranges
become existing literal nodes at their original offsets; no new event type or
mode-bearing plan node is needed. A raw source contributes no references or
include edges. Included raw sources retain the parent's include provenance.

The `cat` subcommand has its own argument and dispatch path. It opens the one
explicit input (or stdin) and streams it through a 64 KiB buffer to stdout,
without decoding or building a plan. Read and write failures remain distinct,
and normal telemetry start/finish handling still surrounds dispatch.

A frozen plan plus the same JSON context and limits has the same ordered result. Source bytes, syntax profile, target OS, named-root resolutions, and expression-engine version are fixed before rendering. Inserted values remain opaque. Errors are fail-fast and use stable diagnostic codes.

## Provenance-aware output path

The core and Python `Rendered` value return flattened text and an ordered `RenderEvent` stream. Events carry node and parent IDs, event kind, source identity, byte span, request/resolution where applicable, and emitted text. Include events expose optional, standard, or required policy. A zero-text conditional event records `if`, zero-based `elif`, `else`, or no selection before the selected child events; its request is the selected condition expression when one exists. Comments and unselected-arm nodes emit no events. That boundary lets a future output sink preserve expansion provenance or emit separate Snackplatter items without reparsing flattened output.

The 0.1 CLI emits only flattened text. catsnack does not define a Snackplatter morsel schema, grouping policy, or publication protocol in this release.

## Trust boundary

Template text and include requests may be hostile. Direct values, JSON context files, roots, environment grants, limit overrides, and output destinations are caller-controlled authority. The operating system, the executable, approved root owners, and reviewed locked dependencies are trusted. See [the security model](security.md) for enforcement details.

<!-- 🐈{#raw} -->
