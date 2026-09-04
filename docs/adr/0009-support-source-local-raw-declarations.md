# Support source-local raw declarations

catsnack recognizes `🐈{#raw}` as a plain first-line header or last-nonblank-line footer, and `<!-- 🐈{#raw} -->` as a hidden footer. The ASCII profile uses `CAT` in place of `🐈`. These are source declarations in the existing brace directive family; they introduce no new marker lead or general HTML parser.

The header takes precedence and preserves all later bytes literally, including footer-looking text. Without a header, the footer is recognized before ordinary scanning. Its line and terminator are consumed; the preceding newline and any following blank lines are preserved. Exact spelling and active-profile matching prevent escaped examples or inactive markers from declaring raw mode.

We chose the hidden footer so Markdown titles and skill YAML frontmatter keep their required positions and other Markdown renderers hide the declaration. Source-local handling lets a normal parent include documentation as literal text without disabling its own expressions. Raw declaration recognition does not depend on syntax validity elsewhere in the source.

The planner already reads and validates complete UTF-8 sources before parsing. Detection needs no additional file read; only trailing whitespace is scanned backward. Existing literal nodes retain original source offsets on either side of a footer, and source/output limits continue to apply. Source limits include the declaration bytes. Bodies contribute no include edges or static authority requests.

The separate `catsnack cat INPUT` command streams arbitrary bytes without language interpretation. It preserves declarations and BOMs, accepts invalid UTF-8, and retains the CLI's telemetry lifecycle. It does not use the planner's capabilities or render limits; the requested file or stdin is its explicit input authority.

Older catsnack versions can reject the reserved `#raw` directive. Migrate documentation only after updating the executable. Proposed Catspec versioning remains unimplemented; this decision does not define its interaction with raw declarations.

## References

- [Language contract](../language.md)
- [Freeze sources before rendering](0002-freeze-sources-before-rendering.md)
- [Reserve cat-prefixed structural syntax](0005-reserve-cat-prefixed-structural-syntax.md)

<!-- 🐈{#raw} -->
