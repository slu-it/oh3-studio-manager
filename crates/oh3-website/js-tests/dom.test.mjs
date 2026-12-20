import test from "node:test";
import assert from "node:assert/strict";
import { load } from "./load.mjs";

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
const palette = [["#ff9500", "#000000"], ["#007aff", "#ffffff"], ["#34c759", "#000000"]];
const studioOf = (name, i) => ({ name, color: palette[i % 3][0], text: palette[i % 3][1] });
// Items on each of the next 14 days, so that tomorrow and the whole next week have them whenever the test runs.
const data = (names = ["Studio 1", "Studio 2"], parts = [["09:30", "12:30", 0]]) => ({
  version: 3,
  from: "2020-01-01",
  until: "2099-01-01",
  hours: [7, 23],
  studios: names.map(studioOf),
  busy: Object.fromEntries(Array.from({ length: 14 }, (_, k) => [C.addDays(C.berlinNow(new Date()).date, k + 1), parts])),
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

test("a block's text is '{Studio} belegt'; its title and aria-label add the times", async () => {
  const { root, start } = page(data(["Studio 1", "Studio 2", "Studio 3"], [["10:00", "12:00", 2]]), {
    language: "de-DE",
    width: 599,
  });
  start();
  await settle();
  nextDay(root, "Weiter");
  const [block] = blocks(root);
  assert.equal(block.getAttribute("title"), "Studio 3 belegt 10:00–12:00");
  assert.equal(block.getAttribute("aria-label"), "Studio 3 belegt 10:00–12:00");
  assert.equal(block.textContent(), "Studio 3 belegt");
});

test("a block shorter than 30 minutes has the class that hides its text; title and aria-label stay", async () => {
  const parts = [["08:00", "08:15", 0], ["09:00", "09:29", 0], ["10:00", "10:30", 0], ["12:00", "14:00", 0]];
  const { root, start } = page(data(["Studio 1"], parts), { width: 599 });
  start();
  await settle();
  nextDay(root);
  const found = blocks(root);
  assert.deepEqual(found.map((n) => n.getAttribute("class")), ["block short", "block short", "block", "block"]);
  assert.equal(found[0].getAttribute("title"), "Studio 1 booked 08:00–08:15");
  assert.equal(found[0].getAttribute("aria-label"), "Studio 1 booked 08:00–08:15");
  assert.equal(found[0].textContent(), "Studio 1 booked");
});

test("a block's title and label are the merged block's times", async () => {
  const parts = [["09:30", "12:30", 0], ["09:30", "12:30", 0], ["12:00", "14:00", 0], ["14:00", "15:00", 0]];
  const { root, start } = page(data(["Studio 1"], parts), { width: 599 });
  start();
  await settle();
  nextDay(root);
  assert.deepEqual(blocks(root).map((n) => n.getAttribute("title")), ["Studio 1 booked 09:30–14:00", "Studio 1 booked 14:00–15:00"]);
});

const cutData = (parts) => ({ ...data(["Studio 1"], parts), hours: [10, 23] });

test("a block cut by the window is drawn from the window and says its real times, in title, label and tap line", async () => {
  const { root } = await shown(cutData([["09:30", "12:30", 0]]), { width: 599 });
  nextDay(root);
  const [block] = blocks(root);
  assert.equal(block.getAttribute("title"), "Studio 1 booked 09:30–12:30");
  assert.equal(block.getAttribute("aria-label"), "Studio 1 booked 09:30–12:30");
  // Drawn 10:00-12:30 of the 10:00-23:00 window.
  assert.equal(block.getAttribute("style"), `top:0%;height:${(150 / 780) * 100}%`);
  block.click();
  assert.equal(tapLine(root).textContent(), "Studio 1 booked 09:30–12:30");
});

test("items that overlap only outside the window are one block with both real times", async () => {
  const { root } = await shown(cutData([["08:00", "10:30", 0], ["09:00", "11:00", 0]]), { width: 599 });
  nextDay(root);
  assert.deepEqual(blocks(root).map((n) => n.getAttribute("title")), ["Studio 1 booked 08:00–11:00"]);
});

test("an item that only touches the window's edge stays apart and is not drawn", async () => {
  const { root } = await shown(cutData([["09:00", "10:00", 0], ["10:00", "11:00", 0]]), { width: 599 });
  nextDay(root);
  assert.deepEqual(blocks(root).map((n) => n.getAttribute("title")), ["Studio 1 booked 10:00–11:00"]);
});

test("the short-block rule counts the drawn length, not the real one", async () => {
  const { root } = await shown(cutData([["09:50", "10:20", 0], ["12:00", "12:29", 0], ["14:00", "14:30", 0]]), { width: 599 });
  nextDay(root);
  const found = blocks(root);
  assert.deepEqual(found.map((n) => n.getAttribute("class")), ["block short", "block short", "block"]);
  assert.equal(found[0].getAttribute("title"), "Studio 1 booked 09:50–10:20");
});

test("a name with markup is a text node, never an element, and the attributes hold it as it is", async () => {
  const name = '<b>Studio</b> "1" & <script>';
  const { root, start } = page(data([name, "B"], [["10:00", "12:00", 0]]), { width: 599 });
  start();
  await settle();
  nextDay(root);
  const [block] = blocks(root);
  assert.equal(block.children.length, 1);
  assert.equal(block.children[0].tag, "#text");
  assert.equal(block.children[0].text, `${name} booked`);
  assert.equal(block.getAttribute("title"), `${name} booked 10:00–12:00`);
  assert.equal(block.getAttribute("aria-label"), `${name} booked 10:00–12:00`);
  const heads = root.all().filter((n) => n.getAttribute("class") === "lanehead");
  assert.equal(byClass(heads[0], "name")[0].children[0].text, name);
  const entry = root.all().find((n) => n.getAttribute("class") === "legend-item");
  assert.equal(entry.textContent(), name);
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

const cls = (node) => node.getAttribute("class") ?? "";
const byClass = (root, name) => root.all().filter((n) => cls(n) === name);
const columns = (root) => root.all().filter((n) => cls(n).startsWith("col"));
const lanesIn = (root) => byClass(root, "lane");
const bodies = (root) => root.all().filter((n) => cls(n).startsWith("body"));
const colours = ([color, text]) => ({ "background-color": color, color: text });

async function shown(json, options) {
  const result = page(json, options);
  result.start();
  await settle();
  return result;
}

test("the combined day view has a header per studio under the day's header: a dot and the name, in the file's order", async () => {
  const { root } = await shown(data(["Studio 1", "Studio 2"]), { width: 599 });
  nextDay(root);
  const [axis, day] = columns(root);
  assert.deepEqual(day.children.map(cls), ["head", "laneheads", "body state-open"]);
  const heads = byClass(day, "lanehead");
  assert.deepEqual(heads.map((n) => n.textContent()), ["Studio 1", "Studio 2"]);
  assert.deepEqual(heads.map((n) => byClass(n, "dot")[0].style.props), [
    { "background-color": "#ff9500" },
    { "background-color": "#007aff" },
  ]);
  // The name is an element of its own: a bare text node of a flex row cannot be cut with "…".
  assert.deepEqual(heads.map((n) => n.children.map(cls)), [["dot", "name"], ["dot", "name"]]);
  assert.deepEqual(heads.map((n) => byClass(n, "name")[0].children.map((c) => [c.tag, c.text])), [[["#text", "Studio 1"]], [["#text", "Studio 2"]]]);
  // The axis keeps the grid lines level with the day's: a spacer as high as the lane headers.
  assert.deepEqual(axis.children.map(cls), ["head", "laneheads spacer", "body"]);
});

test("the combined week view has thin lanes and no lane headers, in every day", async () => {
  const { root } = await shown(data(["Studio 1", "Studio 2"]));
  nextDay(root);
  assert.equal(byClass(root, "laneheads").length, 0);
  assert.equal(byClass(root, "laneheads spacer").length, 0);
  assert.equal(lanesIn(root).length, 14);
});

test("a day has one lane per studio, in the file's order, and the block is in its studio's lane", async () => {
  const { root } = await shown(data(["Studio 1", "Studio 2", "Studio 3"], [["10:00", "11:00", 2], ["12:00", "13:00", 0]]), { width: 599 });
  nextDay(root);
  const lanes = lanesIn(root);
  assert.equal(lanes.length, 3);
  assert.deepEqual(lanes.map((lane) => blocks(lane).map((n) => n.getAttribute("title"))), [
    ["Studio 1 booked 12:00–13:00"],
    [],
    ["Studio 3 booked 10:00–11:00"],
  ]);
});

test("the combined week view's blocks have no visible text, but a title and an accessible name", async () => {
  const { root } = await shown(data(["Studio 1", "Studio 2"], [["10:00", "12:00", 1]]));
  nextDay(root);
  const found = blocks(root);
  assert.equal(found.length, 7);
  for (const block of found) {
    assert.deepEqual(block.children, []);
    assert.equal(block.getAttribute("title"), "Studio 2 booked 10:00–12:00");
    assert.equal(block.getAttribute("aria-label"), "Studio 2 booked 10:00–12:00");
  }
});

test("a studio's own calendar has one lane, no lane header and text in the week and the day view", async () => {
  const { root } = await shown(data(["Studio 1"], [["10:00", "12:00", 0]]));
  nextDay(root);
  assert.equal(lanesIn(root).length, 7);
  assert.equal(blocks(root).length, 7);
  assert.ok(blocks(root).every((n) => n.textContent() === "Studio 1 booked"));
  buttons(root).find((b) => b.textContent() === "Day").click();
  assert.equal(byClass(root, "laneheads").length, 0);
  assert.equal(byClass(root, "laneheads spacer").length, 0);
  assert.equal(lanesIn(root).length, 1);
  assert.equal(blocks(root)[0].textContent(), "Studio 1 booked");
});

test("the combined day view's blocks have text", async () => {
  const { root } = await shown(data(["Studio 1", "Studio 2"], [["10:00", "12:00", 1]]), { width: 599 });
  nextDay(root);
  assert.deepEqual(blocks(root).map((n) => n.textContent()), ["Studio 2 booked"]);
});

test("a block has its studio's colour and text colour, a lane its studio's colour as the tint", async () => {
  const { root } = await shown(data(["Studio 1", "Studio 2", "Studio 3"], [["10:00", "12:00", 1], ["13:00", "14:00", 2]]), { width: 599 });
  nextDay(root);
  assert.deepEqual(blocks(root).map((n) => n.style.props), [colours(palette[1]), colours(palette[2])]);
  assert.deepEqual(lanesIn(root).map((n) => n.style.props), [{ "--lane": "#ff9500" }, { "--lane": "#007aff" }, { "--lane": "#34c759" }]);
});

test("the shading lies above the lanes' tint", async () => {
  const later = { ...data(), from: "2098-01-01" }; // every shown day is without data
  const { root } = await shown(later, { width: 599 });
  const [body] = bodies(root).slice(1);
  assert.deepEqual(body.children.map(cls), ["lanes", "shade"]);
  assert.deepEqual(lanesIn(body).map((n) => blocks(n).length), [0, 0]);
});

test("the legend lists every studio with its swatch, in order, and the names are text", async () => {
  const { root } = await shown(data(["Studio 1", "B <i>2</i>", "Studio 3"]));
  const items = byClass(root, "legend-item");
  assert.deepEqual(items.map((n) => n.textContent()), ["Studio 1", "B <i>2</i>", "Studio 3"]);
  assert.deepEqual(items.map((n) => byClass(n, "swatch")[0].style.props), [
    { "background-color": "#ff9500" },
    { "background-color": "#007aff" },
    { "background-color": "#34c759" },
  ]);
  const legend = byClass(root, "legend")[0];
  assert.equal(legend.children.length, 3);
  const cal = root.all().find((n) => cls(n) === "cal");
  assert.equal(cal.children.at(-1), legend);
  assert.deepEqual(root.all().filter((n) => n.tag === "i"), []);
});

test("a studio's own calendar has a legend with its one studio", async () => {
  const { root } = await shown(data(["Studio 1"]));
  assert.deepEqual(byClass(root, "legend-item").map((n) => n.textContent()), ["Studio 1"]);
});

const tapLine = (root) => byClass(root, "tap")[0];

test("the tap line is a polite live region under the toolbar, empty at first", async () => {
  const { root } = await shown(data());
  const cal = root.all().find((n) => cls(n) === "cal");
  assert.deepEqual(cal.children.map(cls), ["bar", "tap", "grid-host", "legend"]);
  assert.equal(tapLine(root).getAttribute("aria-live"), "polite");
  assert.equal(tapLine(root).textContent(), "");
});

test("a click on a block shows its title in the tap line, the next block replaces it", async () => {
  const { root } = await shown(data(["Studio 1", "Studio 2"], [["10:00", "12:00", 0], ["13:00", "14:00", 1]]), { width: 599 });
  nextDay(root);
  const line = tapLine(root);
  const [first, second] = blocks(root);
  first.click();
  assert.equal(line.textContent(), "Studio 1 booked 10:00–12:00");
  second.click();
  assert.equal(line.textContent(), "Studio 2 booked 13:00–14:00");
  assert.equal(line.children.length, 1);
  assert.equal(tapLine(root), line);
});

test("a click elsewhere in the grid clears the tap line", async () => {
  const { root } = await shown(data(), { width: 599 });
  nextDay(root);
  blocks(root)[0].click();
  assert.notEqual(tapLine(root).textContent(), "");
  lanesIn(root)[1].click();
  assert.equal(tapLine(root).textContent(), "");
});

test("a navigation clears the tap line: previous, next, today, day, week", async () => {
  const { root } = await shown(data(), { width: 599 });
  nextDay(root);
  const actions = [
    () => nextDay(root, "Previous"),
    () => nextDay(root),
    () => buttons(root).find((b) => b.textContent() === "Today").click(),
    () => buttons(root).find((b) => b.textContent() === "Week").click(),
    () => buttons(root).find((b) => b.textContent() === "Day").click(),
  ];
  for (const action of actions) {
    nextDay(root);
    blocks(root)[0].click();
    assert.notEqual(tapLine(root).textContent(), "");
    action();
    assert.equal(tapLine(root).textContent(), "");
  }
});

test("the timer's redraw leaves the tap line as it is", async () => {
  const { root, ticks } = await shown(data(), { width: 599 });
  nextDay(root);
  blocks(root)[0].click();
  const text = tapLine(root).textContent();
  ticks[0]();
  assert.equal(tapLine(root).textContent(), text);
});

test("a file with a colour that is not #rrggbb is refused", async () => {
  for (const color of ["red", "#fff", "url(x)"]) {
    const json = data();
    json.studios[1].color = color;
    const { root } = await shown(json);
    assert.equal(root.all().find((n) => n.getAttribute("role") === "alert").textContent(), "The calendar could not be loaded.", color);
  }
});
