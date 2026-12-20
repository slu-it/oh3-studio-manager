import test from "node:test";
import assert from "node:assert/strict";
import { C } from "./load.mjs";

const today = "2026-12-23"; // a Wednesday
const until = "2027-12-23";

test("normalize: the day view stays within today..until", () => {
  assert.equal(C.normalize("day", "2026-12-01", today, until), today);
  assert.equal(C.normalize("day", "2026-12-23", today, until), today);
  assert.equal(C.normalize("day", "2027-05-05", today, until), "2027-05-05");
  assert.equal(C.normalize("day", "2027-12-23", today, until), until);
  assert.equal(C.normalize("day", "2028-01-01", today, until), until);
});

test("normalize: the week view is a Monday within this week..the week of until", () => {
  assert.equal(C.normalize("week", "2026-12-23", today, until), "2026-12-21");
  assert.equal(C.normalize("week", "2026-12-01", today, until), "2026-12-21");
  assert.equal(C.normalize("week", "2027-05-05", today, until), "2027-05-03");
  assert.equal(C.normalize("week", "2028-01-01", today, until), "2027-12-20"); // until is a Thursday
});

test("normalize: week to day on the current week lands on today, on a later week on its Monday", () => {
  const week = C.normalize("week", today, today, until);
  assert.equal(C.normalize("day", week, today, until), today);
  assert.equal(C.normalize("day", "2026-12-28", today, until), "2026-12-28");
});

test("normalize: an until in the past does not invert the limits", () => {
  assert.equal(C.normalize("day", "2027-01-01", "2027-01-05", "2027-01-03"), "2027-01-05");
  assert.equal(C.normalize("day", "2027-01-10", "2027-01-05", "2027-01-03"), "2027-01-05");
  assert.equal(C.normalize("week", "2027-01-20", "2027-01-05", "2027-01-03"), "2027-01-04");
});

test("canGoBack: not before today, not before this week", () => {
  assert.equal(C.canGoBack("day", today, today), false);
  assert.equal(C.canGoBack("day", "2026-12-24", today), true);
  assert.equal(C.canGoBack("week", "2026-12-21", today), false);
  assert.equal(C.canGoBack("week", "2026-12-28", today), true);
});

test("canGoForward: not beyond until, in the week view not beyond the week of until", () => {
  assert.equal(C.canGoForward("day", "2027-12-22", until), true);
  assert.equal(C.canGoForward("day", until, until), false);
  assert.equal(C.canGoForward("week", "2027-12-13", until), true);
  assert.equal(C.canGoForward("week", "2027-12-20", until), false);
});

test("step: one day or one week, held at the limits", () => {
  assert.equal(C.step("day", today, 1, today, until), "2026-12-24");
  assert.equal(C.step("day", today, -1, today, until), today);
  assert.equal(C.step("day", until, 1, today, until), until);
  assert.equal(C.step("week", "2026-12-21", 1, today, until), "2026-12-28");
  assert.equal(C.step("week", "2026-12-21", -1, today, until), "2026-12-21");
  assert.equal(C.step("week", "2027-12-20", 1, today, until), "2027-12-20");
  assert.equal(C.step("week", "2026-12-28", -1, today, until), "2026-12-21");
});
