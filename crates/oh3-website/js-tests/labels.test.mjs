import test from "node:test";
import assert from "node:assert/strict";
import { C, L, loadLabels } from "./load.mjs";

const three = ["Studio 1", "Studio 2", "Studio 3"];

test("bookedText: one studio's name and 'belegt' / 'booked'", () => {
  assert.equal(L.bookedText("de", three, [0]), "Studio 1 belegt");
  assert.equal(L.bookedText("en", three, [2]), "Studio 3 booked");
});

test("bookedText: two names are joined with the language's conjunction", () => {
  assert.equal(L.bookedText("de", three, [0, 1]), "Studio 1 und Studio 2 belegt");
  assert.equal(L.bookedText("en", three, [0, 2]), "Studio 1 and Studio 3 booked");
});

test("bookedText: three names, a list of the language's format", () => {
  const four = [...three, "Studio 4"];
  assert.equal(L.bookedText("de", four, [0, 1, 2]), "Studio 1, Studio 2 und Studio 3 belegt");
  assert.equal(L.bookedText("en", four, [0, 1, 2]), "Studio 1, Studio 2, and Studio 3 booked");
});

test("bookedText: the names come in the order of the part's indices, not alphabetically", () => {
  assert.equal(L.bookedText("de", ["B", "A", "C"], [0, 1]), "B und A belegt");
});

test("bookedText: every studio of more than one says 'Alle Studios belegt' / 'All studios booked'", () => {
  assert.equal(L.bookedText("de", three, [0, 1, 2]), "Alle Studios belegt");
  assert.equal(L.bookedText("en", three, [0, 1, 2]), "All studios booked");
  assert.equal(L.bookedText("de", ["A", "B"], [0, 1]), "Alle Studios belegt");
});

test("bookedText: a file of one studio never says 'Alle'", () => {
  assert.equal(L.bookedText("de", ["Studio 1"], [0]), "Studio 1 belegt");
  assert.equal(L.bookedText("en", ["Studio 1"], [0]), "Studio 1 booked");
});

test("bookedText: fewer than every studio lists the names", () => {
  assert.equal(L.bookedText("en", ["A", "B", "C"], [1, 2]), "B and C booked");
});

test("bookedText: a name is text as it is, with no escaping of any kind", () => {
  assert.equal(L.bookedText("en", ["<b>x</b> & \"q\""], [0]), "<b>x</b> & \"q\" booked");
});

test("blockLabel: the text and the times, the accessible name", () => {
  assert.equal(C.blockLabel("Studio 1 belegt", { from: 600, until: 720 }), "Studio 1 belegt 10:00–12:00");
  assert.equal(C.blockLabel("All studios booked", { from: 1320, until: 1380 }), "All studios booked 22:00–23:00");
});

// Safari before 14.1 and iOS before 14.5 have no Intl.ListFormat: the text is joined by hand, nothing throws.
const withoutListFormat = loadLabels({ Intl: { DateTimeFormat: Intl.DateTimeFormat } });

test("bookedText: without Intl.ListFormat the names are joined by hand", () => {
  const four = [...three, "Studio 4"];
  assert.equal(withoutListFormat.bookedText("de", four, [0]), "Studio 1 belegt");
  assert.equal(withoutListFormat.bookedText("de", four, [0, 1]), "Studio 1 und Studio 2 belegt");
  assert.equal(withoutListFormat.bookedText("de", four, [0, 1, 2]), "Studio 1, Studio 2 und Studio 3 belegt");
  assert.equal(withoutListFormat.bookedText("en", four, [0, 1]), "Studio 1 and Studio 2 booked");
  assert.equal(withoutListFormat.bookedText("en", four, [0, 1, 2]), "Studio 1, Studio 2 and Studio 3 booked");
  assert.equal(withoutListFormat.bookedText("en", three, [0, 1, 2]), "All studios booked");
});
