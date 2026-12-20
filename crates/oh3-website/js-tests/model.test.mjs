import test from "node:test";
import assert from "node:assert/strict";
import { C, plain } from "./load.mjs";

const data = {
  version: 2,
  studios: ["Studio 1", "Studio 2"],
  from: "2026-12-20",
  until: "2027-12-20",
  hours: [7, 23],
  busy: {
    "2026-12-21": [["06:00", "08:00", [0]], ["09:30", "12:30", [0]], ["22:00", "24:00", [0]]],
    "2026-12-22": [["05:00", "06:30", [0]], ["23:00", "24:00", [0]]],
    "2026-12-24": [["06:00", "08:00", [0]], ["22:00", "24:00", [0]]],
  },
};
const noon = { date: "2026-12-21", minutes: 12 * 60 };

test("dayModel: an earlier day is past and shows no blocks", () => {
  const model = plain(C.dayModel("2026-12-20", data, noon));
  assert.equal(model.state, "past");
  assert.deepEqual(model.blocks, []);
});

test("dayModel: today is shaded up to now and shows only the busy time after now", () => {
  const model = plain(C.dayModel("2026-12-21", data, noon));
  assert.equal(model.state, "open");
  assert.equal(model.pastUntil, 12 * 60);
  // 06:00-08:00 is before the hours and before now, 09:30-12:30 is clipped to now, 22:00-24:00 to the hours.
  assert.deepEqual(model.blocks, [{ from: 12 * 60, until: 12 * 60 + 30, studios: [0] }, { from: 22 * 60, until: 23 * 60, studios: [0] }]);
});

test("dayModel: today before the hours has no shading, after them it is all shaded", () => {
  assert.equal(C.dayModel("2026-12-21", data, { date: "2026-12-21", minutes: 3 * 60 }).pastUntil, 7 * 60);
  const late = plain(C.dayModel("2026-12-21", data, { date: "2026-12-21", minutes: 23 * 60 + 30 }));
  assert.equal(late.pastUntil, 23 * 60);
  assert.deepEqual(late.blocks, []);
});

test("dayModel: a later day clips its blocks to the hours and has no shading", () => {
  const model = plain(C.dayModel("2026-12-24", data, noon));
  assert.equal(model.state, "open");
  assert.equal(model.pastUntil, 7 * 60);
  assert.deepEqual(model.blocks, [{ from: 7 * 60, until: 8 * 60, studios: [0] }, { from: 22 * 60, until: 23 * 60, studios: [0] }]);
  // Before the hours or after them, a block is gone.
  assert.deepEqual(plain(C.dayModel("2026-12-22", data, noon).blocks), []);
});

test("dayModel: a free day is open without blocks", () => {
  const model = plain(C.dayModel("2026-12-23", data, noon));
  assert.equal(model.state, "open");
  assert.deepEqual(model.blocks, []);
});

test("dayModel: a block a minute in the window stays, one touching its edge goes", () => {
  const edge = { ...data, busy: { "2026-12-22": [["06:00", "07:00", [0]], ["22:59", "24:00", [0]], ["23:00", "24:00", [0]]] } };
  assert.deepEqual(plain(C.dayModel("2026-12-22", edge, noon).blocks), [{ from: 22 * 60 + 59, until: 23 * 60, studios: [0] }]);
});

test("dayModel: days outside from..until are without data", () => {
  assert.equal(C.dayModel("2027-12-21", data, noon).state, "nodata");
  assert.equal(C.dayModel("2027-12-20", data, noon).state, "open");
  assert.equal(C.dayModel("2026-12-21", { ...data, from: "2026-12-22" }, noon).state, "nodata");
});

test("dayModel: an unparsable part is skipped", () => {
  const odd = { ...data, busy: { "2026-12-22": [["x", "y", [0]], ["10:00", "11:00", [0]]] } };
  assert.deepEqual(plain(C.dayModel("2026-12-22", odd, noon).blocks), [{ from: 600, until: 660, studios: [0] }]);
});

test("dayModel: a part carries the indices of its studios in the file's order", () => {
  const both = { ...data, busy: { "2026-12-22": [["10:00", "11:00", [0]], ["11:00", "12:00", [0, 1]], ["12:00", "13:00", [1]]] } };
  const blocks = plain(C.dayModel("2026-12-22", both, noon).blocks);
  assert.deepEqual(blocks.map((block) => block.studios), [[0], [0, 1], [1]]);
});

test("dayModel: indices outside the studios list, repeated or not whole numbers are dropped, and a part left without any is skipped", () => {
  const odd = {
    ...data,
    busy: {
      "2026-12-22": [
        ["10:00", "11:00", [1, 2, -1]],
        ["11:00", "12:00", [0, 0, 1]],
        ["12:00", "13:00", [2]],
        ["13:00", "14:00", [0.5, "0"]],
        ["14:00", "15:00"],
        ["15:00", "16:00", "0"],
        ["16:00", "17:00", []],
      ],
    },
  };
  const blocks = plain(C.dayModel("2026-12-22", odd, noon).blocks);
  assert.deepEqual(blocks, [
    { from: 600, until: 660, studios: [1] },
    { from: 660, until: 720, studios: [0, 1] },
  ]);
});

test("blockGeometry: top and height in percent of the hours window", () => {
  const geometry = plain(C.blockGeometry({ from: 7 * 60, until: 15 * 60 }, [7, 23]));
  assert.deepEqual(geometry, { top: 0, height: 50 });
  assert.deepEqual(plain(C.blockGeometry({ from: 19 * 60, until: 23 * 60 }, [7, 23])), { top: 75, height: 25 });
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
