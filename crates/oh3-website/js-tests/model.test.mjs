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
// A block: what is drawn (from, until) and the real times of the merged items (real), which default to the drawn ones.
const span = (from, until, realFrom = from, realUntil = until) => ({ from, until, real: { from: realFrom, until: realUntil } });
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
  // 06:00-08:00 is before the hours and before now, 09:30-12:30 is drawn from now, 22:00-24:00 to the hours; the real times stay.
  assert.deepEqual(model.lanes, [[span(12 * 60, 12 * 60 + 30, 570, 750), span(22 * 60, 23 * 60, 22 * 60, 24 * 60)], []]);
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
  assert.deepEqual(model.lanes, [[span(7 * 60, 8 * 60, 6 * 60, 8 * 60), span(22 * 60, 23 * 60, 22 * 60, 24 * 60)], []]);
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
  assert.deepEqual(lanesOn("2026-12-22", edge), [[span(22 * 60 + 59, 23 * 60, 22 * 60 + 59, 24 * 60)], []]);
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

test("zoneLabel: Berlin's zone and offset on the shown day, winter and summer, in both languages", () => {
  assert.equal(C.zoneLabel("de", "day", "2026-12-21"), "MEZ (UTC+1)");
  assert.equal(C.zoneLabel("en", "day", "2026-12-21"), "CET (UTC+1)");
  assert.equal(C.zoneLabel("de", "week", "2027-07-05"), "MESZ (UTC+2)");
  assert.equal(C.zoneLabel("en", "week", "2027-07-05"), "CEST (UTC+2)");
});

test("zoneLabel: the week in which the clocks change names Sunday's zone too, the weeks beside it one zone", () => {
  assert.equal(C.zoneLabel("en", "week", "2027-03-22"), "CET (UTC+1), Sun CEST (UTC+2)");
  assert.equal(C.zoneLabel("de", "week", "2027-03-22"), "MEZ (UTC+1), So MESZ (UTC+2)");
  assert.equal(C.zoneLabel("en", "week", "2027-10-25"), "CEST (UTC+2), Sun CET (UTC+1)");
  assert.equal(C.zoneLabel("en", "week", "2027-03-15"), "CET (UTC+1)");
  assert.equal(C.zoneLabel("en", "week", "2027-03-29"), "CEST (UTC+2)");
});

test("zoneLabel: the day the clocks change has the zone of its opening hours", () => {
  assert.equal(C.zoneLabel("en", "day", "2027-03-27"), "CET (UTC+1)");
  assert.equal(C.zoneLabel("en", "day", "2027-03-28"), "CEST (UTC+2)");
  assert.equal(C.zoneLabel("en", "day", "2027-10-30"), "CEST (UTC+2)");
  assert.equal(C.zoneLabel("en", "day", "2027-10-31"), "CET (UTC+1)");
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

const windowFrom10 = { ...data, hours: [10, 23] };
const on = (parts, d = windowFrom10, now = noon, date = "2026-12-22") => lanesOn(date, { ...d, busy: { [date]: parts } }, now);

test("dayModel: a block that starts before the window is drawn from the window and keeps its real times", () => {
  assert.deepEqual(on([["09:30", "12:30", 0]]), [[span(600, 750, 570, 750)], []]);
});

test("dayModel: today the block is drawn from now and still has its real times", () => {
  const eleven = { date: "2026-12-22", minutes: 11 * 60 };
  assert.deepEqual(on([["09:30", "12:30", 0]], windowFrom10, eleven), [[span(660, 750, 570, 750)], []]);
});

test("dayModel: today a block that ended before now is not drawn", () => {
  const one = { date: "2026-12-22", minutes: 13 * 60 };
  assert.deepEqual(on([["09:30", "12:30", 0]], windowFrom10, one), [[], []]);
});

test("dayModel: items that overlap only outside the window are one block with the real times of both", () => {
  assert.deepEqual(on([["08:00", "10:30", 0], ["09:00", "11:00", 0]]), [[span(600, 660, 480, 660)], []]);
});

test("dayModel: items that touch at the window's edge stay apart, and the one outside is not drawn", () => {
  assert.deepEqual(on([["09:00", "10:00", 0], ["10:00", "11:00", 0]]), [[span(600, 660)], []]);
});

test("dayModel: an item that ends where the window ends, or starts where it ends, is not drawn", () => {
  assert.deepEqual(on([["08:00", "10:00", 0], ["23:00", "24:00", 0]]), [[], []]);
});

test("dayModel: an item whose real times are invalid is skipped, whatever the window", () => {
  // The unparsable item would void the valid block if it got in; inverted and empty ones are dropped by the cut
  // either way.
  const parts = [["12:00", "11:00", 0], ["12:00", "12:00", 0], ["11:00", "x", 0], ["10:30", "13:00", 0]];
  assert.deepEqual(on(parts), [[span(630, 780)], []]);
});

test("dayModel: a block that runs past the window's end is cut there and says its real end", () => {
  assert.deepEqual(on([["22:00", "24:00", 0]]), [[span(1320, 1380, 1320, 1440)], []]);
});

// Rest days (ADR 0028). 2026-12-21, "today" at noon, is a Monday; 2026-12-28 the Monday after it.
const mondays = {
  ...data,
  rest: [0],
  busy: {
    "2026-12-21": [["09:30", "14:30", 0]],
    "2026-12-28": [["10:00", "12:00", 0], ["13:00", "14:00", 1]],
    "2026-12-29": [["10:00", "12:00", 0]],
  },
};
const restOn = (date, now = noon, d = mondays) => plain(C.dayModel(date, d, now));
const at = (hours, minutes = 0) => ({ date: "2026-12-21", minutes: hours * 60 + minutes });

test("dayModel: a later rest day is one part over the hours, with every lane empty whatever busy holds", () => {
  const model = restOn("2026-12-28");
  assert.equal(model.state, "open");
  assert.equal(model.pastUntil, 7 * 60);
  assert.deepEqual(model.rest, { from: 7 * 60, until: 23 * 60 });
  assert.deepEqual(model.lanes, [[], []]);
});

test("dayModel: today's rest day before the hours is the whole window", () => {
  assert.deepEqual(restOn("2026-12-21", at(3)).rest, { from: 7 * 60, until: 23 * 60 });
});

test("dayModel: today's rest day is cut at now and has no lane blocks", () => {
  const model = restOn("2026-12-21");
  assert.deepEqual(model.rest, { from: 12 * 60, until: 23 * 60 });
  assert.equal(model.pastUntil, 12 * 60);
  assert.deepEqual(model.lanes, [[], []]);
});

test("dayModel: today's rest day after the hours has no part", () => {
  const model = restOn("2026-12-21", at(23));
  assert.equal(model.rest, null);
});

test("dayModel: a past rest weekday is past, without a rest part", () => {
  const model = restOn("2026-12-14");
  assert.equal(model.state, "past");
  assert.equal(model.rest, null);
});

test("dayModel: a rest weekday outside from..until is without data and has no rest part", () => {
  for (const [date, d] of [["2027-12-27", mondays], ["2026-12-28", { ...mondays, from: "2026-12-29" }]]) {
    const model = restOn(date, noon, d);
    assert.equal(model.state, "nodata", date);
    assert.equal(model.rest, null, date);
  }
});

test("dayModel: a weekday that is not in rest keeps its blocks and has no rest part", () => {
  const model = restOn("2026-12-29");
  assert.equal(model.rest, null);
  assert.deepEqual(model.lanes, [[span(600, 720)], []]);
});

test("dayModel: a file without rest has no rest part", () => {
  const model = restOn("2026-12-28", noon, { ...mondays, rest: undefined });
  assert.equal(model.rest, null);
  assert.equal(model.lanes[0].length, 1);
});
