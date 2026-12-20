import test from "node:test";
import assert from "node:assert/strict";
import { C, plain } from "./load.mjs";

const at = (iso) => new Date(iso);

test("berlinNow: winter is UTC+1, summer UTC+2", () => {
  assert.deepEqual(plain(C.berlinNow(at("2026-12-20T10:30:00Z"))), { date: "2026-12-20", minutes: 11 * 60 + 30 });
  assert.deepEqual(plain(C.berlinNow(at("2026-07-01T10:30:00Z"))), { date: "2026-07-01", minutes: 12 * 60 + 30 });
});

test("berlinNow: 23:30 on the 20th at UTC-8 is the next morning in Berlin", () => {
  const instant = at("2026-12-20T23:30:00-08:00"); // 07:30 UTC on the 21st
  assert.deepEqual(plain(C.berlinNow(instant)), { date: "2026-12-21", minutes: 8 * 60 + 30 });
});

test("berlinNow: around midnight the date turns with Berlin's midnight", () => {
  assert.deepEqual(plain(C.berlinNow(at("2026-12-20T22:59:00Z"))), { date: "2026-12-20", minutes: 23 * 60 + 59 });
  assert.deepEqual(plain(C.berlinNow(at("2026-12-20T23:00:00Z"))), { date: "2026-12-21", minutes: 0 });
  assert.deepEqual(plain(C.berlinNow(at("2026-12-20T23:01:00Z"))), { date: "2026-12-21", minutes: 1 });
  assert.deepEqual(plain(C.berlinNow(at("2026-07-01T21:59:00Z"))), { date: "2026-07-01", minutes: 23 * 60 + 59 });
  assert.deepEqual(plain(C.berlinNow(at("2026-07-01T22:00:00Z"))), { date: "2026-07-02", minutes: 0 });
});

test("berlinNow: around the spring-forward switch (2027-03-28, 02:00 becomes 03:00)", () => {
  assert.deepEqual(plain(C.berlinNow(at("2027-03-28T00:59:00Z"))), { date: "2027-03-28", minutes: 60 + 59 });
  assert.deepEqual(plain(C.berlinNow(at("2027-03-28T01:00:00Z"))), { date: "2027-03-28", minutes: 3 * 60 });
});

test("berlinNow: around the fall-back switch (2026-10-25, 03:00 becomes 02:00)", () => {
  assert.deepEqual(plain(C.berlinNow(at("2026-10-24T23:59:00Z"))), { date: "2026-10-25", minutes: 119 });
  assert.deepEqual(plain(C.berlinNow(at("2026-10-25T00:30:00Z"))), { date: "2026-10-25", minutes: 2 * 60 + 30 });
  assert.deepEqual(plain(C.berlinNow(at("2026-10-25T01:30:00Z"))), { date: "2026-10-25", minutes: 2 * 60 + 30 });
  assert.deepEqual(plain(C.berlinNow(at("2026-10-25T02:00:00Z"))), { date: "2026-10-25", minutes: 3 * 60 });
});

test("languageFor: German for tags starting with de, else English", () => {
  for (const tag of ["de", "de-DE", "de-AT", "DE-ch"]) assert.equal(C.languageFor(tag), "de", tag);
  for (const tag of ["en-US", "en", "fr", "fr-DE", "", undefined, null]) assert.equal(C.languageFor(tag), "en", String(tag));
});

test("firstView: week from 600 px, day below", () => {
  assert.equal(C.firstView(599), "day");
  assert.equal(C.firstView(600), "week");
  assert.equal(C.firstView(1280), "week");
  assert.equal(C.firstView(320), "day");
});

test("timeLabel: HH:MM, 24:00 for the end of the day", () => {
  assert.equal(C.timeLabel(0), "00:00");
  assert.equal(C.timeLabel(570), "09:30");
  assert.equal(C.timeLabel(1440), "24:00");
});
