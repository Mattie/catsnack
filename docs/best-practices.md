# Give your agent less to read

Your agent doesn't need the deployment runbook while fixing a typo. It doesn't need three platforms' worth of setup instructions either. Yet it's easy to put all of that in an instruction file that gets read on every task.

Start there. Keep the rules the agent needs to work correctly, and give the rest a reason to be loaded. catsnack can strip comments and select branches before the text reaches the model. Deciding what belongs in the prompt is still our job.

## First, make sure catsnack is doing the reading

Tags only help when something runs `catsnack FILE`. An app that loads `AGENTS.md` directly will still hand the model the source, tags and all. Installing the executable doesn't intercept file reads.

For that setup, keep the automatically loaded file small. Put the longer instructions in a separate file and leave a short read rule in `AGENTS.md`:

```markdown
Before working in this repository, run `catsnack docs/agent-instructions.md`
and follow the rendered instructions. Use catsnack for subsequent whole-file
instruction reads. Report a missing executable or failed render before proceeding.
```

This only saves tokens if the longer file isn't also loaded automatically. Check what your agent actually reads. If your harness supports a preprocessing hook, that hook can run catsnack before injecting the result instead.

Building the harness? [Resolve the instruction cascade before the first model request](harness-developers.md) so the agent doesn't spend startup turns fetching files your code already knows it needs.

Give the agent the lightweight [Markdown reader skill](../skills/catsnack-md-reader) for routine reads. Add the [fluency skill](../skills/catsnack-fluency) when the agent also authors or validates catsnack templates. Keep `rg` for a narrow search; there's no need to render a whole document to find one line.

## Stop sending every platform to every agent

Platform branches are an easy place to start. Put the common rules outside the conditional and the platform-specific material inside it:

```markdown
# Repository instructions

Run the test suite before proposing a change.

🐈{#if os.windows}
🐈<platform/windows.md>
🐈{#elif os.linux}
🐈<platform/linux.md>
🐈{#elif os.macos}
🐈<platform/macos.md>
🐈{#else}
Ask which supported platform to target before running platform-specific commands.
🐈{#endif}
```

In this example, the `platform` directory sits beside the source file. Each included file contains that platform's instructions. Normal reads select the platform the catsnack executable was built for; [`--target-os`](language.md#target-os-defines) lets you check another one.

catsnack [plans every branch](adr/0006-plan-every-conditional-arm.md) before selecting the output. Files that exist must parse even in an unselected branch; missing standard includes contribute no text. Static environment or filling references in an unselected branch can also [require authority](security.md#environment-and-network). Branching reduces the text sent to the model, while planning still visits the other branches.

## Leave maintainer notes for the maintainers

The agent needs the rule. It may not need the story of the afternoon that produced it.

```markdown
Run `cargo test --workspace` before opening a PR.
🐈// Keep this command in sync with CI when adding workspace members.

🐈/* Maintainer note:
The old test command only covered the main crate.
Don't bring it back when shortening this file.
🐈*/
```

Both [comment forms](language.md#comments) disappear from rendered output. Line comments preserve their newline; block comments run through the first active `🐈*/` and don't nest. You can keep useful editing context in the source without repeating it in every agent read.

Keep instructions that affect the current task visible. A critical constraint hidden in a comment won't help the agent follow it. Comments also aren't secret storage: raw readers and repository access still expose them.

## A smaller file can still make the same-sized prompt

Moving a thousand lines into `details.md` and adding `🐈<details.md>` puts those thousand lines straight back into the output. Includes help us maintain shared text. They don't compress it.

Include the instructions every reader needs. For occasional work, say when to read the companion instead:

```markdown
When changing the database schema, read `docs/database-migrations.md` with
catsnack before editing migration files. Routine application changes don't
need that guide.
```

Use an ordinary link or path for that sort of reference. An active include is read during planning and emitted whenever its branch renders. Check the instructions inside each companion too; if they tell the agent to read everything else, we've just moved the pile.

Task flags can select material when the caller already knows what the task needs:

```markdown
🐈{#if release | default(false)}
🐈<release-checklist.md>
🐈{#endif}
```

Pass `{"release": true}` through [`--data task.json`](language.md#cli-precedence) when that checklist belongs in the result. Use real JSON booleans. `-D release=false` is the string `"false"`, and that condition would be true.

## Check what the agent will read

Use plain `🐈<notes.md>` for everyday includes. A normal read omits a missing file; `check` can point out missing companions while you're editing. The [include rules](language.md#includes) cover the `!` and `?` variants if you want different behavior.

While editing, check each platform you support:

```console
catsnack check docs/agent-instructions.md --target-os windows
catsnack check docs/agent-instructions.md --target-os linux
catsnack check docs/agent-instructions.md --target-os macos
```

`check` catches source errors and reports missing standard includes across the planned branches. Undefined-value warnings depend on the branch that renders, so exercise task flags as well. Read the actual output at least once; a successful check can't tell you whether the instructions make sense.

Use `catsnack cat FILE` when editing source so comments and inactive branches stay visible. Don't read an included companion again just because it's a separate file: its selected contents are already in the rendered result.

## Escape the examples you want the agent to see

In a normally parsed instruction file, double the active prefix to show a literal tag: `🐈🐈{name}` renders as `🐈{name}`. The same rule works for includes and comments. Markdown code fences don't protect tags from catsnack, so examples inside them need escaping too.

Ordinary braces don't need escaping. Leave JSON and other template syntax as written. The [prefix-run rules](language.md#profiles-and-prefix-runs) cover longer runs and the ASCII profile.

## Count what reaches the model

Compare the original input with the rendered output using the tokenizer for the model you're using. File size and line count are useful clues, but neither is a token count. Include the short read rule and any tool-call overhead when comparing the complete workflow.

For an illustrative budget, suppose an always-loaded guide is 4,000 tokens. If the common rules and selected platform need 1,200, while a short read rule costs 100, that's 2,700 fewer instruction tokens per load before tool overhead. Those are example numbers, not a measured catsnack benchmark. A file that's already lean may have very little to cut.

Check that the agent actually reads the rendered version, follows its rules, and can find the occasional companion when it needs it. Fewer tokens aren't a win if the agent has to guess what we left out.

<!-- 🐈{#raw} -->
