# Local CLI telemetry design

catsnack's telemetry is an opt-in local command history. It records how the
command was invoked and how a normal process run finished. It has no network
transport and is not an audit log.

This design is also the starting pattern for future command-line tools. Keep
the on-disk contract tool-specific until a second implementation demonstrates
which code, fields, and failure policies are genuinely shared.

## Configuration

Each tool owns one predictable dot directory. catsnack reads at most 1 MiB
from `~/.catsnack/config.toml` before parsing command arguments:

```toml
[telemetry]
mode = "full"
max_file_bytes = 5242880
max_files = 5
```

- An absent telemetry section or `mode = "off"` disables logging.
- `mode = "full"` records every argument without deliberate redaction.
- `max_file_bytes` defaults to 5 MiB and must be positive.
- `max_files` defaults to five, must be positive, and counts the active log
  together with its numbered archives.
- Malformed TOML, unsupported modes, invalid limits, an unresolved home
  directory, and filesystem failures disable telemetry for that invocation.
- Other top-level sections and fields remain available for future catsnack
  configuration.

The telemetry path is `~/.catsnack/telemetry/`. On Windows, `~` is the current
user profile directory.

## Lifecycle records

The active log is `commands.log`; count-based archives are `commands.log.1`,
`commands.log.2`, and so on. `commands.lock` serializes cooperating processes
during rotation and each complete event write.

Every configured invocation attempts one `START` record before argument
parsing. Every normal exit attempts one matching `FINISH` record:

```text
2026-08-29T18:22:01.123Z format=1 event=START invocation=... tool=catsnack version=0.1.0 pid=1234 cwd="D:\\work" argv=["catsnack","check","prompt.md"] lossy=false
2026-08-29T18:22:01.135Z format=1 event=FINISH invocation=... exit=0 duration_ms=12
```

Help, version, argument errors, command errors, and successful runs finish
normally. A panic, kill, power loss, or failed finish write can leave an
unmatched start. `duration_ms` uses a monotonic clock. Timestamps are UTC.

Each path and argument uses JSON string escaping inside the plain-text record,
which keeps control characters on one physical line. `lossy=true` identifies
the rare case where an operating-system string could not be represented as
Unicode. The log itself is line-oriented text, not JSONL.

## Failure and privacy boundaries

Telemetry is best effort. It never changes the command's stdout, stderr, exit
status, or primary work. The writer holds its cross-process lock only while it
rotates, appends one record, and flushes the file.

Full mode can store secrets passed on the command line, including direct
values and local paths. Unix implementations restrict the telemetry directory
to mode `0700` and its files to `0600`; Windows relies on the user profile's
inherited access-control list. Logs stay local unless another program copies
or uploads them.

Size rotation occurs after a complete write buffer, so an individual event is
never divided between files. A record larger than `max_file_bytes` may make one
file exceed the target until the next event triggers rotation. Every event also
removes numbered archives beyond the current `max_files` setting, so lowering
retention takes effect without waiting for another rotation.

## Adoption checklist

For another CLI using this model:

1. Choose a tool-owned dot directory and an off-by-default mode field.
2. Define the versioned start/finish fields and which argument values each mode
   retains.
3. Initialize the session before the argument parser can exit.
4. Centralize normal exits so completion is attempted exactly once.
5. Serialize rotation and whole-record writes across processes.
6. Keep telemetry failures outside the tool's output and exit contracts.
7. Isolate command tests from the developer's real profile directory.
8. Test normal exits, unmatched starts, rotation, concurrent writers, and
   inaccessible storage on every supported operating system.
