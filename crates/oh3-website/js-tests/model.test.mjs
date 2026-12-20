import test from "node:test";
import assert from "node:assert/strict";
import { C, Y, plain } from "./load.mjs";

const studios = [
  { name: "Studio 1", color: "#ff9500", text: "#000000" },
  { name: "Studio 2", color: "#007aff", text: "#ffffff" },
];
const data = {
  version: 3,
  studios,
  from: "2026-12-20",
  until: "2027-12-20",
  hours: [7, 23],
  busy: {
    "2026-12-21": [["06:00", "08:00", 0], ["09:30", "12:30", 0], ["22:00", "24:00", 0]],
    "2026-12-22": [["05:00", "06:30", 0], ["23:00", "24:00", 0]],
    "2026-12-24": [["06:00", "08:00", 0], ["22:00", "24:00", 0]],
  },
};
const noon = { date: "2026-12-21", minutes: 12 * 60 };
const span = (from, until) => ({ from, until });
const lanesOn = (date, d = data, now = noon) => plain(C.dayModel(date, d, now).lanes);

test("dayModel: an earlier day is past and shows no blocks, with a lane per studio", () => {
  const model = plain(C.dayModel("2026-12-20", data, noon));
  assert.equal(model.state, "past");
  assert.deepEqual(model.lanes, [[], []]);
});

test("dayModel: today is shaded up to now and shows only the busy time after now", () => {
  const model = plain(C.dayModel("2026-12-21", data, noon));
  assert.equal(model.state, "open");
  assert.equal(model.pastUntil, 12 * 60);
  // 06:00-08:00 is before the hours and before now, 09:30-12:30 is clipped to now, 22:00-24:00 to the hours.
  assert.deepEqual(model.lanes, [[span(12 * 60, 12 * 60 + 30), span(22 * 60, 23 * 60)], []]);
});

test("dayModel: today before the hours has no shading, after them it is all shaded", () => {
  assert.equal(C.dayModel("2026-12-21", data, { date: "2026-12-21", minutes: 3 * 60 }).pastUntil, 7 * 60);
  const late = plain(C.dayModel("2026-12-21", data, { date: "2026-12-21", minutes: 23 * 60 + 30 }));
  assert.equal(late.pastUntil, 23 * 60);
  assert.deepEqual(late.lanes, [[], []]);
});

test("dayModel: a later day clips its blocks to the hours and has no shading", () => {
  const model = plain(C.dayModel("2026-12-24", data, noon));
  assert.equal(model.state, "open");
  assert.equal(model.pastUntil, 7 * 60);
  assert.deepEqual(model.lanes, [[span(7 * 60, 8 * 60), span(22 * 60, 23 * 60)], []]);
  // Before the hours or after them, a block is gone.
  assert.deepEqual(lanesOn("2026-12-22"), [[], []]);
});

test("dayModel: a free day is open without blocks", () => {
  const model = plain(C.dayModel("2026-12-23", data, noon));
  assert.equal(model.state, "open");
  assert.deepEqual(model.lanes, [[], []]);
});

test("dayModel: a block a minute in the window stays, one touching its edge goes", () => {
  const edge = { ...data, busy: { "2026-12-22": [["06:00", "07:00", 0], ["22:59", "24:00", 0], ["23:00", "24:00", 0]] } };
  assert.deepEqual(lanesOn("2026-12-22", edge), [[span(22 * 60 + 59, 23 * 60)], []]);
});

test("dayModel: days outside from..until are without data, and still have their lanes", () => {
  assert.equal(C.dayModel("2027-12-21", data, noon).state, "nodata");
  assert.deepEqual(lanesOn("2027-12-21"), [[], []]);
  assert.equal(C.dayModel("2027-12-20", data, noon).state, "open");
  assert.equal(C.dayModel("2026-12-21", { ...data, from: "2026-12-22" }, noon).state, "nodata");
});

test("dayModel: an unparsable part is skipped", () => {
  const odd = { ...data, busy: { "2026-12-22": [["x", "y", 0], ["10:00", "11:00", 0]] } };
  assert.deepEqual(lanesOn("2026-12-22", odd), [[span(600, 660)], []]);
});

test("dayModel: an item goes into the lane of its studio", () => {
  const both = { ...data, busy: { "2026-12-22": [["10:00", "11:00", 0], ["11:00", "12:00", 1], ["12:00", "13:00", 1]] } };
  assert.deepEqual(lanesOn("2026-12-22", both), [[span(600, 660)], [span(660, 720), span(720, 780)]]);
});

test("dayModel: items of a lane that share an instant are one block, studios never merge", () => {
  const both = { ...data, busy: { "2026-12-22": [["09:30", "12:30", 0], ["09:30", "12:30", 1], ["12:00", "14:00", 0]] } };
  assert.deepEqual(lanesOn("2026-12-22", both), [[span(570, 840)], [span(570, 750)]]);
});

test("dayModel: an item that is no list is skipped", () => {
  const odd = { ...data, busy: { "2026-12-22": [null, 5, "x", { 0: "10:00" }, ["11:00", "12:00", 0]] } };
  assert.deepEqual(lanesOn("2026-12-22", odd), [[span(660, 720)], []]);
});

test("blockGeometry: top and height in percent of the hours window", () => {
  const geometry = plain(Y.blockGeometry({ from: 7 * 60, until: 15 * 60 }, [7, 23]));
  assert.deepEqual(geometry, { top: 0, height: 50 });
  assert.deepEqual(plain(Y.blockGeometry({ from: 19 * 60, until: 23 * 60 }, [7, 23])), { top: 75, height: 25 });
});

test("labels: day and week in both languages", () => {
  assert.equal(C.dayLabel("de", "2026-12-21"), "Mo 21.12.");
  assert.equal(C.dayLabel("en", "2026-12-27"), "Sun 27 Dec");
  assert.equal(C.rangeLabel("de", "day", "2026-12-21"), "Montag, 21.12.2026");
  assert.equal(C.rangeLabel("en", "day", "2026-12-21"), "Monday, 21 Dec 2026");
  assert.equal(C.rangeLabel("de", "week", "2026-12-21"), "21.12.–27.12.2026");
  assert.equal(C.rangeLabel("en", "week", "2026-12-28"), "28 Dec 2026 – 3 Jan 2027");
});

test("strings: German and English texts for the controls", () => {
  assert.equal(C.strings("de").today, "Heute");
  assert.equal(C.strings("en").today, "Today");
  assert.equal(C.strings("de").day, "Tag");
  assert.equal(C.strings("de").week, "Woche");
  assert.equal(C.strings("en").week, "Week");
  assert.ok(C.strings("de").failed.length > 0);
  assert.notEqual(C.strings("de").failed, C.strings("en").failed);
});
