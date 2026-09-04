# Catspec versioning design notes

These notes preserve an option under consideration. catsnack has not adopted a Catspec version declaration, a default-version policy, or mixed-version include behavior. `Catspec` is provisional language for a versioned source grammar and its rendering semantics; it is separate from the catsnack package version.

## Candidate purpose and surface

An optional declaration at the start of a source could pin that source when a document needs portable language semantics. Ordinary README files and prompt fragments could omit it and use the invoking catsnack release's default. One candidate spelling uses the structural directive family, illustrated in the ASCII profile as `CAT{#catspec 1}`; the spelling remains part of the open design.

A source declaration alone would not provide archival reproducibility. Reproducing historical behavior may also require pinning the catsnack implementation, inputs, and invocation settings. A future implementation could reject a Catspec version it no longer supports rather than silently interpreting it as another version.

## Candidate version islands across includes

Catspec versions could be source-local while the active Unicode or ASCII syntax profile remains invocation-wide. A source's effective version would be selected in this order:

1. its own declaration, when present;
2. the including source's effective version; or
3. the invocation's default, for an unpinned entry source.

Under this model, a pinned included source begins a version island. Its unpinned descendants inherit that version, and a descendant with another explicit declaration begins another island. This would let a current document reuse a pinned older source without translating it first.

The including source's version would govern the include site, including include syntax and missing-source policy. The included source's version would govern parsing and rendering inside the included source. Filesystem authority, path containment, encoding checks, resource limits, and security fixes would remain current invocation-wide rules rather than version-pinned behavior.

## Planning and provenance consequences

Version islands appear compatible with deterministic planning if a plan freezes each source's bytes, effective Catspec version, include edges, and provenance before rendering. They would still require changes to the current planning model:

- A canonical source reached under two effective versions may need two parsed forms. Source bytes can remain frozen once, while parsed-source identity becomes the pair of canonical source identity and Catspec version.
- Include-cycle detection should continue to use canonical source identity so changing versions cannot evade a cycle check.
- Parsers for supported Catspec versions should lower into a common planned representation or preserve version-specific semantics on planned nodes.
- Diagnostics, static references, and render provenance should identify the effective Catspec version when it affects interpretation.
- Declarations and version mismatches in conditionally rendered branches would still be discovered during eager planning.

## Questions to resolve before acceptance

- Does an absent declaration use the invoking release's default, a permanently frozen baseline, or another compatibility rule?
- Which behavior belongs to Catspec: marker grammar only, or expression and rendering semantics as well?
- How long must a catsnack implementation retain older Catspec parsers, and how are unsupported pins reported?
- May one canonical source be parsed under multiple Catspec versions in one plan, or should that produce a version-collision error?
- How do file declarations interact with CLI and library API selections?
- What stable preamble grammar can locate a declaration before selecting a versioned parser?
- Do the reuse and migration benefits justify the added parser, cache, diagnostic, and test matrix?

No implementation or compatibility promise should rely on this note until an ADR accepting a concrete design replaces or updates the proposal.

<!-- 🐈{#raw} -->
