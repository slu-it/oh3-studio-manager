import test from "node:test";
import assert from "node:assert/strict";
import { C } from "./load.mjs";
import { data, blocks, nextDay, cls, byClass, columns, lanesIn, bodies, shown, tapLine } from "./dom.mjs";

// The rest day of these tests is tomorrow's weekday, with the blocks of `data` on it and on the other days.
const tomorrow = () => C.addDays(C.berlinNow(new Date()).date, 1);
const restTomorrow = (names, parts) => ({ ...data(names, parts), rest: [C.weekdayIndex(tomorrow())] });
const names = ["Studio 1", "Studio 2", "Studio 3"];
const allThree = [["09:30", "12:30", 0], ["10:00", "11:00", 1], ["11:00", "12:00", 2]];
const oneDay = { width: 599 };

test("a rest day is one grey block over the whole window, with the word as text, title and name", async () => {
  const { root } = await shown(restTomorrow(["Studio 1"]), oneDay);
  nextDay(root);
  const found = blocks(root);
  assert.equal(found.length, 1);
  const [block] = found;
  assert.equal(cls(block), "block");
  assert.equal(block.getAttribute("style"), "top:0%;height:100%");
  assert.equal(block.textContent(), "Closed");
  assert.equal(block.getAttribute("title"), "Closed");
  assert.equal(block.getAttribute("aria-label"), "Closed");
  // No studio's colour: the style's neutral grey.
  assert.deepEqual(block.style.props, {});
});

test("the rest day's block says 'Ruhetag' in German", async () => {
  const { root } = await shown(restTomorrow(["Studio 1"]), { ...oneDay, language: "de-DE" });
  nextDay(root, "Weiter");
  const [block] = blocks(root);
  assert.equal(block.textContent(), "Ruhetag");
  assert.equal(block.getAttribute("title"), "Ruhetag");
  assert.equal(block.getAttribute("aria-label"), "Ruhetag");
});

test("the combined day view has exactly one block over all lanes and no studio's", async () => {
  const { root } = await shown(restTomorrow(names, allThree), oneDay);
  nextDay(root);
  assert.deepEqual(blocks(root).map((n) => n.getAttribute("title")), ["Closed"]);
  // It lies in the day's body after the lanes, not in one of them.
  assert.deepEqual(bodies(root)[1].children.map(cls), ["lanes", "block"]);
  assert.deepEqual(lanesIn(root).map((n) => blocks(n).length), [0, 0, 0]);
});

test("the combined week view says the word in the rest day's block; its other blocks have no text", async () => {
  const { root } = await shown(restTomorrow(names, allThree));
  nextDay(root);
  const days = columns(root).slice(1);
  const rest = days[C.weekdayIndex(tomorrow())];
  assert.deepEqual(blocks(rest).map((n) => [n.textContent(), n.getAttribute("title")]), [["Closed", "Closed"]]);
  const others = days.filter((day) => day !== rest).flatMap((day) => blocks(day));
  assert.equal(others.length, 18);
  assert.ok(others.every((n) => n.textContent() === ""));
});

test("a studio's own week view has the word in the rest day's block", async () => {
  const { root } = await shown(restTomorrow(["Studio 1"]));
  nextDay(root);
  const days = columns(root).slice(1);
  const rest = days[C.weekdayIndex(tomorrow())];
  assert.deepEqual(blocks(rest).map((n) => [n.textContent(), n.getAttribute("title")]), [["Closed", "Closed"]]);
  const others = days.filter((day) => day !== rest).flatMap((day) => blocks(day));
  assert.deepEqual(others.map((n) => n.textContent()), Array(6).fill("Studio 1 booked"));
});

test("a tap on the rest day's block shows the word; a click elsewhere clears it", async () => {
  const { root } = await shown(restTomorrow(["Studio 1"]), oneDay);
  nextDay(root);
  blocks(root)[0].click();
  assert.equal(tapLine(root).textContent(), "Closed");
  lanesIn(root)[0].click();
  assert.equal(tapLine(root).textContent(), "");
});

// Monday 2026-12-21, the clock fixed at a Berlin time; Monday is the rest day.
const monday = (names) => ({ ...data(names), rest: [0] });
const at = (utc) => ({ ...oneDay, now: utc });

test("today's rest day is cut at now and drawn before the shade", async () => {
  const { root } = await shown(monday(["Studio 1"]), at("2026-12-21T11:00:00Z"));
  const [block] = blocks(root);
  assert.equal(block.getAttribute("style"), "top:31.25%;height:68.75%");
  assert.deepEqual(bodies(root)[1].children.map(cls), ["lanes", "block", "shade"]);
});

test("today's rest day with under 30 minutes left has the class short", async () => {
  const { root } = await shown(monday(["Studio 1"]), at("2026-12-21T21:45:00Z"));
  assert.deepEqual(blocks(root).map(cls), ["block short"]);
});

test("today's rest day after the hours has no block", async () => {
  const { root } = await shown(monday(["Studio 1"]), at("2026-12-21T22:30:00Z"));
  assert.equal(byClass(root, "lanes").length, 1);
  assert.deepEqual(blocks(root), []);
});

test("a past day of the rest weekday is shaded and has no block", async () => {
  // Thursday: the week view's Monday is past.
  const { root } = await shown(monday(["Studio 1"]), { now: "2026-12-24T11:00:00Z" });
  const [, first] = columns(root);
  assert.equal(cls(first.children.at(-1)), "body state-past");
  assert.deepEqual(blocks(first), []);
});
