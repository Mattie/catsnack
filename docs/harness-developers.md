# Harness developers: stop taxing your users

Your harness knows how its instruction files work. It knows where `AGENTS.md` lives, whether `AGENTS.local.md` applies, and what to do with `SOUL.md`, `BOOTSTRAP.md`, or whatever other cascading system you've built.

Resolve that cascade before the first model request. Use catsnack or an equivalent loader. Making the agent figure it out spends your users' tokens on startup plumbing, then leaves the transcript of that plumbing in their chat.

They asked it to fix a bug.

## Every request adds to the bill

Here's an illustrative sequential startup, with each file directing the agent to the next. Some harnesses already preload instructions or batch reads. Each numbered request below is a model request within one user turn.

<!-- token-ledger:start -->

### One development chat, before we stopped to count

This project's development chat had **101 tool-call requests**, containing **114 terminal invocations**, of which **about 65 involved file reads**. Many of those reads supported actual implementation. We didn't measure tokens, cache hits, or how many reads could have been preloaded.

<details>
<summary>What we counted</summary>

This is a September 12, 2026 snapshot of the main-agent log, before the counting audit. Terminal invocations were nested inside tool batches; these overlapping counts must not be added together. The file-read count is approximate, and one invocation can open several files. Sub-agent internals are excluded.

Tool-call requests don't establish the number of model requests: tools can be batched or called in parallel. The snapshot covers the whole development session, including useful work.

</details>

### Start with four avoidable reads

These are round token-budget assumptions, not measured usage. Start with 1,200 tokens of task and harness instructions. File bodies are 800, 300, 500, and 400 tokens respectively. Each read generates 120 reasoning tokens and a 20-token command, then returns the file with 20 tokens of response framing.

The first request is cold. Afterward, assume the entire previous input prefix is a cache hit. Generated reasoning isn't replayed in this example; the command and response framing add 40 retained tokens per read. Provider cache boundaries, expiry, and reasoning retention can change the actual split.

| Model request | New input: delta → total | Cached input: delta → total | Generated: delta → total |
| --- | ---: | ---: | ---: |
| 1. Read AGENTS.md | +1,200 → 1,200 | +0 → 0 | +140 → 140 |
| 2. Read AGENTS.local.md | +840 → 2,040 | +1,200 → 1,200 | +140 → 280 |
| 3. Read SOUL.md | +340 → 2,380 | +2,040 → 3,240 | +140 → 420 |
| 4. Read BOOTSTRAP.md | +540 → 2,920 | +2,380 → 5,620 | +140 → 560 |
| 5. Begin the user's task | +440 → 3,360 | +2,920 → 8,540 | +0 → 560 |

New input means uncached input, including newly returned file text. Cached input counts reused tokens on each request. Generated tokens count startup reasoning and command output; useful task output is outside this comparison. A command can cost generated tokens first and input tokens when retained later. Those are separate uses.

With harness-side loading, request 1 receives the same task and useful instructions together: **3,200 new input tokens, zero cached input, zero startup generation, and four fewer model requests**. Loading the files locally generates no model tokens.

### And then the chat continues.

Save **160 input tokens again on every later request** while the startup transcript would have been retained.

Running totals: startup + 30 later model requests.

| Loading path | New input | Cached input | Generated |
| --- | ---: | ---: | ---: |
| Agent reads | 3,360 | 109,340 | 560 |
| Harness loads | 3,200 | 96,000 | 0 |
| Running savings | 160 | 13,340 | 560 |

**Running savings = startup savings + savings per later request × request count.** Here, cached-input savings are **8,540 + 160 × 30 = 13,340**. Generated-token savings happen once. Without cache hits, the recurring savings fall under new input instead.

Every later request reuses 3,360 startup-related tokens for agent reads or 3,200 for harness loading. These totals exclude later user messages and useful task history equally. Cache-write pricing isn't modeled; these are token counts, not dollar estimates.

### What if more reads were avoidable?

The ~65 reads give us a scale to test. Choose which reads your harness can actually resolve ahead of time. The last row assumes all 65 qualify; **we have no evidence that they did.**

These hypothetical overhead totals count the first transcript appearance and 30 later reuses of each read. Useful file contents and intermediate startup input are excluded.

| Assumed avoidable reads | New input | Cached input | Generated |
| --- | ---: | ---: | ---: |
| 1 | 40 | 1,200 | 140 |
| 4 | 160 | 4,800 | 560 |
| 65 (all, hypothetical) | 2,600 | 78,000 | 9,100 |

<details>
<summary>How to use this estimate</summary>

Each selected read generates the same assumed 120 reasoning + 20 command tokens and leaves 40 tokens of command/framing history. Count that history once when it first enters input, then once per later request retaining it. File bodies are needed in both paths and excluded here.

For 65 qualifying reads, that would be 2,600 retained tokens and 9,100 generated tokens. At 30 reuses each, the retained history adds 78,000 more input-token appearances. Reads spread through a chat usually have different reuse counts; use their average or sum each read's retained tokens × its later reuses. Batching can reduce the per-read overhead.

The later-request count is an independent assumption. We do not turn 101 observed tool calls into 101 model requests. This table also excludes the repeated input processed while discovering the files, which the four-file walkthrough above models explicitly. Don't add the two tables together.

</details>

<details>
<summary>What happens during each read</summary>

The reasoning labels describe the work involved; they aren't a transcript of a model's internal reasoning.

```text
 (=^.^=)  "Can we fix the bug yet?"

 REQUEST 1
   Input:     user task + existing harness instructions
   Reasoning: identify AGENTS.md as the entry point
              locate the workspace; resolve the file path
              choose the read tool; construct its arguments
   Command:   cat ./AGENTS.md
   Tool read: opens file; returns AGENTS.md text
              |
              +--> adds document A and read transcript a

 REQUEST 2
   Input:     original input + A + a
   Reasoning: interpret AGENTS.md's instruction to read local rules
              decide AGENTS.local.md applies
              resolve its path; construct another command
   Command:   cat ./AGENTS.local.md
   Tool read: opens file; returns AGENTS.local.md text
              |
              +--> adds document L and read transcript l

 REQUEST 3
   Input:     original input + A + a + L + l
   Reasoning: follow the next instruction-file reference
              decide SOUL.md must also be read
              resolve its path; construct another command
   Command:   cat ./SOUL.md
   Tool read: opens file; returns SOUL.md text
              |
              +--> adds document S and read transcript s

 REQUEST 4
   Input:     original input + A + a + L + l + S + s
   Reasoning: determine whether BOOTSTRAP.md is required
              resolve its path; construct another command
   Command:   cat ./BOOTSTRAP.md
   Tool read: opens file; returns BOOTSTRAP.md text
              |
              +--> adds document B and read transcript b

 REQUEST 5: finally begin the user's task
   Input:     original input + A + L + S + B
                             + a + l + s + b
                               ^^^^^^^^^^^^^
                               startup baggage

 LATER REQUESTS, WHILE THIS HISTORY IS RETAINED
   Useful instructions:       A + L + S + B
   Startup baggage:           a + l + s + b ... again
   Cached or uncached input:  still contributes to usage
```

Uppercase letters are the document contents, counted once per request containing them. Lowercase letters are the read transcripts: generated commands and tool arguments, tool-response framing, and any visible narration. The shell commands assume the workspace is the current directory. A file-reading tool has the same basic loop without the shell syntax.

</details>

<!-- token-ledger:end -->

Every startup request consumes input and can generate reasoning tokens, narration, and tool-call arguments. The shell then does ordinary local file I/O. Returning that file makes its text available as input to the next model request. No model inference is needed to open the file itself.

Generating reasoning tokens can carry a cost even when no explanation appears in the chat. Whether those tokens are retained or reused depends on the provider, model, and harness. They're separate from the visible read transcript in this diagram; don't automatically count them as baggage replayed forever. Check your provider's accounting, including whether reasoning is already included in output totals. [OpenAI's reasoning guide](https://developers.openai.com/api/docs/guides/reasoning) describes its treatment.

## The startup tax keeps showing up

Once the reads are done, their retained commands and responses travel with later requests. Even passing a conversation handle instead of resending the JSON doesn't necessarily avoid that bill: OpenAI documents that previous input in a response chain [remains billable when using `previous_response_id`](https://developers.openai.com/api/docs/guides/conversation-state).

Prompt caching helps. Cached input can still have a price, and providers can charge separately for cache writes and reads. See [Anthropic's prompt-caching documentation](https://platform.claude.com/docs/en/build-with-claude/prompt-caching) for one concrete accounting model. Cached input is an input category; don't add it to a total that already includes it.

In the worked example, the avoidable startup transcript is 160 tokens. Retain it across 30 later model requests and that's **4,800 extra input-token appearances**, on top of the startup requests. Under the full-hit assumption those later tokens are cached input, bringing the avoided cached-input total to 13,340. Actual cache hits can differ; [OpenAI's caching guide](https://developers.openai.com/api/docs/guides/prompt-caching) explains prefix matching and eligibility.

The cost accumulates for as long as that history stays in context. Compaction or pruning can reduce it. The useful instruction text still needs to reach the model in either design.

## Let the harness do its own loading

```text
 HARNESS STARTUP: ordinary local code
   resolve cascade -> read files -> render instructions
                                         |
 REQUEST 1: user task + prepared instructions
            start fixing the bug
```

Make the dependencies explicit. For example, an active `AGENTS.md` could contain:

```markdown
# Project instructions

🐈<SOUL.md>
🐈<BOOTSTRAP.md>
🐈<AGENTS.local.md>
```

Plain includes are a good default for instruction documents. All three paths are relative to `AGENTS.md`; a missing file contributes no text, and `catsnack check AGENTS.md` can report it while editing. This example chooses a source order; catsnack doesn't infer that a filename means "override everything above." The [include contract](language.md#includes) covers the variants if you want different missing-file behavior.

Replace prose that merely tells the agent to fetch these same companions with explicit includes. Keep their substantive instructions. Otherwise the assembled text may tell the agent to fetch files it already has.

The existing Python API can prepare the text before any model call:

```python
from pathlib import Path

import catsnack


def load_project_instructions(workspace: Path) -> str:
    """Assemble startup instructions before starting a model request."""
    workspace = workspace.resolve()
    plan = catsnack.plan(
        workspace / "AGENTS.md",
        root_dir=workspace,
        profile="unicode",
    )
    return plan.render({}).text
```

Pass the returned text through your harness's existing project-instruction slot before sending the first model request. Don't also inject the unrendered entry or separately load the expanded companions. This code uses the core planner and renderer; it makes no model requests.

Your harness still owns the loading policy:

- Decide which sources apply, their order, and how conflicting instructions are handled. catsnack follows explicit tags and uses one syntax profile throughout the include tree. It doesn't discover arbitrary Markdown references.
- Preserve trust boundaries. Keep sources intended for different instruction roles separate. A repository file doesn't gain system authority because it was included. Choose roots and limits explicitly; see the [security model](security.md).
- Handle invalid syntax and other loading failures locally before starting inference. Missing standard includes can be reported during authoring without making every absent companion a startup failure.
- Assemble the known startup dependencies. Leave genuinely task-dependent documents on demand. Loading every guide in the repository would create a different token problem; [best practices](best-practices.md) covers choosing what reaches the model.

## Freeze deliberately, refresh deliberately

The [architecture](architecture.md#determinism-boundary) separates planning from rendering. A plan freezes source bytes and include resolutions. Rendering that plan again won't notice an edited file, or a companion that has appeared since planning.

Start with a fresh plan for each chat. If you reuse plans across chats, invalidate them when source contents or dependency existence changes, or when roots, syntax profile, target OS, or other planning settings change. Watching only `plan.source_paths` is insufficient: a previously missing source wasn't opened. Within a chat, choose when instruction changes should take effect and replan at that boundary. Rerender when supplied context changes too.

Keep prepared instruction prefixes deterministic. Avoid injecting timestamps or other per-request noise into unchanged instructions. Local plan reuse saves local work; provider prompt caching reuses model-side prefix processing under that provider's rules. You can use both. Neither requires the agent to narrate file loading.

## Measure the whole startup

Compare the two paths with equivalent effective instructions and the same task. Record model requests before the first useful action, time to that action, generated output and reported reasoning tokens, and input usage split according to the provider's cache accounting. Also inspect later requests for retained startup baggage. Use current model rates to calculate cost without counting reasoning or cached input twice.

Check that the agent receives the intended rules exactly once. A shorter prompt that loses an important instruction fails the comparison.

The harness already has the filesystem and the loading policy. Give it this job.

Stop taxing your users.

<!-- 🐈{#raw} -->
