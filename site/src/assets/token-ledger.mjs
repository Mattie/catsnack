import { retainedReadEstimate, tokenLedger } from "./token-model.mjs";

const cache = document.querySelector("#cache-mode");
const later = document.querySelector("#later-requests");
const format = value => value.toLocaleString("en-US");

/** Keep displayed per-request deltas and cumulative totals on the same model. */
function updateLedger(announce = true) {
  const valid = later.checkValidity();
  later.setAttribute("aria-invalid", String(!valid));
  document.querySelector("#later-error").hidden = valid;
  if (!valid) return;
  const model = tokenLedger({ cacheMode: cache.value, laterRequests: Number(later.value) });
  for (const element of document.querySelectorAll("[data-delta]")) {
    element.textContent = `+${format(model.rows[Number(element.dataset.row)][element.dataset.delta])}`;
  }
  for (const element of document.querySelectorAll("[data-total]")) {
    element.textContent = `${format(model.rows[Number(element.dataset.row)].total[element.dataset.total])} total`;
  }
  for (const element of document.querySelectorAll("[data-after]")) {
    element.textContent = format(model.after[element.dataset.after][element.dataset.key]);
  }
  for (const element of document.querySelectorAll("[data-savings]")) {
    element.textContent = format(model.savings[element.dataset.savings]);
  }
  for (const element of document.querySelectorAll("[data-formula]")) {
    const key = element.dataset.formula;
    element.textContent = `${format(model.startupSavings[key])} + ${format(model.perRequest[key])} × ${format(model.laterRequests)}`;
  }
  for (const element of document.querySelectorAll("[data-scale]")) {
    const estimate = retainedReadEstimate({
      readCount: Number(element.dataset.scale), cacheMode: model.cacheMode, laterRequests: model.laterRequests,
    });
    element.textContent = format(estimate[element.dataset.key]);
  }
  document.querySelector(".ledger-premise").textContent = `Illustrative token counts, not measured usage. Cold first request; ${cache.value === "full" ? "full prefix cache hits afterward" : "no cache hits"}. Generated reasoning is not replayed in this example.`;
  document.querySelector("#later-label").textContent = `Running totals: startup + ${format(model.laterRequests)} later model requests.`;
  document.querySelector("#scale-label").textContent = `Hypothetical overhead: first transcript appearance + ${format(model.laterRequests)} later reuses of each read.`;
  if (announce) document.querySelector("#ledger-status").textContent = `Running savings: ${format(model.savings.newInput)} new input, ${format(model.savings.cachedInput)} cached input, and ${format(model.savings.generated)} generated tokens.`;
}

document.querySelectorAll(".ledger-controls, .later-control").forEach(element => { element.hidden = false; });
cache.addEventListener("change", updateLedger);
later.addEventListener("input", updateLedger);
updateLedger(false);
window.addEventListener("pageshow", () => updateLedger(false));
