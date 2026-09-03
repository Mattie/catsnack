# Catsnack 0.1 security model

Template source and include strings may be hostile. Callers choose direct values, context files, roots, environment allowlists, limits, and output paths. Owners of approved roots, the operating system, the executable, and reviewed dependencies are trusted.

## Filesystem

The CLI opens the entry and named roots once. The planner receives capability directory handles and relative paths. `cap-std` authorizes canonicalization and file opens beneath those handles. Absolute paths, parent escapes, and escaping links fail. The entry source follows the same rule as includes.

Each source identity is read once into the immutable plan. Rendering performs no source-file I/O. Existing output identities are compared against every source, including hard-link aliases. File output is written and flushed in the destination directory before the platform replace operation. A failed invocation leaves the previous destination intact.

## Values and expressions

The context is one bounded JSON object. It cannot contain callables, host objects, cycles, non-string map keys, or non-finite numbers. MiniJinja starts from an empty environment and receives only `default`, strict undefined behavior, fuel, and recursion limits.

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

The rendering context reads no process environment by default. `--allow-env NAME` copies only that name when present. Static `env.NAME` references without explicit context or a matching grant fail before evaluation and do not test whether the process contains the name. Dynamic indexing sees only the already composed `env` map. The CLI's separate telemetry setup can consult the process's standard home-directory setting to locate `.catsnack`.

The core, CLI, base Python module, and native extension have no network client
or model integration. `catsnack.chatsnack` imports Chatsnack only when an active
static filling reference lacks an explicit value. `text.*` resolution remains
local. An unresolved `chat.*` reference, including one reached transitively
through text, fails before source access unless that invocation sets
`allow_chat=True`. Allowed model results are frozen into the primitive context
before deterministic rendering begins.

The filling resolver reports dependency references and chains without prompt
or response content. Its defaults are 16 recursion levels, 256 filling nodes,
16 chat calls, and four concurrent chat calls. The corresponding hard ceilings
are 64, 4,096, 256, and 32. Already-started authorized chat calls can still
incur cost if a sibling call later fails.

## Core limits

| Limit | Default | Hard ceiling |
| --- | ---: | ---: |
| source bytes per file | 4 MiB | 64 MiB |
| total unique source bytes | 16 MiB | 256 MiB |
| include depth | 32 | 256 |
| include edges | 1,024 | 65,536 |
| named roots | 32 | 256 |
| value nodes | 4,096 | 65,536 |
| expression bytes | 8 KiB | 1 MiB |
| expression fuel | 10,000 per value | 10,000,000 |
| expression recursion | 64 | 256 |
| context JSON | 4 MiB | 64 MiB |
| expanded output | 32 MiB | 512 MiB |

Every limit must be positive, cannot exceed its compiled ceiling, and fails
before crossing its configured boundary.
