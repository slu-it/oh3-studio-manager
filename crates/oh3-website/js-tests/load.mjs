// Loads assets/calendar.js into a fresh context with Intl and no document, as the page's script would run.
import { readFileSync } from "node:fs";
import vm from "node:vm";

const source = readFileSync(new URL("../assets/calendar.js", import.meta.url), "utf8");

export function load(extra = {}) {
  const context = vm.createContext({ Intl, Date, JSON, Promise, ...extra });
  vm.runInContext(source, context, { filename: "calendar.js" });
  return vm.runInContext("OH3Calendar", context);
}

export const C = load();

// Plain data in, plain data out: copies across the context border so deepStrictEqual compares prototypes alike.
export const plain = (value) => JSON.parse(JSON.stringify(value));
