// The fake document the DOM tests share, and the helpers to read it.
import { load, C } from "./load.mjs";

// A minimal document: just what the page's thin DOM part calls. Checked against the DOM standard (and MDN) for
// what the tests rely on: events bubble from a node to its parents until stopPropagation; setAttribute stores the value as a string; getAttribute returns null for an attribute that
// is absent and "" for a boolean attribute set to ""; removeAttribute removes it; appendChild/removeChild move
// children; createElement/createTextNode return nodes. Responses are real `Response` objects (node's, the fetch
// standard's), so `ok`, `status` and `json()` are the real ones. The look in a browser is checked by hand.
class Node {
  constructor(tag, text) {
    this.tag = tag;
    this.text = text;
    this.attributes = {};
    this.children = [];
    this.listeners = {};
    this.parent = null;
    // style.setProperty as the DOM has it: a custom property or a property name with its value as a string.
    this.style = { props: {}, setProperty(name, value) { this.props[name] = String(value); } };
  }
  setAttribute(key, value) { this.attributes[key] = String(value); }
  getAttribute(key) { return this.attributes[key] ?? null; }
  removeAttribute(key) { delete this.attributes[key]; }
  appendChild(child) { child.parent = this; this.children.push(child); return child; }
  removeChild(child) { child.parent = null; this.children.splice(this.children.indexOf(child), 1); }
  get firstChild() { return this.children[0] ?? null; }
  addEventListener(type, listener) { this.listeners[type] = listener; }
  // A click bubbles to the parents until a listener stops it, as in the DOM.
  click() {
    const event = { stopped: false, stopPropagation() { this.stopped = true; } };
    for (let node = this; node && !event.stopped; node = node.parent) {
      node.listeners.click?.(event);
    }
  }
  all() { return [this, ...this.children.flatMap((child) => (child.all ? child.all() : []))]; }
  textContent() { return this.text ?? this.children.map((child) => child.textContent()).join(""); }
}

const respond = (json) => new Response(JSON.stringify(json));

// A clock that says `instant` for "now" (milliseconds since the epoch), and is the real `Date` otherwise.
const clockAt = (instant) =>
  class extends Date {
    constructor(...args) {
      super(...(args.length ? args : [instant]));
    }
    static now() {
      return instant;
    }
  };

export function page(json, { language = "en-US", width = 1000, fetch, autostart = false, now } = {}) {
  const root = new Node("div");
  const body = new Node("body");
  body.setAttribute("data-json", "studio-x.json");
  const html = new Node("html");
  const doc = {
    createElement: (tag) => new Node(tag),
    createTextNode: (text) => new Node("#text", text),
    getElementById: () => root,
    body,
    documentElement: html,
  };
  const ticks = [];
  const win = { navigator: { language }, innerWidth: width, setInterval: (callback) => ticks.push(callback) };
  const fetches = [];
  const fakeFetch = fetch ?? (async (url, options) => (fetches.push([url, options]), respond(json)));
  const clock = now === undefined ? {} : { Date: clockAt(Date.parse(now)) };
  const calendar = load({ fetch: fakeFetch, ...clock });
  if (autostart) {
    load({ fetch: fakeFetch, document: doc, window: win });
  }
  return { root, html, calendar, ticks, fetches, start: () => calendar.start(doc, win) };
}

export const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
export const palette = [["#ff9500", "#000000"], ["#007aff", "#ffffff"], ["#34c759", "#000000"]];
export const studioOf = (name, i) => ({ name, color: palette[i % 3][0], text: palette[i % 3][1] });
// Items on each of the next 14 days, so that tomorrow and the whole next week have them whenever the test runs.
export const data = (names = ["Studio 1", "Studio 2"], parts = [["09:30", "12:30", 0]]) => ({
  version: 3,
  from: "2020-01-01",
  until: "2099-01-01",
  hours: [7, 23],
  studios: names.map(studioOf),
  busy: Object.fromEntries(Array.from({ length: 14 }, (_, k) => [C.addDays(C.berlinNow(new Date()).date, k + 1), parts])),
});
export const buttons = (root) => root.all().filter((node) => node.tag === "button");
export const pressed = (root) => buttons(root).filter((b) => b.getAttribute("aria-pressed") === "true").map((b) => b.textContent());

export const blocks = (root) => root.all().filter((n) => n.getAttribute("role") === "img");
export const nextDay = (root, label = "Next") => buttons(root).find((b) => b.getAttribute("aria-label") === label).click();

export const toolbar = (root) => {
  const bar = root.all().find((n) => n.getAttribute("class") === "bar");
  return { bar, range: bar.all().find((n) => n.getAttribute("class") === "range"), buttons: buttons(bar) };
};

export const cls = (node) => node.getAttribute("class") ?? "";
export const byClass = (root, name) => root.all().filter((n) => cls(n) === name);
export const columns = (root) => root.all().filter((n) => cls(n).startsWith("col"));
export const lanesIn = (root) => byClass(root, "lane");
export const bodies = (root) => root.all().filter((n) => cls(n).startsWith("body"));
export const colours = ([color, text]) => ({ "background-color": color, color: text });

export async function shown(json, options) {
  const result = page(json, options);
  result.start();
  await settle();
  return result;
}

export const tapLine = (root) => byClass(root, "tap")[0];
