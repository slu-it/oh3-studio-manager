import test from "node:test";
import assert from "node:assert/strict";
import { Y, plain } from "./load.mjs";

const item = (from, until, studio = 0) => ({ from, until, studio });
const span = (from, until) => ({ from, until });
const merged = (items) => plain(Y.mergeLane(items));

test("mergeLane: an empty day has no blocks", () => {
  assert.deepEqual(merged([]), []);
});

test("mergeLane: two overlapping items are one block", () => {
  assert.deepEqual(merged([item(600, 720), item(660, 780)]), [span(600, 780)]);
});

test("mergeLane: items that only touch stay two blocks", () => {
  assert.deepEqual(merged([item(600, 720), item(720, 780)]), [span(600, 720), span(720, 780)]);
});

test("mergeLane: an item inside another is one block", () => {
  assert.deepEqual(merged([item(600, 900), item(660, 720)]), [span(600, 900)]);
});

test("mergeLane: a chain of three overlaps is one block", () => {
  assert.deepEqual(merged([item(600, 700), item(690, 800), item(790, 900)]), [span(600, 900)]);
});

test("mergeLane: a chain where a later item is contained keeps the longest end", () => {
  assert.deepEqual(merged([item(600, 900), item(610, 620), item(630, 640)]), [span(600, 900)]);
});

test("mergeLane: unsorted input gives the same blocks, sorted", () => {
  assert.deepEqual(merged([item(900, 960), item(660, 780), item(600, 700), item(720, 720 + 60)]), [span(600, 780), span(900, 960)]);
});

test("mergeLane: items with the same start merge to the longer end", () => {
  assert.deepEqual(merged([item(600, 660), item(600, 720)]), [span(600, 720)]);
});

test("mergeLane: the input is left as it was", () => {
  const items = [item(660, 780), item(600, 700)];
  Y.mergeLane(items);
  assert.deepEqual(plain(items), [item(660, 780), item(600, 700)]);
});

test("lanesOf: one lane per studio in the file's order, a studio without items has an empty lane", () => {
  const lanes = plain(Y.lanesOf([item(600, 660, 2), item(700, 760, 0)], 3));
  assert.deepEqual(lanes, [[span(700, 760)], [], [span(600, 660)]]);
});

test("lanesOf: items of two studios that overlap never merge", () => {
  const lanes = plain(Y.lanesOf([item(600, 720, 0), item(660, 780, 1), item(700, 800, 0)], 2));
  assert.deepEqual(lanes, [[span(600, 800)], [span(660, 780)]]);
});

test("lanesOf: no items gives empty lanes, no studios gives no lanes", () => {
  assert.deepEqual(plain(Y.lanesOf([], 2)), [[], []]);
  assert.deepEqual(plain(Y.lanesOf([], 0)), []);
});

const studios = [
  { name: "Studio 1", color: "#ff9500", text: "#000000" },
  { name: "Studio 2", color: "#007aff", text: "#ffffff" },
];

test("kindOf: more than one studio is the combined calendar, one is a studio's own", () => {
  assert.equal(Y.kindOf({ studios }), "combined");
  assert.equal(Y.kindOf({ studios: studios.slice(0, 1) }), "own");
});

test("legendItems: every studio's name and colour, in the file's order", () => {
  assert.deepEqual(plain(Y.legendItems({ studios })), [
    { name: "Studio 1", color: "#ff9500" },
    { name: "Studio 2", color: "#007aff" },
  ]);
});

test("isColour: only #rrggbb in any case", () => {
  for (const good of ["#ff9500", "#007AFF", "#000000", "#abcdef"]) {
    assert.equal(Y.isColour(good), true, good);
  }
  for (const bad of ["red", "#fff", "url(x)", "#ff9500;x", "#ff95000", "#gg0000", " #ff9500", "#ff9500\n", "", 5, null, undefined]) {
    assert.equal(Y.isColour(bad), false, String(bad));
  }
});
