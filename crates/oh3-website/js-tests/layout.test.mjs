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

test("paint: a valid colour is set as a style property, anything else never reaches a style", () => {
  const set = [];
  const node = { style: { setProperty: (name, value) => set.push([name, value]) } };
  Y.paint(node, "background-color", "#ff9500");
  for (const bad of ["red", "#fff", "url(x)", "#ff9500;color:red", undefined]) {
    Y.paint(node, "background-color", bad);
  }
  assert.deepEqual(set, [["background-color", "#ff9500"]]);
});

test("lanesOf: an item whose studio is not one of the file's, or no whole number, is in no lane", () => {
  const odd = [item(600, 660, 2), item(600, 660, -1), item(600, 660, 0.5), item(600, 660, "0"), { from: 600, until: 660 }, item(700, 760, 1)];
  assert.deepEqual(plain(Y.lanesOf(odd, 2)), [[], [span(700, 760)]]);
});

test("showsText: the combined calendar's week view has no text in its blocks, every other view has", () => {
  assert.equal(Y.showsText({ studios }, "week"), false);
  assert.equal(Y.showsText({ studios }, "day"), true);
  assert.equal(Y.showsText({ studios: studios.slice(0, 1) }, "week"), true);
  assert.equal(Y.showsText({ studios: studios.slice(0, 1) }, "day"), true);
});

test("hasLaneHeads: only the combined calendar's day view", () => {
  assert.equal(Y.hasLaneHeads({ studios }, "day"), true);
  assert.equal(Y.hasLaneHeads({ studios }, "week"), false);
  assert.equal(Y.hasLaneHeads({ studios: studios.slice(0, 1) }, "day"), false);
});

const lane = (...blocks) => blocks.map(([from, until]) => span(from, until));

test("cutLanes: a block is cut to the window and keeps its real times", () => {
  const cut = plain(Y.cutLanes([lane([570, 750]), lane([1300, 1440])], 600, 1380));
  assert.deepEqual(cut, [
    [{ from: 600, until: 750, real: { from: 570, until: 750 } }],
    [{ from: 1300, until: 1380, real: { from: 1300, until: 1440 } }],
  ]);
});

test("cutLanes: a block with nothing left in the window is dropped, a minute is enough to stay", () => {
  assert.deepEqual(plain(Y.cutLanes([lane([540, 600], [1380, 1440], [599, 601])], 600, 1380)), [
    [{ from: 600, until: 601, real: { from: 599, until: 601 } }],
  ]);
});

test("cutLanes: the input is left as it was", () => {
  const lanes = [lane([570, 750])];
  Y.cutLanes(lanes, 600, 700);
  assert.deepEqual(plain(lanes), [lane([570, 750])]);
});
