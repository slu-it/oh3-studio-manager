import test from "node:test";
import assert from "node:assert/strict";
import { C } from "./load.mjs";

test("addDays: across months, years, leap days and the DST switches", () => {
  assert.equal(C.addDays("2026-12-31", 1), "2027-01-01");
  assert.equal(C.addDays("2027-01-01", -1), "2026-12-31");
  assert.equal(C.addDays("2028-02-28", 1), "2028-02-29");
  assert.equal(C.addDays("2027-02-28", 1), "2027-03-01");
  assert.equal(C.addDays("2027-03-27", 1), "2027-03-28");
  assert.equal(C.addDays("2027-03-28", 1), "2027-03-29");
  assert.equal(C.addDays("2026-10-25", 7), "2026-11-01");
  assert.equal(C.addDays("2026-12-20", 0), "2026-12-20");
});

test("mondayOf: the Monday of the week, a Sunday belongs to the week before", () => {
  assert.equal(C.mondayOf("2026-12-21"), "2026-12-21"); // Monday
  assert.equal(C.mondayOf("2026-12-20"), "2026-12-14"); // Sunday
  assert.equal(C.mondayOf("2026-12-23"), "2026-12-21");
  assert.equal(C.mondayOf("2027-01-01"), "2026-12-28");
});

test("weekdayIndex: Monday is 0, Sunday is 6", () => {
  assert.equal(C.weekdayIndex("2026-12-21"), 0);
  assert.equal(C.weekdayIndex("2026-12-27"), 6);
});

test("visibleDays: one day, or the seven days from Monday", () => {
  assert.deepEqual([...C.visibleDays("day", "2026-12-23")], ["2026-12-23"]);
  assert.deepEqual([...C.visibleDays("week", "2026-12-23")], [
    "2026-12-21", "2026-12-22", "2026-12-23", "2026-12-24", "2026-12-25", "2026-12-26", "2026-12-27",
  ]);
});
