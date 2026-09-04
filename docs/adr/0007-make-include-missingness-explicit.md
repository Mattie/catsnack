# Make include missingness explicit at the call site

catsnack uses `?<…>`, `<…>`, and `!<…>` after the active prefix to mark optional, standard, and required includes; only a genuine missing source changes behavior, while path, authority, I/O, encoding, cycle, and child-syntax failures remain fatal for all three. We chose outer policy sigils over paired delimiter variants so the path grammar and closing `>` stay common and the forms do not resemble `<? … ?>` processing instructions.

## References

- [ADR 0002: Freeze sources before rendering](0002-freeze-sources-before-rendering.md)
