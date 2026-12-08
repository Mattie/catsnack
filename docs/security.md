# catsnack 0.1 security model

Template source and include strings may be hostile. Callers choose direct values, context files, roots, environment allowlists, limits, and output paths. Owners of approved roots, the operating system, the executable, and reviewed dependencies are trusted.

## Filesystem

The CLI opens the entry and named roots once. The planner receives capability directory handles and relative paths. `cap-std` authorizes canonicalization and file opens beneath those handles. Absolute paths, parent escapes, and escaping links fail. The entry source follows the same rule as includes.

Each source identity is read once into the immutable plan. Rendering performs no source-file I/O. Existing output identities are compared against every source, including hard-link aliases. File output is written and flushed in the destination directory before the platform replace operation. A failed invocation leaves the previous destination intact.

Optional and required include modifiers change only the treatment of a source that is genuinely absent. They do not weaken path validation, capability roots, link containment, cycle detection, permissions, encoding, or child parsing. A required include in an unselected conditional arm still fails during planning.

## Raw sources and byte copying

Raw source declarations are recognized before ordinary syntax scanning. Their
bodies cannot request filesystem, environment, filling, or model authority;
source opens, UTF-8 validation, source limits, and output limits still apply.
The decision is local to that source, so a raw child does not disable parent
processing. Supplying render context still follows the normal context rules.

`catsnack cat INPUT` grants access to exactly the path the caller requests, or
stdin, without following language-level includes. It streams arbitrary bytes
without planner roots, decoding, or render limits. It accepts no render options
or output-file option; shell redirection is controlled by the caller and can
truncate a destination before catsnack starts. A copy failure may leave partial
stdout. The existing optional CLI telemetry lifecycle also applies to `cat`.

## Values and expressions

The context is one bounded JSON object. It cannot contain callables, host objects, cycles, non-string map keys, non-finite numbers, or the reserved top-level keys `os` and `__catsnack_decisions`. MiniJinja receives the plan's immutable three-boolean `os` object, private precomputed Boolean answers, `default`, strict undefined behavior, fuel, and recursion limits. Built-ins are added after caller-context size enforcement. Conditions use MiniJinja truthiness; condition expressions after the first match and values in unselected bodies are not evaluated.

Operators `+`, `*`, and `~` are denied outside string literals because they can amplify a bounded input into a much larger intermediate allocation. The output sink enforces its byte limit before appending each event.

## Local telemetry

The native command can read `~/.catsnack/config.toml` before parsing arguments.
Telemetry remains disabled unless `[telemetry] mode = "full"` is present.
When enabled, it records the executable argument vector, working directory,
process metadata, timestamps, duration, and normal exit code in rotating local
text logs. This includes secrets supplied directly on the command line.

Telemetry writes are best effort and cannot change command output or exit
status. Cooperating processes use an exclusive lock around rotation and each
complete event line. Unix telemetry directories use mode `0700` and files use
`0600`; Windows uses the user profile's inherited access-control list. The
feature has no network transport. See [the local telemetry design](local-cli-telemetry.md).

## Environment and network

The CLI accepts three launcher-supplied identity defaults: `CATSNACK_AGENT_HARNESS`, `CATSNACK_AGENT_ORCHESTRATOR`, and `CATSNACK_AGENT_MODEL`. Their nonempty values populate the matching top-level identity keys for renders and checks. For each key, an explicit `-D` overrides `--data`, which overrides the session default. Source text cannot select which defaults the CLI reads. The core renderer receives ordinary context values.

Access through `env.NAME` requires separate authority, including for the three identity names. `--allow-env NAME` copies only that name when present. Static `env.NAME` references without explicit context or a matching grant fail before evaluation and do not test whether the process contains the name. Dynamic indexing sees only the already composed `env` map. The CLI's separate telemetry setup can consult the process's standard home-directory setting to locate `.catsnack`.

The core, CLI, base Python module, and native extension have no network client
or model integration. `catsnack.chatsnack` imports Chatsnack only when an active
static filling reference lacks an explicit value. `text.*` resolution remains
local. An unresolved `chat.*` reference, including one reached transitively
through text, fails before source access unless that invocation sets
`allow_chat=True`. Allowed model results are frozen into the primitive context
before deterministic rendering begins.

The filling resolver reports dependency references and chains without prompt
or response content. Fixed invocation bounds allow 16 recursive filling levels,
256 filling expansions, and 16 chat fillings. Already-started authorized chat
calls can still incur cost if a sibling call later fails.

Conditional selection does not hide static authority. Planning discovers environment and filling references and reads includes from every arm before rendering. An unselected `chat.*` reference can therefore require `allow_chat=True` and incur authorized model work. Comments and raw source bodies are opaque and request no filesystem, environment, filling, or model authority.

Inline and named decisions follow the same all-arm discovery rule. The optional
adapter requires `allow_sampler=True` for unresolved Samplers, and separately
requires `allow_chat=True` for nested Chat work. An ordinary denied Chat filling
override propagates through named Question/Text composition. Default named YAML
lookup stays beside the referring Markdown and rejects escaping asset symlinks;
explicit bindings grant their selected paths. Fully supplied answers bypass
lookup and inference. Explicit context and answers are validated before model
work, and rendering starts only after every required evaluation succeeds.

Direct named `ask_a()` calls retain chatsnack's normal composition and retry
behavior; resolver-specific bounds above apply to the public filling resolver.
No global model-call cap or automatic rollover is imposed. The harness supplies
the latest request, which is passed unchanged. Tokenization, truncation, and
oversized-request handling are deferred to v1.1; a provider failure prevents
successful output.
See [decisions](decisions.md).

Target-OS selection changes rendered source, not planning authority. Every platform arm and its includes are still read and validated, and every static filling reference is still resolved. The three supported `os.*` references are handled by the frozen plan and require no external authority; unknown members remain undefined. A reserved-context collision is rejected before the optional Chatsnack adapter invokes filling resolution.

## Core limits

Conditional arm and depth limits protect two scopes with the same configured
boundary. Parsing enforces them within each source so an over-deep nested AST is
not constructed. Planning enforces them again across every eagerly expanded
include, where individually valid sources can exceed the invocation-wide arm
count or nesting depth.

| Limit | Default | Hard ceiling |
| --- | ---: | ---: |
| source bytes per file | 4 MiB | 64 MiB |
| total unique source bytes | 16 MiB | 256 MiB |
| include depth | 32 | 256 |
| include edges | 1,024 | 65,536 |
| named roots | 32 | 256 |
| value nodes | 4,096 | 65,536 |
| conditional arms | 4,096 | 65,536 |
| conditional depth across included expansion | 64 | 256 |
| expression bytes | 8 KiB | 1 MiB |
| expression fuel | 10,000 per evaluated expression | 10,000,000 |
| expression recursion | 64 | 256 |
| context JSON | 4 MiB | 64 MiB |
| expanded output | 32 MiB | 512 MiB |

Every limit must be positive, cannot exceed its compiled ceiling, and fails
before crossing its configured boundary.

<!-- 🐈{#raw} -->
