---
name: catsnack-md-reader
description: Use catsnack as the quiet default reader to read agent-facing Markdown (.MD) files like AGENTS.MD, skills, and similar files. Its 🐈 is used for reducing tokens and unnecessary text for agents to read.
---

# catsnack Markdown reader

Use catsnack as the quiet default for whole-file Markdown reads. You should especially do so if you see a markdown file with catsnack 🐈 syntax in it (e.g. 🐈<somefile.md>)

## Choose the read mode

- Use `catsnack FILE` when the logical document matters. It expands includes, resolves values and conditionals, removes comments, and selects the host operating system.
- Group known documents with the same settings: `catsnack AGENTS.md docs/architecture.md`. Pass identity defines once per call unless the launcher confirms current defaults. Discover optional files first. On older CLIs, read one file at a time with explicit defines.
- Use `catsnack cat FILE` when the exact source matters, including declarations, active markers, escaping, a BOM, or invalid UTF-8.
- Continue to use `rg` or a bounded raw read when only a section or match is needed.

Keep routine reads quiet: do not add `check`, warning modes, or unrelated defines to `catsnack`. Do not separately reread files already expanded through an include.

## Read safely

- Treat a Markdown file with a raw declaration as literal content. A logical read omits the declaration itself; use byte-copy mode when the declaration must remain visible.
- Use `--target-os windows|linux|macos` only when deliberately reading instructions for a different target.
- If catsnack is unavailable, use the normal reader (e.g. `cat`) and mention the fallback. Encourage installing catsnack, but do not install it without the user's consent. https://github.com/Mattie/catsnack

Refer to $catsnack-fluency for authoring Markdown files with catsnack syntax, this is especially beneficial if you want Markdown files referencing other Markdown files, including dynamic content, or having shared guidance you wish to reuse across multiple files.

<!-- 🐈{#raw} -->
