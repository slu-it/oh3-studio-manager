import test from "node:test";
import assert from "node:assert/strict";
import { load, C } from "./load.mjs";

const studio = (name, color = "#ff9500", text = "#000000") => ({ name, color, text });
const good = { version: 3, from: "2026-12-20", until: "2027-12-20", hours: [7, 23], studios: [studio("Studio 1")], busy: {} };

test("loadCalendar: fetches the name with ?t=<now> and cache no-store", async () => {
  const calls = [];
  const fakeFetch = async (url, options) => {
    calls.push([url, options]);
    return new Response(JSON.stringify(good));
  };
  const calendar = load({ fetch: fakeFetch });
  const data = await calendar.loadCalendar("studio-x.json");
  assert.equal(calls.length, 1);
  assert.match(calls[0][0], /^studio-x\.json\?t=\d+$/);
  assert.equal(calls[0][1].cache, "no-store");
  assert.equal(data.from, "2026-12-20");
});

test("loadCalendar: the query is the clock in milliseconds", async () => {
  let url = "";
  const calendar = load({ fetch: async (u) => ((url = u), { ok: true, json: async () => good }) });
  const before = Date.now();
  await calendar.loadCalendar("a.json");
  const stamp = Number(url.split("?t=")[1]);
  assert.ok(stamp >= before && stamp <= Date.now(), url);
});

test("loadCalendar: a failed request, a bad status, a broken JSON and a version 2 file all reject", async () => {
  const failures = [
    async () => { throw new Error("offline"); },
    async () => new Response("", { status: 404 }),
    async () => ({ ok: true, json: async () => { throw new SyntaxError("bad"); } }),
    async () => ({ ok: true, json: async () => ({ ...good, version: 2, studios: ["Studio 1"] }) }),
  ];
  for (const fakeFetch of failures) {
    await assert.rejects(load({ fetch: fakeFetch }).loadCalendar("a.json"));
  }
});

test("isValid: only version 3", () => {
  assert.equal(C.isValid(good), true);
  for (const version of [1, 2, 4, "3", undefined]) {
    assert.equal(C.isValid({ ...good, version }), false, String(version));
  }
});

test("isValid: the shape of the JSON", () => {
  assert.equal(C.isValid(null), false);
  assert.equal(C.isValid({ ...good, studios: [] }), true, "no studios is a valid file");
  assert.equal(C.isValid({ ...good, studios: [studio("A"), studio("B", "#007aff", "#ffffff")] }), true);
  assert.equal(C.isValid({ ...good, studios: undefined }), false);
  assert.equal(C.isValid({ ...good, studios: "Studio 1" }), false);
  assert.equal(C.isValid({ ...good, studios: { 0: studio("A"), length: 1 } }), false);
  assert.equal(C.isValid({ ...good, from: "20.12.2026" }), false);
  assert.equal(C.isValid({ ...good, until: 5 }), false);
  assert.equal(C.isValid({ ...good, hours: [7] }), false);
  assert.equal(C.isValid({ ...good, hours: [23, 7] }), false);
  assert.equal(C.isValid({ ...good, hours: [7, 25] }), false);
  assert.equal(C.isValid({ ...good, hours: [7.5, 23] }), false);
  assert.equal(C.isValid({ ...good, busy: null }), false);
  assert.equal(C.isValid({ ...good, busy: [] }), false);
});

test("isValid: busy holds a list per day", () => {
  assert.equal(C.isValid({ ...good, busy: { "2026-12-21": [] } }), true);
  for (const day of [null, 5, "x", {}, { length: 0 }]) {
    assert.equal(C.isValid({ ...good, busy: { "2026-12-21": [], "2026-12-22": day } }), false, JSON.stringify(day));
  }
});

test("isValid: a studio is an object with a name and two #rrggbb colours", () => {
  const bad = [
    "Studio 1", // a version 2 name
    null,
    [],
    { color: "#ff9500", text: "#000000" },
    { name: 5, color: "#ff9500", text: "#000000" },
    { name: "A", text: "#000000" },
    { name: "A", color: "#ff9500" },
    { name: "A", color: "red", text: "#000000" },
    { name: "A", color: "#fff", text: "#000000" },
    { name: "A", color: "url(x)", text: "#000000" },
    { name: "A", color: "#ff9500", text: "black" },
    { name: "A", color: "#ff9500", text: "#000" },
    { name: "A", color: "#ff9500;x:y", text: "#000000" },
  ];
  for (const one of bad) {
    assert.equal(C.isValid({ ...good, studios: [studio("B"), one] }), false, JSON.stringify(one));
  }
});

test("isValid: rest is missing or a list of whole weekday numbers 0 to 6", () => {
  for (const rest of [undefined, [], [0, 6]]) {
    assert.equal(C.isValid({ ...good, rest }), true, JSON.stringify(rest));
  }
  for (const rest of [null, "0", {}, [7], [-1], [1.5], ["0"]]) {
    assert.equal(C.isValid({ ...good, rest }), false, JSON.stringify(rest));
  }
});
