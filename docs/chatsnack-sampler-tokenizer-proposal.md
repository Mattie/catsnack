# Deferred Jev tokenization for Sampler consumers

Status: deferred to v1.1. The v1 adapter passes the supplied request unchanged
and reports provider request-length failures as evaluation errors. No tokenizer
is required from callers, and no upstream tokenizer addition blocks this feature.

Future request windowing could select the latest request's trailing 20,000 Jev
tokens once before independent Samplers evaluate it. chatsnack 0.9.2 provides the
necessary public `Sampler.load()` / `ask_a()` evaluation shape. No preparation,
question merging, packing, or rollover API is needed.

## Proposed addition

Expose a verified, model-aware Jev tokenizer through chatsnack or its TypeSafe
SDK dependency. One possible public shape is:

```python
from chatsnack import get_jev_tokenizer

tokenizer = get_jev_tokenizer(model="jev-latest")
window = tokenizer.suffix(latest_request, max_tokens=20_000)
assert tokenizer.count(window) <= 20_000
```

The names are proposed; the required contract is small:

- `count(text)` agrees with the model and endpoint's input tokenizer.
- `suffix(text, max_tokens)` preserves a contiguous suffix of the original
  text, retaining as much trailing input as possible within the token budget.
- A token crossing a Unicode character boundary must not introduce replacement
  text. Normalization must not silently change the source request.
- The encoding/model identity is explicit. Unsupported or changed model aliases
  fail clearly rather than falling back to an estimated count.
- Tests compare against authoritative Jev counts, including multilingual text,
  emoji, combining marks, and the exact 20,000-token boundary.

If the provider offers only a count endpoint, expose that contract separately;
do not label an unverified local tokenizer exact. A network count service also
needs explicit authority and should not be silently used by catsnack's local
window selection.

## Research and future integration

The [TypeSafe model documentation](https://docs.typesafe.ai/models) describes
context limits but does not provide the verified local tokenizer contract
needed here. The third-party [jevtok project](https://github.com/LabGuy94/jevtok)
claims reverse-engineered tokenization for a particular Jev release and reports
that its first-party endpoint test is unverified. That is insufficient evidence
for adopting it as catsnack's default tokenizer.

Future integration should handle token windowing internally behind `request=`.
The earlier caller-supplied tokenizer requirement has been removed. A supported
verified tokenizer could support v1.1 without changing authoring syntax or the
evaluation model.

Nested Chat permission was verified against the actual chatsnack 0.9.2 package
with transport mocked: an ordinary denied `chat` filling override propagates
through direct, Text, and Question composition and stops work before dispatch.
No upstream scoped-authority change is required for the implemented path.

<!-- 🐈{#raw} -->
