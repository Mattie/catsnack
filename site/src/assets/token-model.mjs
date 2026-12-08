/** Illustrative startup accounting, independent of any provider's prices. */
export const assumptions = Object.freeze({
  baseInput: 1200,
  reasoningPerRead: 120,
  commandPerRead: 20,
  framingPerRead: 20,
  files: Object.freeze([
    Object.freeze({ name: "AGENTS.md", tokens: 800 }),
    Object.freeze({ name: "AGENTS.local.md", tokens: 300 }),
    Object.freeze({ name: "SOUL.md", tokens: 500 }),
    Object.freeze({ name: "BOOTSTRAP.md", tokens: 400 }),
  ]),
});

/** Main-agent chat snapshot, before the September 12, 2026 counting audit.
 * These units overlap. None is a measured count of model requests or tokens.
 */
export const activitySnapshot = Object.freeze({
  toolRequests: 101,
  terminalInvocations: 114,
  approximateReadInvocations: 65,
});

function validateReuse(cacheMode, laterRequests) {
  if (!["full", "none"].includes(cacheMode)) throw new RangeError("Unknown cache mode");
  if (!Number.isInteger(laterRequests) || laterRequests < 0 || laterRequests > 1000) {
    throw new RangeError("Later requests must be an integer from 0 to 1000");
  }
}

/** Hypothetical overhead only: first transcript appearance plus later reuses.
 * Excludes useful file bodies and input processed by intermediate startup calls.
 * Each selected read is assumed to generate its own command/reasoning budget.
 */
export function retainedReadEstimate({ readCount = 4, cacheMode = "full", laterRequests = 30 } = {}) {
  validateReuse(cacheMode, laterRequests);
  if (!Number.isInteger(readCount) || readCount < 0 || readCount > 1000) {
    throw new RangeError("Read count must be an integer from 0 to 1000");
  }
  const retained = readCount * (assumptions.commandPerRead + assumptions.framingPerRead);
  const recurring = retained * laterRequests;
  return {
    retained,
    recurring,
    newInput: retained + (cacheMode === "none" ? recurring : 0),
    cachedInput: cacheMode === "full" ? recurring : 0,
    generated: readCount * (assumptions.reasoningPerRead + assumptions.commandPerRead),
  };
}

/** Model a cold start, optional full prefix hits, and retained startup history. */
export function tokenLedger({ cacheMode = "full", laterRequests = 30 } = {}) {
  validateReuse(cacheMode, laterRequests);
  const { baseInput, files, reasoningPerRead, commandPerRead, framingPerRead } = assumptions;
  let prefix = 0;
  let incoming = baseInput;
  const totals = { newInput: 0, cachedInput: 0, generated: 0 };
  const rows = Array.from({ length: files.length + 1 }, (_, index) => {
    const file = files[index];
    const cachedInput = cacheMode === "full" ? prefix : 0;
    const newInput = prefix + incoming - cachedInput;
    const generated = file ? reasoningPerRead + commandPerRead : 0;
    totals.newInput += newInput;
    totals.cachedInput += cachedInput;
    totals.generated += generated;
    const row = { index, file, newInput, cachedInput, generated, total: { ...totals } };
    prefix += incoming;
    // Command output and tool framing first become input on the next request.
    incoming = file ? file.tokens + commandPerRead + framingPerRead : 0;
    return row;
  });
  const preparedInput = baseInput + files.reduce((sum, file) => sum + file.tokens, 0);
  const prepared = { newInput: preparedInput, cachedInput: 0, generated: 0 };
  const repeated = { sequential: prefix, prepared: preparedInput };
  const bucket = cacheMode === "full" ? "cachedInput" : "newInput";
  const after = { sequential: { ...totals }, prepared: { ...prepared } };
  after.sequential[bucket] += laterRequests * prefix;
  after.prepared[bucket] += laterRequests * preparedInput;
  const savings = Object.fromEntries(Object.keys(totals).map(key => [
    key, after.sequential[key] - after.prepared[key],
  ]));
  // Recurring savings begin at zero after startup; generation is a one-time saving.
  const perRequest = { newInput: 0, cachedInput: 0, generated: 0 };
  perRequest[bucket] = repeated.sequential - repeated.prepared;
  const laterSavings = Object.fromEntries(Object.keys(perRequest).map(key => [key, perRequest[key] * laterRequests]));
  const startupSavings = Object.fromEntries(Object.keys(savings).map(key => [key, savings[key] - laterSavings[key]]));
  return { rows, totals, prepared, repeated, after, savings, startupSavings, laterSavings, perRequest, laterRequests, cacheMode };
}
