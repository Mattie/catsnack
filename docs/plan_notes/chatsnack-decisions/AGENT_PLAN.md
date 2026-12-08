# catsnack decisions: accepted implementation plan

Updated 2026-10-04 after the syntax review, critical review, and scope corrections.
This replaces the earlier shared-call and preparation proposals.

## Execution model

- All unique literal `decision("…")` questions across entry Markdown, includes,
  and every conditional arm share one dynamic in-memory Sampler.
- Each `sampler.Name.question.field` selects its own sibling `Name.yml` or
  `Name.yaml`, keeps its authored Questions/data/settings, and evaluates
  independently. Repeated fields reuse that named Sample within the render.
- Different named assets are never combined with one another or with inline
  questions. Identical answer names remain under separate Sampler namespaces.
- Supply the latest request unchanged to all required evaluations as ordinary
  data/fillings. Token windowing and oversized-request handling are deferred
  to v1.1.
- Render once, after all required evaluations succeed. Fully supplied answers
  bypass their evaluation and asset lookup.

Automatic splitting and rollover remain deferred. There is no global one-call
restriction, public preparation API, cross-file composition, packing algorithm,
or custom chatsnack asset-reader framework.

## Authoring and interfaces

Both approved forms are retained:

```markdown
🐈{#if decision("Is the request regarding medical advice?")}
Apply our medical-advice instructions.
🐈{#endif}
🐈{#if sampler.RequestCheck.code_change.score >= 0.8}
Apply our code-change instructions.
🐈{#endif}
```

Native plans expose question IDs/source locations and every static reference
site with its physical Markdown owner. Native/Python rendering accepts
precomputed Boolean decisions. The optional Python adapter accepts `request=`,
`allow_sampler=False`, offline `decisions=`,
`sampler_bindings=`, and dynamic-only `decision_params=`. Existing `allow_chat`
independently controls nested Chat work.

Named results project `choice`, `score`, and `confidence`; inline decisions use
the typed yes/no Boolean view. Each named reference resolves beside its referring
Markdown, including inside includes. Ambiguous extensions and conflicting files
for one logical name fail before evaluation. Explicit bindings resolve conflicts.

The dynamic Sampler disables expansion so question wording and request text
remain literal. Named assets use normal `load()` / `ask_a(request=request)` and
normal Question/Text composition, with ordinary permission overrides as needed.

## Verification

Start with the dynamic-batching Goal and two companion Goals: named independence,
and failure/authority. Steer tests cover grammar, both profiles, opaque wording,
lookup/conflicts/bindings, partial and offline answers, unchanged Unicode requests,
limits, provenance, and lazy imports. Unit tests cover expression
call scanning. Rust and Python share base64 byte-exact cases. Exercise supported
chatsnack 0.9.2 with transport mocked, including separate roots/settings and
transitive Chat denial/authorization. No paid inference is needed.

## Verified contracts and deferred work

Normal chatsnack loading and `ask_a()` already provide the evaluation shape.
Ordinary denied Chat namespace fillings enforce separate permission through
Text and Question composition on chatsnack 0.9.2; no upstream authority change
is required for this path.

The v1 adapter passes the supplied request unchanged and requires no tokenizer.
Request-length failures report normal evaluation errors without rollover.
Exact tokenization, truncation, and oversized-request handling are deferred
to v1.1. The [upstream proposal](../../chatsnack-sampler-tokenizer-proposal.md)
is retained as deferred research and does not block this feature.

See [feature documentation](../../decisions.md) and
[ADR 0010](../../adr/0010-evaluate-inline-and-named-decisions-independently.md).
The earlier critical review is retained as historical review of the superseded
plan; it is not an implementation prerequisite list.

<!-- 🐈{#raw} -->
