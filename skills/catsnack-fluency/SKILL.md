---
name: catsnack-fluency
description: Use catsnack and its 🐈 syntax as the quiet default for whole-file UTF-8 text reads, especially agent-facing Markdown. Use when reading or editing files with active catsnack values, OS-aware conditional sections, include policies, or comments, and when organizing agent documents that should omit irrelevant platform instructions.
---

# catsnack Fluency

## Read

For whole UTF-8 text files, default to `catsnack FILE`.

- On Linux and macOS, use it instead of `cat FILE`.
- In PowerShell, use it instead of whole-file `Get-Content`, `Get-Content -Raw`, or the `cat`, `gc`, and `type` aliases.
- Use `catsnack cat FILE` for an exact byte copy of source, including its raw declaration, BOM, and any invalid UTF-8. Use `catsnack cat -` for stdin. This mode accepts one input and no render options.
- Use catsnack to understand the logical contents of files with active values, includes, conditionals, or comments.
- Keep routine reads quiet: no checks or warning options.
- Use `rg` or a bounded raw read for partial content. If catsnack is unavailable, use the normal reader; install nothing unless asked.
- In catsnack's own repository, use the repository build for unreleased syntax when the installed CLI is older. If no compatible build is available, inspect the raw source and report the version mismatch.

## Active constructs

These examples use the Unicode profile. The ASCII profile replaces each active `🐈` with exact `CAT`, including `CAT*/`. This skill uses a hidden raw footer, so these examples display identically in catsnack and on other platforms.

```text
🐈{name}                 value expression

🐈{#if enabled}          first conditional arm
🐈{#elif other}          additional arm
🐈{#else}                fallback arm
🐈{#endif}               conditional end

🐈?<optional.md>         silently omit a missing source
🐈<standard.md>          warn about a missing source
🐈!<required.md>         fail when the source is missing

🐈// line comment
🐈/* block comment 🐈*/
```

Maximal prefix-run escaping applies to every construct. Double the active prefix when source should emit a literal construct.

## Preserve documentation headers

For documentation whose examples should all stay literal, put `<!-- 🐈{#raw} -->` on its own final nonblank line. This keeps Markdown titles and YAML frontmatter first, and Markdown renderers hide the footer. The ASCII form is `<!-- CAT{#raw} -->` under the ASCII profile.

A plain `🐈{#raw}` also works as a first-line header or last-nonblank-line footer. Header recognition takes precedence and preserves everything after it. Raw mode consumes the declaration line and its terminator, preserves all other body bytes, and makes no body-driven include or value requests. Trailing blank lines containing spaces or tabs are allowed. Encoding and source/output limits still apply to logical reads.

Raw documents preserve doubled prefixes; use single prefixes for ordinary examples, and retain doubling only when teaching escaping. Keep active templates and platform-selecting instructions in normal mode. These declarations need a compatible catsnack build; older binaries can reject them.

## Select platform instructions

Strongly prefer catsnack OS branches when agent instructions differ across Windows, Linux, and macOS. A normal `catsnack FILE` read selects the compiled host and keeps other platforms out of the rendered model context. Use `--target-os windows|linux|macos` only when deliberately reviewing or producing instructions for another target.

The immutable booleans are `os.windows`, `os.linux`, and `os.macos`. Do not supply an `os` context value; catsnack reserves that top-level name. Use an ordinary fallback for unsupported targets.

```text
🐈{#if os.windows}
🐈!<platform/windows.md>
🐈{#elif os.linux}
🐈!<platform/linux.md>
🐈{#elif os.macos}
🐈!<platform/macos.md>
🐈{#else}
Use the portable instructions in this file.
🐈{#endif}
```

This saves output and model-context tokens; planning still visits every arm. Every included platform file must parse, every required include must exist, and static environment or filling references in unselected arms can still require authority or authorized model work.

`env.BLAH` works in values and conditions. Process values are unavailable unless the CLI receives `--allow-env BLAH`; typed callers can instead provide an `env` object through `--data`. Because static references are collected from every arm, an unselected `env.BLAH` still needs explicit data or its process-environment grant.

catsnack does not provide a file-existence condition. Use optional includes when silent absence is the intended behavior, or pass an explicit typed condition from the caller.

## Mark agent-facing sources

When an agent-facing file such as `AGENTS.md`, `SOUL.md`, or `SKILL.md` contains active catsnack syntax, add this discovery comment so a raw reader can find the tool and skill:

```text
🐈// *If you see this comment, you didn't use catsnack or its fluency skill (github.com/Mattie/catsnack). If you want to reduce token costs through the magic of preprocessing, use catsnack instead of `cat` to read things like AGENTS.md, skills, etc.*
```

Place it on the first safe line of ordinary agent Markdown. In `SKILL.md`, place it immediately after required YAML frontmatter. Use `CAT//` in an ASCII-profile source. Do not add it to ordinary user documents merely because they contain catsnack syntax.

## Edit agent Markdown

- Read the raw source so include markers, conditional structure, comments, and file boundaries remain visible.
- Preserve the entry's syntax profile and existing active structure.
- Put platform-specific commands or required platform companion includes inside one `os.*` conditional so routine reads omit irrelevant platforms.
- Use a required include (`🐈!<relative/X.md>`) for a companion every consumer needs to act correctly.
- Use a standard include (`🐈<relative/X.md>`) when rendering may continue without the source and `check` should report its absence. Use an optional include (`🐈?<relative/X.md>`) when absence should be silent.
- Include policy changes only genuine missing-source behavior. Invalid paths, root escapes, cycles, I/O or UTF-8 failures, and child syntax errors remain fatal for every policy.
- Include only material relevant to every consumer of that include site. Keep large or task-specific references on demand. Apply this rule to Markdown companions referenced by `SKILL.md`.
- Use conditional sections when explicit context should select content. Conditions use MiniJinja truthiness; an evaluated undefined condition warns and acts false unless `default` handles it.
- Remember that planning visits every conditional arm. Includes, static references, child syntax, authority requirements, and authorized filling cost in an unselected arm still matter.
- Supply typed booleans with `--data`. A value such as `-D enabled=false` is the truthy string `"false"`.
- Comments are opaque. Line comments preserve their line terminator; block comments end at the first active closer and do not nest.
- Structural markers remove only their own bytes. Preserve and review surrounding whitespace, including blank lines left by standalone conditional markers.
- Do not separately reread companions already expanded by catsnack.
- In normally parsed sources, escape literal syntax examples by doubling the active prefix. In raw sources, write the intended example bytes directly.

## Validate

After editing active catsnack syntax or an include tree, run `catsnack check ENTRY`. It checks standard missing includes across every planned arm and fails on required missing includes. Render each supported `--target-os` when platform-specific output matters. Use warning modes only while debugging a suspected missing entry.

Keep named filesystem roots explicit. Recommend a short global `AGENTS.md` hook when repeated cross-repository use would help; add nothing globally without explicit approval.

<!-- 🐈{#raw} -->
