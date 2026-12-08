# Critical review: Jev decision plan

Historical review of the earlier plan. The accepted
[implementation plan](AGENT_PLAN.md) supersedes its shared-call, preparation,
and rollover assumptions. Retained for the reasoning behind those corrections.

Date: 2026-10-03
Depth: deep, with an independent subagent review and targeted source verification
Artifact: [AGENT_PLAN.md](AGENT_PLAN.md)
Syntax approval: Mattie approved the SAVED and INLINE authoring syntax for now.

## Intended use and verdict

This is an implementation plan for request-sensitive Markdown instructions.
Success means native chatsnack YAML lives beside its referring Markdown, inline
questions use the approved `decision("…")` spelling, every question sees the
same bounded latest request, and normal operation makes one Jev evaluation with
at most two when questions need splitting. Source and asset authority remain
explicit, and rendering stays deterministic after inference.

The approved syntax can remain. The next justified work is a focused public-API
and token-counting contract spike. Before committing to the full build, tighten
the preparation API, the two-batch packing contract, and protected output inputs.
No implementation defects are claimed here: the findings concern the plan and
the currently available integration APIs.

## Weakest Parts

### CR-1 — P1: the public preparation prerequisite is underspecified

**Classification:** verified integration gap; build prerequisite.

The batch preparation proposed in the draft under review requires fully
resolved typed Questions and effective settings before deduplication, budgeting,
and evaluation through `ask_a(..., expand=False)`. chatsnack 0.9.2's public
`compile_a()` returns only the compiled provider request. The resolved Questions
and parameters are returned by private `_prepare()`, which the plan correctly
prohibits catsnack from calling. [0.9.2 Sampler source, lines 163–171 and 240](https://github.com/Mattie/chatsnack/blob/5e7d27b87cc369686680264fbbadc89f19e11f57/chatsnack/sampler/__init__.py#L163)

This affects more than asset loading. Compiled Score criteria contain the level
descriptions; response decoding still needs the authored level names. Rebuilding
Questions from that payload can lose result semantics. A live field inside an
embedded Question also needs public, bounded resolution before the final
literal evaluation. [0.9.2 Question compilation and decoding](https://github.com/Mattie/chatsnack/blob/5e7d27b87cc369686680264fbbadc89f19e11f57/chatsnack/sampler/models.py#L97)

**Smallest tightening:** require the first spike to demonstrate a public
preparation operation, or equivalent supported public composition, that returns
resolved typed Questions, the compiled request, and effective parameters. It
must operate over the frozen asset catalog with model work denied. If a new
chatsnack API is required, the minimum dependency and CI pin must use the release
containing it. The unconditional 0.9.2 pin in the delivery section cannot promise
an API added later. Embedded literal Questions may still use 0.9.2, but that is
not evidence for the complete frozen-composition contract.

**Acceptance check:** prepare an embedded Question with a local Text filling,
a saved Question reference, and a Score with named levels; change the original
files after preparation; then evaluate the frozen Questions with a fake
transport. Confirm preserved names, settings, zero preparation inference, and
no asset reads during evaluation.

### CR-2 — P2: stable-order packing can falsely reject a two-batch input

**Classification:** demonstrated algorithm ambiguity.

The plan says to pack questions in stable order into two batches and reject a
request needing a third, but does not specify reassignment after a greedy
partition fails. Greedy failure does not establish that three calls are needed.

Here is a concrete budget example, before provider overhead:

| Quantity | Tokens, in thousands |
| --- | ---: |
| Shared state | 20 |
| Request limit | 64 |
| Question capacity per batch | 44 |
| Question costs in authored order | 11, 11, 11, 10, 11, 11, 11, 10, 2 |
| Greedy batch totals | 43, 43, 2 |
| Valid two-batch totals | 44, 44 |

The valid partition is four 11k questions in one batch and two 11k questions,
two 10k questions, and the 2k question in the other. Every question also fits
the 32k state-plus-question limit. Jev's two separate limits were rechecked
against the current [model documentation](https://docs.typesafe.ai/models).
The counterexample was independently checked with a small packing calculation.
Use a fake budget policy in the test so it does not depend on actual tokenizer
overhead or a live service.

**Smallest tightening:** specify deterministic reassignment after greedy
failure, preserving authored order within each chosen batch. An additive integer
token-cost model permits a bounded subset-sum split; verify that composition
rule in the counter spike. For a bounded work budget, a search timeout or
heuristic failure must report an inability to
find a packing, not claim proven infeasibility. State whether complete packing
is guaranteed. Question execution is independent, so batch assignment may
change without changing the authored result order.

**Acceptance check:** the sequence above must produce exactly two evaluations
with identical state. Also test a provably impossible split and a bounded-search
failure as different diagnostics.

### CR-3 — P2: output protection omits the newly introduced input files

**Classification:** verified omission in the command contract.

The plan requires atomic output, but does not require the companion command to
protect its Sampler, Question, Text, request, and context files against output
replacement. The current native guard receives only `plan.source_paths()`,
which tracks Markdown sources. See the [output guard at the time of review](https://github.com/Mattie/catsnack/blob/936893d963256afaeec8dbf5d016f7554c5bb847/crates/catsnack/src/main.rs#L381)
and [source-path collection](https://github.com/Mattie/catsnack/blob/936893d963256afaeec8dbf5d016f7554c5bb847/crates/catsnack/src/plan.rs#L726).

Atomic replacement can therefore overwrite `RequestCheck.yml` or a request
file if the new command reuses only the Markdown identity set. Successful
rendering would destroy a definition or the evidence used to produce it.

**Smallest tightening:** build one protected-input identity set from the
Markdown plan, frozen auxiliary catalog, request file, and any context file.
Compare the destination against the entire set before inference, preserving
the existing symlink/hard-link alias behavior. Failed collision checks should
make zero model calls and leave all inputs intact.

**Acceptance check:** direct destination matches, symlink aliases, and hard-link
aliases of each input category are rejected before inference and writing.

## Assumptions That May Fail

- **Token meaning remains an open prerequisite.** A 20k window counted with a
  harness tokenizer is not guaranteed to fit Jev's separate token budget. The
  plan acknowledges this, but the host tokenizer binding and behavior on Jev
  overflow still need a concrete contract. Keep the two measurements distinct;
  decide whether overflow fails or trims further with an explicit truncation
  record. Do not advertise exact automatic packing before its counter is verified.
- **The two-call cap needs an invocation-wide boundary.** The existing generic
  Text/Chat filling lane can reach transitive Sampler fillings in chatsnack
  0.9.2. Its public resolver has a separate limit of 16 Sampler evaluations.
  The plan rejects executable dependencies inside the decision batch, but does
  not explicitly cover Sampler references reached from an ordinary source
  `text.*` or `chat.*` filling. This is a plausible integration risk, not a
  demonstrated defect in unimplemented code. Keep generic resolver
  `allow_sampler=False` unless transitive requests can join the same collector
  and call counter; add a negative test for that path. [0.9.2 filling resolver](https://github.com/Mattie/chatsnack/blob/5e7d27b87cc369686680264fbbadc89f19e11f57/chatsnack/fillings.py#L94)
- **Check-mode authority is ambiguous.** The plan requires a model grant before
  asset lookup while also saying `check` validates dependencies without
  inference. Specify whether a read-only dependency check can use filesystem
  grants independently, and which command exposes that check. Do not let a
  check accidentally inherit inference permission.

## Overconfident Or Uncertain Claims

- “chatsnack 0.9.2+” is verified for basic Sampler construction and evaluation.
  It is not yet verified for the complete public frozen-preparation boundary.
- A third greedy batch proves a failed partition, not a requirement for three
  provider calls. The diagnostic and acceptance contract must reflect that.
- “Atomic output” does not by itself protect every newly introduced input.
- The last-20k behavior depends on an explicit tokenizer binding absent from
  the illustrative Python signature. Document the actual host configuration or
  argument before treating that example as a working API contract.

## Double-Check Before Reliance

1. Demonstrate the public frozen-preparation result described in CR-1 and set
   the real minimum chatsnack version from that evidence.
2. Verify the request-window tokenizer, Jev-compatible counter, overhead,
   model-specific limits, and exact suffix/overflow behavior. This remains
   unresolved; no paid inference was used for this review.
3. Add CR-2's non-greedy two-batch acceptance case and distinguish packing
   failure from proven infeasibility.
4. Add CR-3's union-of-input-identities collision checks before inference.
5. Test that a transitive Sampler inside an ordinary Text/Chat filling cannot
   bypass the decision collector or exceed its call budget.
6. Define and test a dependency check that reads only authorized local assets
   and makes zero model calls.

## Recommended Tightening

Make focused edits to the existing plan; keep the approved author syntax and
its single pre-render decision phase.

- Replace the generic step-one loader spike with a precise public preparation
  contract covering typed Questions, effective settings, frozen dependencies,
  and denied model authority. Make the dependency floor conditional on the
  release that satisfies that contract.
- Add a deterministic two-way packing recovery policy and the counterexample.
- Extend command preflight to all input identities and explicitly define the
  generic resolver's Sampler authority and check-mode behavior.
- Show the concrete Python tokenizer binding and document the overflow rule.

These changes are small at the plan level. They settle boundaries that would
otherwise force design choices while the implementation is already underway.
The original plan has not been rewritten by this review.

## Review checklist

- [x] Deep review matched to the design and authority boundaries.
- [x] Intended use, audience, and success criteria reconstructed; syntax approval retained.
- [x] Overconfidence, unsupported claims, and weak reasoning examined.
- [x] Hidden assumptions surfaced with concrete consequences.
- [x] Edge cases, untested steps, and scope checked.
- [ ] Flagged: public preparation and token-counting contracts still need the listed spike.
- [x] Current limits and pinned 0.9.2 source verified; no stale-checkout assumptions used.
- [x] Verified gaps, plausible risks, and open prerequisites distinguished.
- [x] Concrete verification steps and smallest tightening supplied.

<!-- 🐈{#raw} -->
