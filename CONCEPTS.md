# catsnack

catsnack is the domain of assembling bounded UTF-8 text from explicit source relationships and values while preserving the origin of rendered output.

## Source and expansion

**Source**:
UTF-8 text that catsnack parses for markers under the active syntax profile. An entry and every successfully included file are sources; inserted values are not.
_Avoid_: Template

**Entry source**:
The source where one catsnack plan begins. A file entry uses its parent directory as the default capability root; an in-memory entry needs an explicit root for relative includes.
_Avoid_: Root file

**Raw source declaration**:
An active-profile header or footer that makes the rest of that source literal. A plain first-line header takes precedence; otherwise a plain or HTML-comment footer on the last nonblank line is consumed. Raw bodies preserve prefix runs and contribute no parsed references or includes. Encoding, limits, frozen bytes, and provenance still apply.
_Avoid_: Pre-escaped source (escaping normally changes prefix-run bytes)

**Include**:
A source reference declared inside another source. Its contents join the source tree and are parsed under the same syntax profile.
_Avoid_: Import, inserted file

**Include policy**:
The requirement attached to an include site that determines whether an absent source is silently omitted, warned about, or required.
_Avoid_: File mode, include type

**Conditional section**:
A source region whose ordered arms determine which source text contributes to a rendered result. Every arm remains part of the plan even when it is not selected.
_Avoid_: Template block, lazy branch

**Inserted value**:
A scalar result taken from the render context and emitted as opaque text. Markers inside it never become source syntax.
_Avoid_: Include value, template fragment

**Syntax profile**:
The one marker family active for an entry source and its entire include tree. catsnack defines Unicode and ASCII profiles; the inactive profile remains literal text.
_Avoid_: Per-file syntax, delimiter mode

**Target OS**:
The operating-system family whose platform-specific source should contribute to a rendered result. It normally matches the running catsnack executable and can be selected deliberately for cross-rendering.
_Avoid_: Host OS when a caller selected another target

**OS define**:
A catsnack-owned boolean that reports whether the target OS is one supported family. OS defines are part of expression evaluation and cannot be replaced by render context.
_Avoid_: Environment variable, caller define

## Planning and output

**Render context**:
The bounded JSON-like object used to evaluate value expressions. The CLI can supply top-level agent identity values from three fixed launcher variables. Template access to process environment names requires a separate grant.
_Avoid_: Context when the distinction from model context matters

**Model context**:
The input visible to a model, which may contain catsnack output along with material from the surrounding harness. It is outside the catsnack core.
_Avoid_: Render context

**Inline decision**:
A literal question in `decision("…")`, discovered across all planned arms and
consumed as a typed Boolean answer. Exact duplicates share one plan-local ID
and one dynamic Sampler evaluation through the optional adapter.

**Named Sampler**:
A saved chatsnack YAML asset selected by `sampler.Name.question.field` beside
its referring Markdown. Its questions, settings, and result namespace remain
independent of the dynamic Sampler and other named assets.

**Decision request**:
The latest request supplied by the harness. The dynamic Sampler receives this
string unchanged as data; named Samplers receive it as the ordinary `request`
filling. Automatic token windowing is deferred to v1.1.

**Plan**:
An immutable source graph with fixed source bytes, identities, include relationships, static references, syntax profile, target OS, and limits.
_Avoid_: Template, cache

**Rendered result**:
The flattened text, ordered render events, and non-fatal warnings produced from one plan and render context.
_Avoid_: Output when provenance or warnings matter

**Render event**:
One ordered piece of rendered output together with its source provenance and relationship to the surrounding expansion.
_Avoid_: Morsel

## Authority

**Capability root**:
An approved directory boundary within which catsnack may resolve and read sources. Entry and named roots grant filesystem authority independently of render-context and environment authority.
_Avoid_: Search path, include path

<!-- 🐈{#raw} -->
