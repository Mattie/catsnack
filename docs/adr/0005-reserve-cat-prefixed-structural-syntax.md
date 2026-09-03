# Reserve cat-prefixed structural syntax

Catsnack reserves cat-prefixed brace directives for conditional sections, outer `?` and `!` sigils for include policy, and cat-prefixed C-style markers for comments; maximal prefix-run escaping applies to every form and marker removal never trims surrounding whitespace. We chose one visibly Catsnack-owned namespace over familiar unprefixed template delimiters so embedded Jinja, JSON, Markdown, and code remain inert while the evolving 0.1 grammar stays internally consistent.

## References

- [ADR 0001: Use one rare-prefix syntax profile](0001-use-one-rare-prefix-profile.md)
- [ADR 0004: Consider source-local Catspec versioning](0004-consider-source-local-catspec-versioning.md)
