import test from "node:test";
import assert from "node:assert/strict";
import { C, L } from "./load.mjs";

test("blockText: the studio's name and 'belegt' / 'booked'", () => {
  assert.equal(L.blockText("de", "Studio 1"), "Studio 1 belegt");
  assert.equal(L.blockText("en", "Studio 3"), "Studio 3 booked");
});

test("blockText: the name is text as it is, with no escaping of any kind", () => {
  assert.equal(L.blockText("en", "<b>x</b> & \"q\""), "<b>x</b> & \"q\" booked");
});

test("blockLabel: the text and the times, the accessible name", () => {
  assert.equal(C.blockLabel("Studio 1 belegt", { from: 600, until: 720 }), "Studio 1 belegt 10:00–12:00");
  assert.equal(C.blockLabel("Studio 2 booked", { from: 1320, until: 1380 }), "Studio 2 booked 22:00–23:00");
});
