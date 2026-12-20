// Loads assets/labels.js, layout.js and calendar.js (in the page's order) into a fresh context with Intl and no
// document, as the page's scripts would run.
import { readFileSync } from "node:fs";
import vm from "node:vm";

const labels = readFileSync(new URL("../assets/labels.js", import.meta.url), "utf8");
const layout = readFileSync(new URL("../assets/layout.js", import.meta.url), "utf8");
const source = readFileSync(new URL("../assets/calendar.js", import.meta.url), "utf8");

function context(extra) {
  const context = vm.createContext({ Intl, Date, JSON, Promise, ...extra });
  vm.runInContext(labels, context, { filename: "labels.js" });
  vm.runInContext(layout, context, { filename: "layout.js" });
  vm.runInContext(source, context, { filename: "calendar.js" });
  return context;
}

export function load(extra = {}) {
  return vm.runInContext("OH3Calendar", context(extra));
}

export const C = load();
export const Y = vm.runInContext("OH3Layout", context({}));
export function loadLabels(extra = {}) {
  return vm.runInContext("OH3Labels", context(extra));
}

export const L = loadLabels();

// Plain data in, plain data out: copies across the context border so deepStrictEqual compares prototypes alike.
export const plain = (value) => JSON.parse(JSON.stringify(value));
