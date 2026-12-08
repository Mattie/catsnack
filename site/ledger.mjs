import { activitySnapshot, assumptions, retainedReadEstimate, tokenLedger } from "./src/assets/token-model.mjs";

export const number = value => value.toLocaleString("en-US");

const readSteps = [
  "Identify AGENTS.md as the entry point. Locate the workspace, resolve its path, and choose the read tool.",
  "Interpret AGENTS.md's local-rules reference. Decide whether it applies and resolve AGENTS.local.md's path.",
  "Follow the next reference. Decide to read SOUL.md and work out its path.",
  "Decide whether BOOTSTRAP.md applies. Resolve its path and prepare the next read.",
];

/** Render the usable no-JavaScript ledger; the browser updates the same cells. */
export function renderLedger() {
  const model = tokenLedger();
  const cells = (row, index) => ["newInput", "cachedInput", "generated"].map(key =>
    `<td class="number ${key}"><strong data-row="${index}" data-delta="${key}">+${number(row[key])}</strong><span data-row="${index}" data-total="${key}">${number(row.total[key])} total</span></td>`
  ).join("");
  const rows = model.rows.map((row, index) => {
    const heading = row.file ? `Read ${row.file.name}` : "Begin the user's task";
    const previous = index ? `${assumptions.files[index - 1].tokens} file + 20 command + 20 framing` : "1,200 task + harness";
    const detail = row.file ? `<details><summary>Read breakdown</summary>
      <dl><dt>Reasoning · 120 tokens</dt><dd>${readSteps[index]}</dd>
      <dt>Command · 20 tokens</dt><dd>Build the command-line arguments and send the tool call.</dd>
      <dt>Tool result · ${row.file.tokens + 20} tokens</dt><dd>Local I/O returns ${row.file.tokens} tokens of file text and 20 of response framing. That result and the command enter the next request.</dd></dl>
      </details>` : `<small>Useful task output is outside this comparison.</small>`;
    return `<tr><th scope="row"><span class="request-label"><span class="step">${index + 1}</span>${heading}</span>
      ${row.file ? `<code class="read-command">cat ./${row.file.name}</code>` : ""}
      <small class="incoming">Arrives now: ${previous}</small>${detail}</th>${cells(row, index)}</tr>`;
  }).join("");
  return `<section class="token-ledger" aria-label="Illustrative token ledger">
    <aside class="activity-snapshot" aria-labelledby="activity-heading"><h3 id="activity-heading">One development chat, before we stopped to count</h3>
      <dl class="compact-totals"><div><dt>Tool-call requests</dt><dd>${number(activitySnapshot.toolRequests)}</dd></div><div><dt>Terminal invocations</dt><dd>${number(activitySnapshot.terminalInvocations)}</dd></div><div><dt>Read-containing invocations</dt><dd>~${number(activitySnapshot.approximateReadInvocations)}</dd></div></dl>
      <p>That was this project's development chat. Many reads supported actual implementation. We didn't measure tokens, cache hits, or how many reads could have been preloaded.</p>
      <details><summary>What we counted</summary><p>A September 12, 2026 snapshot of the main-agent log, before the counting audit. The 114 terminal invocations were nested inside tool batches; about 65 contained file-reading commands. These overlapping counts must not be added together. A read-containing invocation can open several files.</p><p>Sub-agent internals are excluded. Tool-call requests don't establish the number of model requests: tools can be batched or called in parallel. The snapshot covers the whole development session, including useful work.</p></details>
    </aside>
    <h3>Start with four avoidable reads</h3>
    <p class="ledger-premise">Illustrative token counts, not measured usage. Cold first request; full prefix cache hits afterward. Generated reasoning is not replayed in this example.</p>
    <div class="ledger-controls" hidden><label for="cache-mode">Cache reuse <select id="cache-mode"><option value="full">Full prefix hits</option><option value="none">No cache hits</option></select></label></div>
    <div class="table-scroll" tabindex="0" role="region" aria-label="Startup token totals">
      <table class="ledger-table"><caption>Each request adds tokens to the running bill.</caption><thead><tr>
        <th scope="col">Model request</th><th scope="col">New input<small>Uncached · delta / total</small></th>
        <th scope="col">Cached input<small>Reused · delta / total</small></th><th scope="col">Generated<small>Reasoning + command</small></th>
      </tr></thead><tbody>${rows}</tbody></table>
    </div>
    <div class="prepared"><h3>With harness-side loading</h3><p>The same 3,200 tokens of task and instructions arrive together. Request 1 can begin the work.</p>
      <dl class="compact-totals"><div><dt>New input</dt><dd>3,200</dd></div><div><dt>Cached input</dt><dd>0</dd></div><div><dt>Startup generation</dt><dd>0</dd></div><div><dt>Model calls avoided</dt><dd>4</dd></div></dl>
    </div>
    <details class="assumptions"><summary>Token assumptions and accounting</summary>
      <p>The original task and harness prompt are 1,200 tokens. File bodies are AGENTS.md: 800, AGENTS.local.md: 300, SOUL.md: 500, and BOOTSTRAP.md: 400. Both paths receive the same useful content.</p>
      <p>Each read generates 120 reasoning tokens and a 20-token command, then returns a 20-token wrapper around the file. Only the command and wrapper remain as extra history: 40 tokens per read, 160 total. These are round budget assumptions, not tokenizations of the displayed commands.</p>
      <p>The initial cache is cold in each independent scenario. Full-hit mode reuses the complete previous input prefix; no-hit mode counts it as uncached again. Actual cache eligibility, boundaries, expiry, and reasoning retention vary by provider. Cache-write pricing is not modeled; these are token counts, not dollars.</p>
      <p>Generated tokens are counted once at generation; retained command tokens also become input on the next call. They are different billable uses. Reasoning can already be part of a provider's output total. Useful task output and subsequent task-specific history are excluded equally from both paths.</p>
    </details>
    <section class="later" aria-labelledby="later-heading"><h3 id="later-heading">And then the chat continues.</h3>
      <p>Save <strong>160 input tokens again on every later request</strong> while the startup transcript would have been retained.</p>
      <div class="later-control" hidden><label for="later-requests">Later model requests <input id="later-requests" type="number" min="0" max="1000" step="1" value="30" aria-describedby="later-error" required></label><span id="later-error" role="status" hidden>Enter a whole number from 0 to 1,000.</span></div>
      <p id="later-label">Running totals: startup + 30 later model requests.</p>
      <div class="table-scroll" tabindex="0" role="region" aria-label="Running totals including later requests"><table class="comparison"><thead><tr><th scope="col">Loading path</th><th scope="col">New input</th><th scope="col">Cached input</th><th scope="col">Generated</th></tr></thead><tbody>
        ${["sequential", "prepared"].map(path => `<tr><th scope="row">${path === "sequential" ? "Agent reads" : "Harness loads"}</th>${["newInput", "cachedInput", "generated"].map(key => `<td data-after="${path}" data-key="${key}">${number(model.after[path][key])}</td>`).join("")}</tr>`).join("")}
        <tr class="savings"><th scope="row">Running savings</th>${["newInput", "cachedInput", "generated"].map(key => `<td><strong data-savings="${key}">${number(model.savings[key])}</strong><small class="savings-formula" data-formula="${key}">${number(model.startupSavings[key])} + ${number(model.perRequest[key])} × ${number(model.laterRequests)}</small></td>`).join("")}</tr>
      </tbody></table></div>
      <p class="ledger-note">Running savings = startup savings + savings per later request × request count. Generated-token savings happen once.</p>
      <p class="ledger-note">These later totals count only the startup-related portion of each request. New user messages and useful work add their own tokens. Compaction or history pruning changes the comparison.</p>
      <h3>What if more reads were avoidable?</h3>
      <p>The ~65 reads give us a scale to test. Choose which reads your harness can actually resolve ahead of time. The last row assumes all 65 qualify; <strong>we have no evidence that they did.</strong></p>
      <p id="scale-label">Hypothetical overhead: first transcript appearance + 30 later reuses of each read.</p>
      <div class="table-scroll" tabindex="0" role="region" aria-label="Hypothetical avoidable read overhead"><table class="comparison scale-table"><caption>Overhead only. Useful file contents and intermediate startup input are excluded.</caption><thead><tr><th scope="col">Assumed avoidable reads</th><th scope="col">New input</th><th scope="col">Cached input</th><th scope="col">Generated</th></tr></thead><tbody>
        ${[1, assumptions.files.length, activitySnapshot.approximateReadInvocations].map(readCount => {
          const estimate = retainedReadEstimate({ readCount });
          return `<tr><th scope="row">${readCount}${readCount === activitySnapshot.approximateReadInvocations ? " (all, hypothetical)" : ""}</th>${["newInput", "cachedInput", "generated"].map(key => `<td data-scale="${readCount}" data-key="${key}">${number(estimate[key])}</td>`).join("")}</tr>`;
        }).join("")}
      </tbody></table></div>
      <details class="assumptions"><summary>How to use this estimate</summary><p>Each selected read generates the same assumed 120 reasoning + 20 command tokens and leaves 40 tokens of command/framing history. Count that history once when it first enters input, then once per later request retaining it. File bodies are needed in both paths and excluded here.</p><p>For 65 qualifying reads, that would be 2,600 retained tokens and 9,100 generated tokens. At 30 reuses each, the retained history adds 78,000 more input-token appearances. Reads spread through a chat usually have different reuse counts; use their average or sum each read's retained tokens × its later reuses. Batching can reduce the per-read overhead.</p><p>The later-request control is an independent assumption. We do not turn 101 observed tool calls into 101 model requests. This table also excludes the repeated input processed while discovering the files, which the four-file walkthrough above models explicitly. Don't add the two tables together.</p></details>
      <output id="ledger-status" class="sr-only" aria-live="polite"></output>
    </section>
  </section>`;
}
