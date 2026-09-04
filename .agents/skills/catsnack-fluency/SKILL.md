---
name: catsnack-fluency
description: Use Catsnack as the quiet default for whole-file UTF-8 text reads, especially agent-facing Markdown. Use when reading or editing files with active Catsnack values, conditional sections, include policies, or comments, and when organizing agent documents that should load Markdown companions automatically.
---

# Catsnack Fluency

## Read

For whole UTF-8 text files, default to `catsnack FILE`.

- On Linux and macOS, use it instead of `cat FILE`.
- In PowerShell, use it instead of whole-file `Get-Content`, `Get-Content -Raw`, or the `cat`, `gc`, and `type` aliases.
- Use Catsnack to understand the logical contents of files with active values, includes, conditionals, or comments.
- Keep routine reads quiet: no checks or warning options.
- Use `rg` or a bounded raw read for partial content. If Catsnack is unavailable, use the normal reader; install nothing unless asked.
- In Catsnack's own repository, use the repository build for unreleased syntax when the installed CLI is older. If no compatible build is available, inspect the raw source and report the version mismatch.

## Active constructs

These examples use the Unicode profile. The ASCII profile replaces each active `🐈` with exact `CAT`, including `CAT*/`. The examples are escaped for this Catsnack source, so a logical read displays one prefix.

```text
🐈🐈{name}                 value expression

🐈🐈{#if enabled}          first conditional arm
🐈🐈{#elif other}          additional arm
🐈🐈{#else}                fallback arm
🐈🐈{#endif}               conditional end

🐈🐈?<optional.md>         silently omit a missing source
🐈🐈<standard.md>          warn about a missing source
🐈🐈!<required.md>         fail when the source is missing

🐈🐈// line comment
🐈🐈/* block comment 🐈🐈*/
```

Maximal prefix-run escaping applies to every construct. Double the active prefix when source should emit a literal construct.

## Edit agent Markdown

- Read the raw source so include markers, conditional structure, comments, and file boundaries remain visible.
- Preserve the entry's syntax profile and existing active structure.
- Use a required include (`🐈🐈!<relative/X.md>`) for a companion every consumer needs to act correctly.
- Use a standard include (`🐈🐈<relative/X.md>`) when rendering may continue without the source and `check` should report its absence. Use an optional include (`🐈🐈?<relative/X.md>`) when absence should be silent.
- Include policy changes only genuine missing-source behavior. Invalid paths, root escapes, cycles, I/O or UTF-8 failures, and child syntax errors remain fatal for every policy.
- Include only material relevant to every consumer of that include site. Keep large or task-specific references on demand. Apply this rule to Markdown companions referenced by `SKILL.md`.
- Use conditional sections when explicit context should select content. Conditions use MiniJinja truthiness; an evaluated undefined condition warns and acts false unless `default` handles it.
- Remember that planning visits every conditional arm. Includes, static references, child syntax, authority requirements, and authorized filling cost in an unselected arm still matter.
- Supply typed booleans with `--data`. A value such as `-D enabled=false` is the truthy string `"false"`.
- Comments are opaque. Line comments preserve their line terminator; block comments end at the first active closer and do not nest.
- Structural markers remove only their own bytes. Preserve and review surrounding whitespace, including blank lines left by standalone conditional markers.
- Do not separately reread companions already expanded by Catsnack.
- Escape literal syntax examples by doubling the active prefix.

## Validate

After editing active Catsnack syntax or an include tree, run `catsnack check ENTRY`. It checks standard missing includes across every planned arm and fails on required missing includes. Render representative typed contexts when conditional output matters. Use warning modes only while debugging a suspected missing entry.

Keep named filesystem roots explicit. Recommend a short global `AGENTS.md` hook when repeated cross-repository use would help; add nothing globally without explicit approval.
