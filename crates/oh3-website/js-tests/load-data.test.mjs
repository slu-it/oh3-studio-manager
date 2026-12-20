import test from "node:test";
import assert from "node:assert/strict";
import { load, C } from "./load.mjs";

const good = { version: 1, from: "2026-12-20", until: "2027-12-20", hours: [7, 23], busy: {} };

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

test("loadCalendar: a failed request, a bad status and a broken JSON all reject", async () => {
  const failures = [
    async () => { throw new Error("offline"); },
    async () => new Response("", { status: 404 }),
    async () => ({ ok: true, json: async () => { throw new SyntaxError("bad"); } }),
    async () => ({ ok: true, json: async () => ({ version: 2, from: "2026-12-20", until: "2027-12-20", hours: [7, 23], busy: {} }) }),
  ];
  for (const fakeFetch of failures) {
    await assert.rejects(load({ fetch: fakeFetch }).loadCalendar("a.json"));
  }
});

test("isValid: the shape of the JSON", () => {
  assert.equal(C.isValid(good), true);
  assert.equal(C.isValid(null), false);
  assert.equal(C.isValid({ ...good, version: 2 }), false);
  assert.equal(C.isValid({ ...good, from: "20.12.2026" }), false);
  assert.equal(C.isValid({ ...good, until: 5 }), false);
  assert.equal(C.isValid({ ...good, hours: [7] }), false);
  assert.equal(C.isValid({ ...good, hours: [23, 7] }), false);
  assert.equal(C.isValid({ ...good, hours: [7, 25] }), false);
  assert.equal(C.isValid({ ...good, hours: [7.5, 23] }), false);
  assert.equal(C.isValid({ ...good, busy: null }), false);
  assert.equal(C.isValid({ ...good, busy: [] }), false);
});
