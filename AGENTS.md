# Repository agent instructions

Follow the applicable user and global agent instructions.

## Product invariants

- Write the product name as `catsnack` in prose, including headings and sentence starts. Preserve
  language-conventional casing in PascalCase API types and uppercase environment variables.
- Ordinary braces, doubled braces, JSON, Jinja, GitHub expressions, and the inactive profile stay inert.
- One syntax profile applies to the entry and every include.
- Inserted values remain opaque; included files are parsed as source.
- Filesystem, environment, output, and future network/model authority stay explicit and separately testable.
- Planning freezes bytes and provenance before deterministic rendering.
- Snackplatter morsels remain a future sink over render events; do not introduce a morsel schema here.

## Concepts and decisions

Before changing domain or language semantics, review `CONCEPTS.md` and the applicable records in `docs/adr/`. Update them when shared terminology or a durable tradeoff changes.

## Documentation

Prefer ending our public-facing Markdown (README, changelog, ADRs, and explanatory docs/skills)
with `<!-- 🐈{#raw} -->` on its own final nonblank line. Most of these documents discuss
catsnack tags; raw mode lets examples show their actual spelling without escape doubling that
could confuse readers or agents. Retain doubled prefixes when demonstrating escaping itself.
Keep files that intentionally use active values, includes, or conditionals normally parsed.

## Testing

Start feature or bug work from one Goal and two nearby companion Goals. Drive meaningful rules with Steer tests and parser mechanics with Unit tests. Keep the shared base64 corpus language-neutral and assert exact bytes or stable diagnostic codes.

<!-- 🐈{#raw} -->
