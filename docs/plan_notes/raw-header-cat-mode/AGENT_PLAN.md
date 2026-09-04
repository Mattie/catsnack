# Plan: preserve documentation headers with hidden raw footers

Status: implemented and verified
Approved and implemented: 2026-09-04

## Outcome and decisions

Our README, skill, and prose examples keep Markdown titles and YAML frontmatter first.
The default documentation declaration is the hidden footer `<!-- 🐈{#raw} -->`.
Normal catsnack reads consume the declaration and preserve the body; Markdown renderers
hide it. `catsnack cat INPUT` copies exact source bytes independently of either profile.

- `ASK-1` resolved: use the existing brace-directive family, `🐈{#raw}`, and consume its line.
- `ASK-2` resolved: support footers and use the HTML-comment spelling in our docs.
- Header precedence: a plain first-line header wins and everything after it stays literal.
- Otherwise, the last nonblank line may be the plain or hidden footer. ASCII uses `CAT`.
- Exact declaration lines allow no indentation or trailing text. Hidden forms require the
  spaces shown. The wrapper is footer-only; no HTML parser is introduced.
- LF, CRLF, lone CR, and EOF are accepted. Trailing blank lines may contain spaces/tabs.
  Consume the declaration and its own terminator; preserve all other bytes.
- Recognition happens after BOM removal, UTF-8 validation, and source limits, before scanning
  body syntax. Bodies contribute no references or includes and never collapse escapes.
- Included raw sources remain local to their parent include. Source limits count declaration
  bytes; literal events retain original body offsets, with separate spans around a footer.
- `cat` takes one required path or `-`, streams arbitrary bytes, and accepts no render/output
  options. Input/output failures are `E_INPUT_IO`/`E_OUTPUT_IO` with exit 1; usage exits 2.
  Use `./cat` to render a file named `cat`. Telemetry lifecycle remains in place.

## Work and verification map

```mermaid
%%{init: {"themeVariables": {"fontFamily": "Segoe UI, sans-serif"}}}%%
flowchart TD
  R["Preserve documentation headers and literal examples"] --> D1
  subgraph WILL["Will do"]
    D1["DO-1: record raw declaration contract"] --> D2["DO-2: detect headers and footers before scanning"]
    D2 --> D3["DO-3: retain limits and literal provenance"]
    D1 --> D4["DO-4: add single-input cat command"]
    D3 --> D5["DO-5: migrate docs and scan skill"]
    D4 --> D5
  end
  subgraph VERIFY["Verification"]
    D2 --> V1["VERIFY-1: three Goals and shared corpus"]
    D3 --> V2["VERIFY-2: edge grammar, limits, provenance"]
    D4 --> V3["VERIFY-3: raw bytes, usage, errors, telemetry"]
    D5 --> V4["VERIFY-4: docs, Rust, Python, benchmark"]
  end
  subgraph WONT["Won't do this run"]
    N1["NO-1: no inline raw blocks or HTML parser"]
    N2["NO-2: no profile-neutral declarations"]
    N3["NO-3: no multi-input or formatting cat flags"]
    N4["NO-4: no model, network, or morsel changes"]
  end
  subgraph UNKNOWN["Unknowns / approval gates"]
    A1["ASK-1 resolved: raw spelling and consumed line"]
    A2["ASK-2 resolved: hidden documentation footer"]
    R1["RISK-1: declarations require a compatible selected profile"]
    R2["RISK-2: preserve unrelated working-tree edits"]
  end
```

| ID | Implementation or evidence |
| --- | --- |
| DO-1 | Concepts, language contract, ADR 0009 |
| DO-2 | Parser preflight returning existing literal nodes |
| DO-3 | Original offsets, frozen included sources, unchanged source/output bounds |
| DO-4 | Separate CLI args and bounded copy loop; read/write/flush diagnostics |
| DO-5 | README, prose examples, canonical fluency skill; preserve teaching escapes |
| ASK-1 | Approved raw header syntax |
| ASK-2 | Approved hidden footer and implementation plan |
| RISK-1 | Unicode docs default; cat offers profile-independent copying |
| RISK-2 | Unrelated example.md preserved |
| VERIFY-1 | G9_RAW_DOC, G10_RAW_INCLUDE, G11_RAW_CAT and base64 conformance |
| VERIFY-2 | Both profiles, newline matrix, malformed/escaped/inactive declarations, property and span tests |
| VERIFY-3 | File/stdin arbitrary bytes, usage errors, input/output failures, telemetry |
| VERIFY-4 | Formatting, clippy, Rust/Python suites, exact-byte doc smoke checks, timing sample |

## Adoption

The README, canonical fluency skill, language contract, syntax-bearing ADRs, and design notes
use hidden Unicode footers. Remove double escaping only where it protected an ordinary
example; retain real escaping demonstrations. Executable templates and fixtures stay active.
The fluency skill removes its own preprocessing-discovery comment and documents raw reads.

The skill is linked into the active personal skill directory. Stage its revised bytes first,
apply the SkillSpector static scan gate, then rescan the actual linked result. No global
binary installation or publishing is included.

## Verification record

The three Goals and new Steer contracts pass. The full Rust workspace and shared corpus pass.
SkillSpector static scans of the staged and linked skill both report SAFE, score 0, no findings.
Formatting and clippy pass. Python tests against the freshly built release wheel pass:
53 passed, 1 optional real-chatsnack integration skipped. The host's existing cross-drive
datafiles issue required DATAFILES_FIX_PATH_MOUNTS=1 for collection. Seven migrated documents
pass exact CLI/native output, raw-copy, frontmatter, and CommonMark hidden-footer checks.

The independent code review found no blocking defect. Its two small findings were resolved:
cat-only argument rejection preserves existing check behavior, and the UTF-8 property now
randomizes multiline bodies. No global binary installation was performed.

Release-wheel planning sample on this Windows host (median of 7 batches of 50 plans):

| UTF-8 body bytes | Ordinary source | Raw header | Hidden raw footer |
| --- | --- | --- | --- |
| 133,371 | 0.837 ms | 0.045 ms | 0.048 ms |
| 1,066,972 | 4.394 ms | 0.988 ms | 0.993 ms |

These measurements include Python/FFI/native planning and exclude file I/O and rendering.
They compare source modes in this build; no pre-change baseline was measured. They support
skipping normal scanning for raw documents, without quantifying ordinary-source regression.

## Performance and compatibility

The planner already reads whole sources. Footer recognition adds no file read; it examines
trailing whitespace and fixed marker suffixes. The existing literal-node representation
owns body strings, as before. UTF-8 validation, freezing, and rendering remain linear.
Measure representative sources before stating timings; no benchmark threshold is a release gate.

Older versions can reject `#raw`. Adopt docs after building the supporting executable.
Catspec versioning remains a separate proposal.

<!-- 🐈{#raw} -->
