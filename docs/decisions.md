# catsnack decisions

Inline questions share one dynamic Sampler. Each named YAML Sampler runs
independently; repeated references reuse its Sample for that render.

```markdown
🐈{#if decision("Is the request regarding medical advice?")}
Apply our medical-advice instructions.
🐈{#endif}

🐈{#if sampler.RequestCheck.code_change.score >= 0.8}
Apply our code-change instructions.
🐈{#endif}
```

Place `RequestCheck.yml` (or `.yaml`) beside the Markdown containing the
reference. References in included Markdown use that included file's directory.
Both extensions existing is an error. A logical name resolving to different
files is an error with the conflicting source locations; use distinct names
or an explicit `sampler_bindings={"RequestCheck": path}`.
Explicit bindings grant access to that YAML path. Default lookup rejects
asset symlinks that escape the referring Markdown directory.

```yaml
# RequestCheck.yml
data: "{request}"
questions:
  - "{question.code_change}"
params:
  model: jev-latest
```

The saved Question `questions/code_change.yml` uses normal chatsnack authoring:

```yaml
question: Is this request asking for a code change?
yes: Includes implementing, fixing, or modifying code.
no: Only asks to explain existing code.
```

Named assets keep their authored data, execution settings, and normal
Question/Text composition. The request is an ordinary opaque filling. Sampler
answer fields are `choice` (a string), `score` (a finite number), and
`confidence` (a number from zero to one). Question names are scoped to their
Sampler, so different assets can use the same question name.

## Evaluate through Python

Install the optional dependency with `pip install 'catsnack[chatsnack]'`.
The supported baseline is chatsnack 0.9.2. The surrounding harness supplies
the latest request:

```python
from catsnack.chatsnack import render

text = await render(
    "instructions.md",
    request=latest_request,
    allow_sampler=True,
    decision_params={"model": "jev-latest"},
)
```

catsnack passes the supplied request unchanged to the dynamic Sampler and as
the ordinary `request` filling to every named Sampler. Request tokenization,
automatic truncation, and handling oversized requests are deferred to v1.1.
A provider request-length failure reports an evaluation error without rendering
successful output or creating another batch. No tokenizer setup is required.

`allow_sampler` defaults to false. `allow_chat` independently controls nested
Chat work, including through a named Sampler's Text or Question fillings.
Denied Chat namespaces are supplied as ordinary filling overrides; the
adapter uses no private chatsnack methods or process-global policy changes.
`decision_params` configures only the dynamic Sampler. Named assets retain
their own settings and receive `ask_a(request=request)` with any
necessary authority override.

Planning discovers every question and named reference across includes and
all conditional arms, including unselected arms. Exact inline strings are
deduplicated in source order. Inline wording is literal data; braces and
filling-looking text inside a question never trigger composition. The
dynamic Sampler is in memory with expansion disabled.

The number of top-level evaluations is one when unresolved inline questions
exist, plus one per distinct unresolved named Sampler. Authorized nested
model work can add evaluations. Normal chatsnack transport retries apply.
Automatic splitting and rollover are deferred: an oversized or malformed
evaluation fails, and no successful output is rendered.

## Supply answers offline

The native renderer never imports chatsnack or performs model work. Python
plans expose `decisions` (IDs, questions, source locations) and
`reference_sites` (all occurrences and their physical Markdown owners).
IDs are stable within a plan and are assigned in discovery order; get the
IDs from the plan instead of persisting them across source edits.

```python
import catsnack

planned = catsnack.plan("instructions.md")
answers = {item["id"]: True for item in planned.decisions}
result = planned.render(
    {"sampler": {"RequestCheck": {"code_change": {"score": 0.9}}}},
    decisions=answers,
)
```

Rust callers use `Plan::decisions()`, `Plan::reference_sites()`, and
`render_with_decisions(plan, context, &BTreeMap<String, bool>)`.
Unknown IDs, missing answers, or non-Boolean inline answers fail with
`E_DECISION`. The expression's authored spelling stays in provenance events.
The internal `__catsnack_decisions` namespace is reserved.

The optional adapter accepts the same `decisions=` map and primitive named
fields in `context`. Fully supplied answers bypass their evaluation and YAML
lookup. If nothing needs inference, no request or chatsnack import
is required. Missing fields in a partially supplied named result trigger one
evaluation of that asset; supplied fields remain intact.

Only `decision("nonempty literal")` is accepted. Dynamic arguments, keyword
arguments, additional arguments, and concatenation are rejected during
planning. Ordinary braces, comments, raw sources, escaped markers, and the
inactive syntax profile retain their existing behavior.

<!-- 🐈{#raw} -->
