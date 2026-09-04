# catsnack 0.1 test list

Story: render collision-heavy UTF-8 documents from explicit values, conditional source sections, comments, and recursive capability-rooted includes while ordinary braces stay inert.

## Goal set

- `G1_RENDER_TREE`: the native CLI renders a document tree with values, defaults, and includes byte-for-byte.
- `G2_COLLISION`: JSON, Jinja, doubled braces, Markdown code fences, and the inactive profile survive unchanged.
- `G3_AUTHORITY`: traversal, unapproved environment access, and in-place output fail without committed output or leaked values.
- `G4_PYTHON_PARITY`: the native Python binding runs the shared byte corpus and preserves structured diagnostics and render events.
- `G5_FILLING_AUTHORITY`: explicit values bypass lookup, recursive text is bounded, and transitive chat work is denied before source access unless granted.
- `G6_GIT_INSTALL`: the merged package installs from an exact GitHub commit and its command renders successfully from a fresh process `PATH`.
- `G7_LOCAL_TELEMETRY`: an opted-in native command records a full local start/finish lifecycle while retaining bounded text logs.
- `G8_CONDITIONAL_SOURCE`: the native CLI renders nested conditionals, frozen target-OS branches, include policies, and comments byte-for-byte.

G1 through G5, G7, and G8 are green on the development host. G6 is green for isolated
local and public-shaped Git installs; the real GitHub URL becomes the final
gate after `main` is pushed. Hosted CI repeats command-level installation on
Linux, macOS, and Windows. Chatsnack 0.8.1 is locally verified, and the Ubuntu
x64 leg in each wheel workflow installs that exact release and executes the
real-resolver contract. Other wheel legs exercise the optional-dependency skip.

## Raw documentation Goal set

- `G9_RAW_DOC`: frontmatter and literal examples survive a hidden footer with no body-driven authority requests.
- `G10_RAW_INCLUDE`: a normal parent includes a frozen raw child with exact literal spans and include provenance.
- `G11_RAW_CAT`: one file or stdin copies byte-for-byte, including BOM and invalid UTF-8.

The raw Steer suite covers exact edge grammar, both profiles, header precedence,
line endings, trailing whitespace, malformed/escaped/inactive declarations,
encoding and source/output limits, CLI usage and I/O diagnostics, and telemetry.
An arbitrary UTF-8 property protects header body identity. Shared base64 corpus
cases prove the same raw behavior through Rust and Python.

G9 through G11 are green on the development host, including copying inputs larger
than the streaming buffer. Migrated docs also pass exact-byte and hidden-footer smoke checks.

## Steer rules

- scanner handles Unicode/ASCII profiles, maximal prefix runs, nested delimiters, non-nesting comments, structural directives, and value opacity;
- expression environment exposes only strict JSON-like values plus `default`;
- conditional rendering uses MiniJinja truthiness, first-match selection, selected-path warnings, and typed provenance;
- target-OS defines are immutable, frozen into plans, host-defaulted on every CI platform, cross-renderable through every API, and free of caller-context byte accounting;
- include planning covers every conditional arm, is depth-first, cached, bounded, cycle-aware, and frozen before rendering;
- conditional limits guard both per-source AST construction and the expanded include graph;
- optional, standard, and required include policies vary only genuine missing-source behavior;
- capability roots authorize entry and include opens;
- CLI context precedence, diagnostics, stdout, checking, and output commit match the public contract.
- local telemetry covers normal parser and runtime exits, stays quiet when disabled or unavailable, preserves complete lines during rotation, and serializes concurrent writers;
- the library compiles without default features, while the binary requires the default `cli` feature;
- Python import is side-effect free, context freezing rejects host values, and the optional adapter imports Chatsnack only for unresolved static fillings;
- Chatsnack resolution reuses the main filling engine with fixed depth,
  expansion, and Chat-filling bounds, opaque inserted values, and content-free
  failure messages.

## Unit candidates

- delimiter state transitions;
- conditional stack transitions, arm/depth counters, and comment closer escaping;
- include-spec parsing and root selection;
- scalar formatting;
- checked counters and stable source locations.
- telemetry configuration, single-line escaping, lifecycle formatting, and whole-buffer rotation.

## Lasting properties and contracts

- inert BOM-free UTF-8 is byte-identical;
- inserted values are never reparsed;
- frozen plan plus context renders identically;
- output and every work counter stay within configured limits;
- supported-platform capability fixtures never return an outside-root canary.
- a Git installation pinned to one commit resolves only the checked-in locked dependency graph.
- command tests never consult or mutate the developer's real telemetry profile.
