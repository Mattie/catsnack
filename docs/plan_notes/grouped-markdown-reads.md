# Grouped Markdown reads with catsnack

**Proposed command**

```console
catsnack AGENTS.md docs/architecture.md -D agent_harness=codex -D agent_orchestrator=t3-code -D agent_model=openai/gpt-6.2-sol
```

List the documents in reading order and supply the usual options once. With one file, use today's invocation. The savings come from removing shell loops, repeated tool calls and repeated arguments. The documents still cost their rendered length to read.

## Evidence from agent sessions

A local sample of 80 recent Codex rollout files from November 20–26, 2026 contained 276 tool calls across 77 sessions matching a heuristic for catsnack Markdown reads. Of those calls, 237 contained an explicit harness define, 95 contained a PowerShell loop, and 218 mentioned at least two distinct Markdown basenames. These are overlapping counts of tool-call text. A single call can also contain searches, existence checks, raw reads, or several shell commands. The counts describe recurring patterns, not the number of safely batchable groups or a token benchmark.

Spot checks showed agents reading global and project instructions together with skills or design references. Some supplied their own path headings. Others probed for optional overrides first or read the exact source of a document separately. Two unrelated skills often share the basename `SKILL.md`.

## CLI contract

- Extend the default render command's positional argument to accept multiple explicit files. Existing single-input rendering (including stdin and atomic `-o`), `cat`, and `check` keep their existing contracts.
- Write the rendered bodies consecutively in argument order, including repeats. After each file except the last, catsnack adds one LF if its rendered text does not already end in LF. Existing LF and CRLF endings are preserved. For labeled stdout, pass `--label` to print each supplied path as a JSON-quoted header before its body.
- Render one entry at a time with the existing planner and renderer. Each entry gets its own plan, default include root and existing limits. Shared flags apply to every entry, including explicit roots, environment grants, target OS, syntax and context. Listing a sibling entry grants no additional include access. Read the shared JSON data and definitions once. No cross-document cache or combined source graph.
- Stream each document after it renders successfully. On the first error, report it through the existing diagnostic path, exit nonzero and stop. If a later entry fails to plan or render, stdout retains the previously emitted documents. The failing entry emits no bytes. This mirrors sequential reading and bounds memory to one render. Limits apply per rendered document.
- Reject mixed or repeated stdin and multi-input `-o` before reading anything. These combinations have no evidenced use in grouped instruction reads. Keep the current way to read a file named like a subcommand or flag, e.g. `./cat` or `-- -notes.md`.

## Skill guidance and delivery

### Session identity defaults

A harness or persistent shell can set three optional process variables once. Each supplies the corresponding lowercase, top-level string define for CLI renders and checks.

```powershell
$env:CATSNACK_AGENT_HARNESS = 'codex'
$env:CATSNACK_AGENT_ORCHESTRATOR = 't3-code'
$env:CATSNACK_AGENT_MODEL = 'openai/gpt-6.2-sol'
catsnack AGENTS.md docs/architecture.md
```

For each key, the last explicit `-D` wins, followed by an explicit key in `--data`, then the matching session variable. Missing or empty variables supply no default. Reuse the existing context size limit. The CLI reads only these fixed names for identity and passes ordinary top-level values to the renderer. A template's `env.NAME` still requires explicit data or an `--allow-env` grant, including for these names. Raw `cat` bypasses identity loading.

Set the variables in the process that launches the reads. Separate shell tool calls can start fresh processes, so setting a variable inside one such call does not configure the next. A harness that switches models must supply the current model to subsequent children. Where the launcher cannot supply the defaults, continue using explicit defines. In the implementation, update the environment contract in `docs/security.md` and cover precedence, absent defaults and independent `env.NAME` authorization with CLI tests.

In the existing reader skill, show the grouped command and tell agents to group known, relevant files that use the same settings. Use launcher-supplied identity defaults when configured, otherwise supply the calling agent's actual identity once per invocation. Keep optional-file discovery in the caller and follow instructions discovered during reading in a later call. The reader skill already covers expanded includes. Add a one-line pointer from the fluency skill for agents routed there directly and update its identity rule to allow the session defaults. Older binaries can render files individually with explicit defines.

Replace the paused `read` subcommand prototype when implementing. Reuse the ordinary render path. Keep the option surface, language, core APIs, Python bindings and dependencies as they are. No identity autodetection, saved profile, new skill, glob expansion or harness integration is needed for the observed loop.

Verify through the shipped CLI with one grouped-read Goal (two same-named entries in different directories, shared defines, local includes, exact line endings) and two nearby companion Goals (ordinary one-file byte fidelity and capability denial). Reuse existing tests for companions where possible. Add focused CLI checks for a late failure retaining the successful prefix and one table-driven check for the rejected argument combinations. Run the existing CLI contract tests and smoke-test the documented invocation with the repo binary.

<!-- 🐈{#raw} -->
