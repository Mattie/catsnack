# Catsnack 0.1 security model

Template source and include strings may be hostile. Callers choose direct values, context files, roots, environment allowlists, limits, and output paths. Owners of approved roots, the operating system, the executable, and reviewed dependencies are trusted.

## Filesystem

The CLI opens the entry and named roots once. The planner receives capability directory handles and relative paths. `cap-std` authorizes canonicalization and file opens beneath those handles. Absolute paths, parent escapes, and escaping links fail. The entry source follows the same rule as includes.

Each source identity is read once into the immutable plan. Rendering performs no source-file I/O. Existing output identities are compared against every source, including hard-link aliases. File output is written and flushed in the destination directory before the platform replace operation. A failed invocation leaves the previous destination intact.

## Values and expressions

The context is one bounded JSON object. It cannot contain callables, host objects, cycles, non-string map keys, or non-finite numbers. MiniJinja starts from an empty environment and receives only `default`, strict undefined behavior, fuel, and recursion limits.

Operators `+`, `*`, and `~` are denied outside string literals because they can amplify a bounded input into a much larger intermediate allocation. The output sink enforces its byte limit before appending each event.

## Environment and network

The native command reads no process environment by default. `--allow-env NAME` copies only that name when present. Static `env.NAME` references without explicit context or a matching grant fail before evaluation and do not test whether the process contains the name. Dynamic indexing sees only the already composed `env` map.

The core and CLI have no network client or model integration. Any future Chatsnack adapter must finish explicitly authorized remote filling resolution before invoking the deterministic core.

## Default limits

| Limit | Default |
| --- | ---: |
| source bytes per file | 4 MiB |
| total unique source bytes | 16 MiB |
| include depth | 32 |
| include edges | 1,024 |
| named roots | 32 |
| value nodes | 4,096 |
| expression bytes | 8 KiB |
| expression fuel | 10,000 per value |
| context JSON | 4 MiB |
| expanded output | 32 MiB |

Every counter uses checked arithmetic and fails before crossing its configured boundary.

