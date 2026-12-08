import assert from "node:assert/strict";
import { readFile, access } from "node:fs/promises";
import path from "node:path";
import { test } from "node:test";
import { execFileSync } from "node:child_process";
import { parseHTML } from "linkedom";
import { documentSources, outputPath } from "../eleventy.config.mjs";
import { activitySnapshot, retainedReadEstimate, tokenLedger, assumptions } from "../src/assets/token-model.mjs";

const repo = path.resolve(import.meta.dirname, "../..");
const output = path.join(repo, "target/site");
const html = async relative => parseHTML(await readFile(path.join(output, relative), "utf8")).document;

test("Goal: every public document is navigable HTML at root and a Pages project prefix", async () => {
  const sources = await documentSources();
  assert.ok(sources.length >= 27);
  assert.ok(!sources.some(source => /AGENTS(?:\.|$)|example\.md/.test(source)));
  for (const source of sources) {
    const route = outputPath(source);
    const page = await html(route);
    assert.equal(page.documentElement.lang, "en");
    assert.equal(page.querySelectorAll("main").length, 1, source);
    assert.equal(page.querySelectorAll('nav [aria-current="page"]').length, 1, source);
    assert.ok(page.querySelector("main h1"), source);
    for (const prefix of ["/", "/catsnack/"]) {
      const current = new URL(prefix + route, "https://example.test");
      for (const link of page.querySelectorAll("a[href], link[href], script[src], img[src]")) {
        const address = link.getAttribute("href") ?? link.getAttribute("src");
        const url = new URL(address, current);
        if (url.origin !== current.origin) continue;
        assert.ok(url.pathname.startsWith(prefix), `${route}: ${address} escaped ${prefix}`);
        const target = decodeURIComponent(url.pathname.slice(prefix.length));
        await access(path.join(output, target));
        if (url.hash && target.endsWith(".html")) {
          const linked = target === route ? page : await html(target);
          assert.ok(linked.getElementById(decodeURIComponent(url.hash.slice(1))), `${route}: missing anchor ${address}`);
        }
      }
    }
  }
  await access(path.join(output, ".nojekyll"));
});

test("Companion Goal: literal syntax and proposed frontmatter survive conversion", async () => {
  const language = await html("docs/language.html");
  assert.ok(language.querySelector("main").textContent.includes("🐈{#raw}"));
  const overview = await html("index.html");
  assert.ok(overview.querySelector("main").textContent.includes("{{ name }}"));
  const proposed = await html("docs/adr/0004-consider-source-local-catspec-versioning.html");
  assert.match(proposed.querySelector(".document-status").textContent, /proposed/);
  assert.ok(!proposed.querySelector("main").textContent.includes("status: proposed"));
  const skill = await html("skills/catsnack-fluency/index.html");
  assert.match(skill.querySelector("main h1").textContent, /catsnack/);
  const guide = await html("docs/harness-developers.html");
  assert.ok(guide.querySelector("main").textContent.includes("🐈<SOUL.md>"));
  assert.ok(!guide.querySelector("main").textContent.includes("<!-- 🐈{#raw} -->"));
  assert.equal(guide.querySelectorAll(".token-ledger").length, 1);
  assert.ok(!guide.querySelector("main").textContent.includes("token-ledger:start"));
});

test("Goal: the fluency skill publishes its agent identity contract in the main page", async () => {
  const sources = await documentSources();
  assert.ok(!sources.some(source => source.includes("agent-identities.md")));
  const skill = await html("skills/catsnack-fluency/index.html");
  const text = skill.querySelector("main").textContent;
  for (const key of ["agent_harness", "agent_orchestrator", "agent_model"]) assert.ok(text.includes(key));
  for (const value of ["codex", "t3-code", "snackplatter", "openai/gpt-6-astra", "auto", "unknown"]) assert.ok(text.includes(value));
});

test("Companion Goal: the Markdown reader stays read-only and free of identity defines", async () => {
  const sources = await documentSources();
  assert.ok(sources.includes("skills/catsnack-md-reader/SKILL.md"));
  const reader = await html("skills/catsnack-md-reader/index.html");
  const text = reader.querySelector("main").textContent;
  for (const command of ["catsnack FILE", "catsnack cat FILE"]) assert.ok(text.includes(command));
  for (const key of ["agent_harness", "agent_orchestrator", "agent_model"]) assert.ok(!text.includes(key));
});

test("Companion Goal: each exchange shows its delta and correct running totals without JavaScript", async () => {
  const guide = await html("docs/harness-developers.html");
  const model = tokenLedger();
  const numeric = element => Number(element.textContent.replace(/[^\d]/g, ""));
  for (const row of model.rows) {
    for (const key of ["newInput", "cachedInput", "generated"]) {
      assert.equal(numeric(guide.querySelector(`[data-row="${row.index}"][data-delta="${key}"]`)), row[key]);
      assert.equal(numeric(guide.querySelector(`[data-row="${row.index}"][data-total="${key}"]`)), row.total[key]);
    }
  }
  for (const scenario of ["sequential", "prepared"]) {
    for (const key of ["newInput", "cachedInput", "generated"]) {
      assert.equal(numeric(guide.querySelector(`[data-after="${scenario}"][data-key="${key}"]`)), model.after[scenario][key]);
    }
  }
  assert.ok(guide.querySelector('label[for="cache-mode"]'));
  assert.ok(guide.querySelector('label[for="later-requests"]'));
  assert.match(guide.querySelector(".ledger-premise").textContent, /not measured/);
});

test("Steer: full cache hits split recurring input without counting it twice", () => {
  const result = tokenLedger();
  assert.deepEqual(result.rows.map(row => row.newInput), [1200, 840, 340, 540, 440]);
  assert.deepEqual(result.rows.map(row => row.cachedInput), [0, 1200, 2040, 2380, 2920]);
  assert.deepEqual(result.totals, { newInput: 3360, cachedInput: 8540, generated: 560 });
  assert.deepEqual(result.prepared, { newInput: 3200, cachedInput: 0, generated: 0 });
  assert.deepEqual(result.after.sequential, { newInput: 3360, cachedInput: 109340, generated: 560 });
  assert.deepEqual(result.savings, { newInput: 160, cachedInput: 13340, generated: 560 });
});

test("Goal: calculator running savings include the repeated savings from its request field", async () => {
  const guide = await html("docs/harness-developers.html");
  assert.equal(guide.querySelector("#later-savings-body"), null);
  assert.equal(guide.querySelector('[data-after="sequential"]').closest("details"), null);
  assert.equal(guide.querySelector('[data-formula="cachedInput"]').textContent, "8,540 + 160 × 30");
  assert.equal(guide.querySelector('[data-savings="cachedInput"]').textContent, "13,340");
  assert.match(guide.querySelector("#later-label").textContent, /startup \+ 30/);
});

test("Companion Goal: later savings exclude startup and never regenerate reasoning", () => {
  for (const cacheMode of ["full", "none"]) {
    const startup = tokenLedger({ cacheMode, laterRequests: 0 });
    for (const laterRequests of [0, 1, 2, 30, 1000]) {
      const model = tokenLedger({ cacheMode, laterRequests });
      for (const key of ["newInput", "cachedInput"]) {
        assert.equal(model.laterSavings[key], model.savings[key] - startup.savings[key]);
        assert.equal(model.savings[key], model.startupSavings[key] + model.perRequest[key] * laterRequests);
      }
      assert.equal(model.savings.generated, startup.savings.generated);
      assert.equal(model.laterSavings.newInput + model.laterSavings.cachedInput, 160 * laterRequests);
    }
  }
});

test("Goal: observed chat activity informs scale without asserting measured savings", async () => {
  const guide = await html("docs/harness-developers.html");
  const observation = guide.querySelector(".activity-snapshot");
  assert.deepEqual([...observation.querySelectorAll("dd")].map(node => node.textContent), ["101", "114", "~65"]);
  assert.match(observation.textContent, /didn't measure tokens/);
  assert.match(observation.textContent, /overlapping counts must not be added/);
  assert.match(observation.textContent, /don't establish the number of model requests/);
  assert.match(guide.querySelector(".later").textContent, /no evidence that they did/);
  for (const readCount of [1, 4, activitySnapshot.approximateReadInvocations]) {
    const estimate = retainedReadEstimate({ readCount });
    for (const key of ["newInput", "cachedInput", "generated"]) {
      const cell = guide.querySelector(`[data-scale="${readCount}"][data-key="${key}"]`);
      assert.equal(Number(cell.textContent.replaceAll(",", "")), estimate[key]);
    }
  }
  // An activity count never supplies a model-request count implicitly.
  assert.equal(tokenLedger().laterRequests, 30);
  assert.equal(retainedReadEstimate().retained, 160);
});

test("Companion Goal: hypothetical read overhead separates first appearances, reuses, and generation", () => {
  const readCount = activitySnapshot.approximateReadInvocations;
  assert.deepEqual(retainedReadEstimate({ readCount }), {
    retained: 2600, recurring: 78000, newInput: 2600, cachedInput: 78000, generated: 9100,
  });
  for (const laterRequests of [0, 1, 30, 1000]) {
    const hits = retainedReadEstimate({ readCount, laterRequests });
    const misses = retainedReadEstimate({ readCount, laterRequests, cacheMode: "none" });
    assert.equal(hits.newInput, 2600);
    assert.equal(hits.cachedInput, 2600 * laterRequests);
    assert.equal(hits.newInput + hits.cachedInput, misses.newInput);
    assert.equal(misses.cachedInput, 0);
    assert.equal(hits.generated, misses.generated);
  }
  assert.deepEqual(retainedReadEstimate({ readCount: 0 }), {
    retained: 0, recurring: 0, newInput: 0, cachedInput: 0, generated: 0,
  });
  for (const readCount of [-1, 1001, 1.5, NaN, "65"]) assert.throws(() => retainedReadEstimate({ readCount }), RangeError);
  assert.throws(() => retainedReadEstimate({ cacheMode: "sometimes" }), RangeError);
  assert.throws(() => retainedReadEstimate({ laterRequests: -1 }), RangeError);
});

test("Companion Goal: overhead-only and full startup accounting have explicit, compatible scopes", () => {
  for (const cacheMode of ["full", "none"]) {
    for (const laterRequests of [0, 1, 30]) {
      const ledger = tokenLedger({ cacheMode, laterRequests });
      const overhead = retainedReadEstimate({ cacheMode, laterRequests });
      // The full ledger additionally counts the input on intermediate startup calls.
      const gap = ledger.savings.newInput + ledger.savings.cachedInput - overhead.newInput - overhead.cachedInput;
      assert.equal(gap, 8540);
      assert.equal(ledger.savings.generated, overhead.generated);
    }
  }
});

test("Steer: cache misses change accounting, not context size or generated work", () => {
  for (const laterRequests of [0, 1, 30, 1000]) {
    const hits = tokenLedger({ laterRequests });
    const misses = tokenLedger({ cacheMode: "none", laterRequests });
    for (const scenario of ["sequential", "prepared"]) {
      assert.equal(misses.after[scenario].cachedInput, 0);
      assert.equal(hits.after[scenario].newInput + hits.after[scenario].cachedInput, misses.after[scenario].newInput);
      assert.equal(hits.after[scenario].generated, misses.after[scenario].generated);
    }
    assert.equal(hits.savings.cachedInput, 8540 + 160 * laterRequests);
    assert.equal(misses.savings.newInput, 8700 + 160 * laterRequests);
  }
});

test("Unit: no future file is billed before it arrives, and reasoning is not replayed", () => {
  const result = tokenLedger({ cacheMode: "none", laterRequests: 0 });
  let priorInput = assumptions.baseInput;
  result.rows.forEach((row, index) => {
    assert.equal(row.newInput, priorInput);
    if (index < assumptions.files.length) {
      priorInput += assumptions.files[index].tokens + assumptions.commandPerRead + assumptions.framingPerRead;
    }
  });
  assert.equal(result.repeated.sequential - result.repeated.prepared, 160);
  for (const laterRequests of [-1, 1001, 1.5, NaN, "30"]) assert.throws(() => tokenLedger({ laterRequests }), RangeError);
  assert.throws(() => tokenLedger({ cacheMode: "sometimes" }), RangeError);
});

test("Steer: Markdown's fallback agrees with the HTML ledger", async () => {
  const source = await readFile(path.join(repo, "docs/harness-developers.md"), "utf8");
  const rows = source.split("\n").filter(line => /^\| [1-5]\. /.test(line));
  const model = tokenLedger();
  assert.equal(rows.length, 5);
  rows.forEach((line, index) => {
    const numbers = [...line.matchAll(/[+,]?(\d[\d,]*)/g)].map(match => Number(match[1].replaceAll(",", ""))).slice(1);
    const row = model.rows[index];
    assert.deepEqual(numbers, [row.newInput, row.total.newInput, row.cachedInput, row.total.cachedInput, row.generated, row.total.generated]);
  });
  const scaleRows = source.split("\n").filter(line => /^\| (1|4|65(?: \(all, hypothetical\))?) \|/.test(line));
  assert.equal(scaleRows.length, 3);
  scaleRows.forEach(line => {
    const [readCount, ...values] = [...line.matchAll(/\d[\d,]*/g)].map(match => Number(match[0].replaceAll(",", "")));
    const estimate = retainedReadEstimate({ readCount });
    assert.deepEqual(values, [estimate.newInput, estimate.cachedInput, estimate.generated]);
  });
  const savingsRow = source.split("\n").find(line => line.startsWith("| Running savings |"));
  const values = [...savingsRow.matchAll(/\d[\d,]*/g)].map(match => Number(match[0].replaceAll(",", "")));
  assert.deepEqual(values, [model.savings.newInput, model.savings.cachedInput, model.savings.generated]);
  assert.ok(source.endsWith("<!-- 🐈{#raw} -->\n"));
});

test("Steer: controls update every delta and total, preserve valid totals on bad input, and restore state", async t => {
  const document = await html("docs/harness-developers.html");
  const originalDocument = globalThis.document;
  const originalWindow = globalThis.window;
  const listeners = new Map();
  globalThis.document = document;
  globalThis.window = { addEventListener: (name, callback) => listeners.set(name, callback) };
  t.after(() => {
    globalThis.document = originalDocument;
    globalThis.window = originalWindow;
  });
  const cache = document.querySelector("#cache-mode");
  const later = document.querySelector("#later-requests");
  // LinkeDOM supplies DOM/events; browser-native constraint validation is modeled here.
  later.checkValidity = () => later.value !== "" && Number.isInteger(Number(later.value)) && Number(later.value) >= 0 && Number(later.value) <= 1000;
  Object.defineProperty(cache, "value", { value: "none", writable: true });
  later.value = "1";
  await import("../src/assets/token-ledger.mjs");
  assert.equal(document.querySelector('[data-after="sequential"][data-key="newInput"]').textContent, "15,260");
  assert.equal(document.querySelector('[data-scale="65"][data-key="newInput"]').textContent, "5,200");
  assert.equal(document.querySelector('[data-scale="65"][data-key="cachedInput"]').textContent, "0");
  assert.equal(document.querySelector('[data-formula="newInput"]').textContent, "8,700 + 160 × 1");
  assert.equal(document.querySelector('[data-savings="newInput"]').textContent, "8,860");
  assert.equal(document.querySelector(".ledger-controls").hidden, false);
  assert.equal(document.querySelector("#ledger-status").textContent, "");
  cache.value = "full";
  cache.dispatchEvent(new document.defaultView.Event("change"));
  assert.equal(document.querySelector('[data-row="4"][data-total="cachedInput"]').textContent, "8,540 total");
  assert.equal(document.querySelector('[data-savings="cachedInput"]').textContent, "8,700");
  later.value = "30";
  later.dispatchEvent(new document.defaultView.Event("input"));
  assert.equal(document.querySelector('[data-savings="cachedInput"]').textContent, "13,340");
  assert.equal(document.querySelector('[data-scale="65"][data-key="cachedInput"]').textContent, "78,000");
  assert.match(document.querySelector("#scale-label").textContent, /30 later reuses/);
  assert.equal(document.querySelector('[data-formula="cachedInput"]').textContent, "8,540 + 160 × 30");
  later.value = "31";
  later.dispatchEvent(new document.defaultView.Event("input"));
  assert.equal(document.querySelector('[data-savings="cachedInput"]').textContent, "13,500");
  assert.equal(document.querySelector('[data-formula="cachedInput"]').textContent, "8,540 + 160 × 31");
  assert.equal(document.querySelector('[data-savings="generated"]').textContent, "560");
  later.value = "30";
  later.dispatchEvent(new document.defaultView.Event("input"));
  for (const bad of ["", "-1", "1.5", "1001"]) {
    later.value = bad;
    later.dispatchEvent(new document.defaultView.Event("input"));
    assert.equal(later.getAttribute("aria-invalid"), "true");
    assert.equal(document.querySelector("#later-error").hidden, false);
    assert.equal(document.querySelector('[data-savings="cachedInput"]').textContent, "13,340");
    assert.equal(document.querySelector('[data-scale="65"][data-key="cachedInput"]').textContent, "78,000");
    assert.match(document.querySelector("#later-label").textContent, /startup \+ 30/);
  }
  later.value = "0";
  listeners.get("pageshow")();
  assert.equal(document.querySelector('[data-savings="cachedInput"]').textContent, "8,540");
  assert.equal(later.getAttribute("aria-invalid"), "false");
  assert.equal(document.querySelector("#later-error").hidden, true);
  assert.equal(document.querySelector('[data-scale="65"][data-key="cachedInput"]').textContent, "0");
  assert.match(document.querySelector("#scale-label").textContent, /0 later reuses/);
  assert.equal(document.querySelector('[data-formula="cachedInput"]').textContent, "8,540 + 160 × 0");
  assert.match(document.querySelector("#later-label").textContent, /startup \+ 0/);
});

test("Steer: generated HTML ends with a raw declaration for safe catsnack reads", async () => {
  const sources = await documentSources();
  for (const source of sources) {
    const file = path.join(output, outputPath(source));
    const bytes = await readFile(file);
    assert.ok(bytes.toString().trimEnd().endsWith("<!-- 🐈{#raw} -->"));
  }
  // Native verification is optional when running this site-only suite without Rust.
  const binary = path.join(repo, "target/debug", process.platform === "win32" ? "catsnack.exe" : "catsnack");
  try { await access(binary); } catch { return; }
  const file = path.join(output, "docs/harness-developers.html");
  const source = await readFile(file);
  const footer = Buffer.from("<!-- 🐈{#raw} -->");
  const expected = source.subarray(0, source.lastIndexOf(footer));
  assert.deepEqual(execFileSync(binary, [file]), expected);
});
