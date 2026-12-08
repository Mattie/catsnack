# Evaluate inline and named decisions independently

catsnack discovers literal `decision("…")` questions from every planned arm,
deduplicates their exact strings, and assigns plan-local IDs. Native rendering
requires typed precomputed Boolean answers and performs no inference. Private
answer lookups replace calls during planning, while authored expressions remain
in provenance events.

The optional Python adapter evaluates unresolved inline questions with one
dynamic in-memory Sampler. Each named `sampler.Name.question.field` reference
selects its own sibling YAML asset, retaining normal chatsnack composition and
execution settings. Results are reused within a render and remain under
separate namespaces. Conflicting file resolutions require distinct names or
an explicit binding. Fully supplied answers bypass their evaluation.

The caller supplies the latest request. The adapter passes that string unchanged
to the dynamic Sampler and as an ordinary filling to each named Sampler. Sampler
and nested Chat authority are explicit. Request tokenization, automatic truncation,
and handling oversized requests are deferred to v1.1. Automatic splitting and
rollover remain deferred; a failed evaluation prevents successful rendering.
This avoids global call limits, cross-file question composition, and public
preparation APIs.

See [decisions](../decisions.md). The earlier
[tokenizer proposal](../chatsnack-sampler-tokenizer-proposal.md) is deferred
research, not an integration requirement.

<!-- 🐈{#raw} -->
