import test from "node:test";
import assert from "node:assert/strict";
import { load } from "./load.mjs";

// A minimal document: just what the page's thin DOM part calls. Checked against the DOM standard (and MDN) for
// what the tests rely on: setAttribute stores the value as a string; getAttribute returns null for an attribute that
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
  }
  setAttribute(key, value) { this.attributes[key] = String(value); }
  getAttribute(key) { return this.attributes[key] ?? null; }
  removeAttribute(key) { delete this.attributes[key]; }
  appendChild(child) { this.children.push(child); return child; }
  removeChild(child) { this.children.splice(this.children.indexOf(child), 1); }
  get firstChild() { return this.children[0] ?? null; }
  addEventListener(type, listener) { this.listeners[type] = listener; }
  click() { this.listeners.click(); }
  all() { return [this, ...this.children.flatMap((child) => (child.all ? child.all() : []))]; }
  textContent() { return this.text ?? this.children.map((child) => child.textContent()).join(""); }
}

const respond = (json) => new Response(JSON.stringify(json));

function page(json, { language = "en-US", width = 1000, fetch, autostart = false } = {}) {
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
  const calendar = load({ fetch: fakeFetch });
  if (autostart) {
    load({ fetch: fakeFetch, document: doc, window: win });
  }
  return { root, html, calendar, ticks, fetches, start: () => calendar.start(doc, win) };
}

const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
const { C } = await import("./load.mjs");
const tomorrow = () => C.addDays(C.berlinNow(new Date()).date, 1);
const data = (studios = ["Studio 1", "Studio 2"], parts = [["09:30", "12:30", [0]]]) => ({
  version: 2,
  from: "2020-01-01",
  until: "2099-01-01",
  hours: [7, 23],
  studios,
  busy: { [tomorrow()]: parts },
});
const buttons = (root) => root.all().filter((node) => node.tag === "button");
const pressed = (root) => buttons(root).filter((b) => b.getAttribute("aria-pressed") === "true").map((b) => b.textContent());

test("a wide frame starts in the week view in English, with named buttons and the toggle's state", async () => {
  const { root, html, start } = page(data());
  start();
  await settle();
  assert.equal(html.getAttribute("lang"), "en");
  assert.deepEqual(pressed(root), ["Week"]);
  assert.deepEqual(buttons(root).map((b) => b.getAttribute("aria-label")).filter(Boolean), ["Previous", "Next"]);
  assert.equal(buttons(root).find((b) => b.getAttribute("aria-label") === "Previous").getAttribute("disabled"), "");
});

test("a narrow German frame starts in the day view; the toggle switches to the week", async () => {
  const { root, html, start } = page(data(), { language: "de-AT", width: 599 });
  start();
  await settle();
  assert.equal(html.getAttribute("lang"), "de");
  assert.deepEqual(pressed(root), ["Tag"]);
  assert.equal(root.all().filter((n) => (n.getAttribute("class") ?? "").startsWith("col")).length, 2); // the axis and one day
  buttons(root).find((b) => b.textContent() === "Woche").click();
  assert.deepEqual(pressed(root), ["Woche"]);
  assert.equal(root.all().filter((n) => (n.getAttribute("class") ?? "").startsWith("col")).length, 8);
});

const blocks = (root) => root.all().filter((n) => n.getAttribute("role") === "img");
const nextDay = (root, label = "Next") => buttons(root).find((b) => b.getAttribute("aria-label") === label).click();

test("a block carries its accessible name; next day shows tomorrow's block", async () => {
  const { root, start } = page(data(), { width: 599 });
  start();
  await settle();
  nextDay(root);
  assert.deepEqual(blocks(root).map((n) => n.getAttribute("aria-label")), ["Studio 1 booked 09:30–12:30"]);
});

test("a block's text and its title are the whole label, the aria-label adds the times", async () => {
  const { root, start } = page(data(["Studio 1", "Studio 2", "Studio 3"], [["10:00", "12:00", [0, 2]]]), {
    language: "de-DE",
    width: 599,
  });
  start();
  await settle();
  nextDay(root, "Weiter");
  const [block] = blocks(root);
  assert.equal(block.getAttribute("title"), "Studio 1 und Studio 3 belegt");
  assert.equal(block.getAttribute("aria-label"), "Studio 1 und Studio 3 belegt 10:00–12:00");
  assert.equal(block.textContent(), "Studio 1 und Studio 3 belegt");
});

test("a block shorter than 30 minutes has the class that hides its text; title and aria-label stay", async () => {
  const parts = [["08:00", "08:15", [0]], ["09:00", "09:29", [0]], ["10:00", "10:30", [0]], ["12:00", "14:00", [0]]];
  const { root, start } = page(data(["Studio 1"], parts), { width: 599 });
  start();
  await settle();
  nextDay(root);
  const found = blocks(root);
  assert.deepEqual(found.map((n) => n.getAttribute("class")), ["block short", "block short", "block", "block"]);
  assert.equal(found[0].getAttribute("title"), "Studio 1 booked");
  assert.equal(found[0].getAttribute("aria-label"), "Studio 1 booked 08:00–08:15");
  assert.equal(found[0].textContent(), "Studio 1 booked");
});

test("a name with markup is a text node, never an element, and the attributes hold it as it is", async () => {
  const name = '<b>Studio</b> "1" & <script>';
  const { root, start } = page(data([name, "B"], [["10:00", "12:00", [0]]]), { width: 599 });
  start();
  await settle();
  nextDay(root);
  const [block] = blocks(root);
  assert.equal(block.children.length, 1);
  assert.equal(block.children[0].tag, "#text");
  assert.equal(block.children[0].text, `${name} booked`);
  assert.equal(block.getAttribute("title"), `${name} booked`);
  assert.equal(block.getAttribute("aria-label"), `${name} booked 10:00–12:00`);
  assert.deepEqual(root.all().filter((n) => ["b", "script"].includes(n.tag)), []);
});

test("a failed fetch shows a short message instead of the calendar", async () => {
  const { root, start } = page(data(), {
    fetch: async () => {
      throw new Error("offline");
    },
  });
  start();
  await settle();
  const alert = root.all().find((n) => n.getAttribute("role") === "alert");
  assert.equal(alert.textContent(), "The calendar could not be loaded.");
  assert.equal(buttons(root).length, 0);
});

test("the page starts itself when there is a document: it shows the loading message and fetches its JSON", async () => {
  // Loading the script with `document` and `window` in its context is all that happens.
  const { root, fetches } = page(data(), { autostart: true });
  assert.equal(root.textContent(), "Loading the calendar …");
  await Promise.resolve(); // the fetch is made one step later, inside the promise chain
  assert.equal(fetches.length, 1);
  assert.match(fetches[0][0], /^studio-x\.json\?t=\d+$/);
  assert.equal(fetches[0][1].cache, "no-store");
  await settle();
  assert.deepEqual(pressed(root), ["Week"]);
});

const toolbar = (root) => {
  const bar = root.all().find((n) => n.getAttribute("class") === "bar");
  return { bar, range: bar.all().find((n) => n.getAttribute("class") === "range"), buttons: buttons(bar) };
};

test("a click updates the toolbar in place: the same buttons and live region, so the focus stays", async () => {
  const { root, start } = page(data());
  start();
  await settle();
  const before = toolbar(root);
  const rangeBefore = before.range.textContent();
  buttons(root).find((b) => b.getAttribute("aria-label") === "Next").click();
  buttons(root).find((b) => b.textContent() === "Day").click();
  const after = toolbar(root);
  assert.equal(after.bar, before.bar);
  assert.equal(after.range, before.range);
  assert.deepEqual(after.buttons, before.buttons);
  assert.notEqual(after.range.textContent(), rangeBefore);
  assert.deepEqual(pressed(root), ["Day"]);
  // The previous button is enabled again once we are past the first week.
  const previous = after.buttons.find((b) => b.getAttribute("aria-label") === "Previous");
  assert.equal(previous.getAttribute("disabled"), null);
});

test("the timer redraws only the grid, and the live region is not rewritten when its text is the same", async () => {
  const { root, start, ticks } = page(data());
  start();
  await settle();
  const before = toolbar(root);
  const gridBefore = root.all().find((n) => n.getAttribute("class") === "grid");
  const textNode = before.range.children[0];
  assert.equal(ticks.length, 1);
  ticks[0]();
  const after = toolbar(root);
  assert.equal(after.bar, before.bar);
  assert.equal(after.range.children[0], textNode);
  const gridAfter = root.all().find((n) => n.getAttribute("class") === "grid");
  assert.notEqual(gridAfter, gridBefore);
});

test("the axis header holds a no-break space and each hour label's top is its line's share of the hours", async () => {
  const { root, start } = page(data());
  start();
  await settle();
  const axis = root.all().find((n) => n.getAttribute("class") === "col axis");
  const heads = root.all().filter((n) => (n.getAttribute("class") ?? "").startsWith("head"));
  // An empty or blank header collapses to its padding and the labels would sit a line too high.
  assert.equal(axis.all().find((n) => n.getAttribute("class") === "head").textContent(), "\u00a0");
  assert.ok(heads.length > 1);
  const hours = axis.all().filter((n) => n.getAttribute("class") === "hour");
  assert.equal(hours.length, 17);
  assert.equal(hours[0].textContent(), "07:00");
  assert.equal(hours[0].getAttribute("style"), "top:0%");
  assert.equal(hours[8].textContent(), "15:00");
  assert.equal(hours[8].getAttribute("style"), "top:50%");
  assert.equal(hours[16].textContent(), "23:00");
  assert.equal(hours[16].getAttribute("style"), "top:100%");
});
