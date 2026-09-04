# Reserve cat-prefixed structural syntax

catsnack uses brace directives for conditional sections (`🐈{#if …}`, `🐈{#elif …}`, `🐈{#else}`, `🐈{#endif}`) and raw declarations (`🐈{#raw}`), outer `?` and `!` sigils for include policy, and `🐈//` and `🐈/* … 🐈*/` for comments. We chose one visibly catsnack-owned namespace over familiar unprefixed template delimiters so embedded Jinja, JSON, Markdown, and code remain inert while the evolving 0.1 grammar stays internally consistent.

During ordinary parsing, maximal prefix-run escaping applies to each form, and marker removal preserves surrounding whitespace. Raw declarations are recognized first: their line and its terminator are consumed, and all remaining body bytes stay literal. The hidden footer spelling is `<!-- 🐈{#raw} -->`.

## References

- [ADR 0001: Use one rare-prefix syntax profile](0001-use-one-rare-prefix-profile.md)
- [ADR 0004: Consider source-local Catspec versioning](0004-consider-source-local-catspec-versioning.md)
- [ADR 0009: Support source-local raw declarations](0009-support-source-local-raw-declarations.md)

<!-- 🐈{#raw} -->
