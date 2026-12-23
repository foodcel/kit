// Only what could lie silently: a page that looks alive when nobody works, a yes that hits something the owner did not
// see, and a big day that is read slowly, twice or not to its end.
import assert from "node:assert/strict";
import { appendFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test, type TestContext } from "node:test";
import { Day, live, respond } from "./core.ts";

const NOW = Date.now();
function home(t: TestContext) {
  const dir = mkdtempSync(join(tmpdir(), "kit-board-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  mkdirSync(join(dir, "line"));
  const job = (n: number, sent: number, asks?: object) => {
    mkdirSync(join(dir, "jobs", String(n)), { recursive: true });
    writeFileSync(join(dir, "jobs", String(n), "call.json"), JSON.stringify({ chat: "thr_a", title: `job ${n}`, sent }));
    if (asks) writeFileSync(join(dir, "jobs", String(n), "asks"), JSON.stringify(asks));
    writeFileSync(join(dir, "line", String(n)), "");
  };
  const says = (at: number, more = {}) => writeFileSync(join(dir, "now.json"), JSON.stringify({ at, studios: [{ state: "plays", job: 1, since: at, gb: 1, cpu: 1 }], waiting: [], trouble: [], ...more }));
  return { dir, job, says, has: (n: number, f: string) => existsSync(join(dir, "jobs", String(n), f)) };
}

test("an old now.json while jobs wait is said, and its Studios are not shown as running", async (t) => {
  const h = home(t);
  h.job(1, NOW - 60_000);
  h.says(NOW - 2000);
  assert.deepEqual([(await live(h.dir, NOW)).stale, (await live(h.dir, NOW)).running.length], [null, 1]);
  h.says(NOW - 11_000);
  const l = await live(h.dir, NOW);
  assert.deepEqual([l.stale, l.running.length, l.waiting.length, l.studios], [NOW - 11_000, 0, 1, null]);
  rmSync(join(h.dir, "now.json"));
  assert.equal((await live(h.dir, NOW)).stale, 0, "never written counts too");
  writeFileSync(join(h.dir, "pause"), "");
  assert.equal((await live(h.dir, NOW)).stale, null, "his own pause is no trouble");
});

test("nobody works and nothing waits: no alarm, also for a job sent just now or one that waits for him", async (t) => {
  const h = home(t);
  h.says(NOW - 3_600_000);
  h.job(2, NOW - 3000);
  h.job(3, NOW - 900_000, { what: "publish", place: 5, say: "", file: "f" });
  const l = await live(h.dir, NOW);
  assert.deepEqual([l.stale, l.running.length, l.asks.map((a) => a.job)], [null, 0, [3]]);
});

test("a job the hub does not name shows as waiting", async (t) => {
  const h = home(t);
  h.job(1, NOW - 60_000); h.job(2, NOW - 60_000);
  h.says(NOW);
  assert.deepEqual((await live(h.dir, NOW)).waiting.map((w) => w.job), [2]);
});

test("a yes counts once, for exactly the job, the place and the file he was shown", (t) => {
  const h = home(t), shown = { what: "publish", place: 5, file: "f1" };
  h.job(1, NOW, { ...shown, say: "" }); h.job(2, NOW, { ...shown, say: "", place: 6 }); h.job(3, NOW);
  assert.throws(() => respond(h.dir, 2, "yes", shown), /something else/);
  assert.throws(() => respond(h.dir, 1, "yes", { ...shown, file: "f0" }), /something else/);
  assert.throws(() => respond(h.dir, 1, "yes", { ...shown, what: "cloud" }), /something else/);
  assert.throws(() => respond(h.dir, 3, "yes", shown), /no longer asks/);
  assert.ok(![1, 2, 3].some((n) => h.has(n, "yes")), "nothing was written");
  respond(h.dir, 1, "yes", shown);
  assert.equal(readFileSync(join(h.dir, "jobs/1/yes"), "utf8"), "f1");
  assert.throws(() => respond(h.dir, 1, "no", shown), /already/);
  assert.ok(!h.has(1, "no") && !h.has(2, "yes"));
});

test("a day of 30,000 lines is read in under a second, then only its new end, and no half line", async (t) => {
  const h = home(t), file = join(h.dir, "day.jsonl");
  const line = (job: number) => `${JSON.stringify({ job, chat: `thr_${job % 16}`, cwd: "C:/x", title: `t${job % 50} é`, place: "Town.rbxl", verdict: job % 20 ? "OK" : "FAIL", why: `line ${job}`, sent: NOW - 9000, began: NOW - 8000, ended: NOW, tries: 1, gb: 1.3, cpu_s: 4.1, world: "game" })}\n`;
  writeFileSync(file, Array.from({ length: 30_000 }, (_, i) => line(i + 1)).join(""));
  const day = new Day(file), from = performance.now();
  await day.read();
  const first = performance.now() - from;
  assert.deepEqual([day.done, day.errors.size, day.unread], [30_000, 1, 0]);
  assert.ok(first < 1000, `${first} ms`);
  const [half, rest] = [line(30_001).slice(0, 40), line(30_001).slice(40)];
  appendFileSync(file, half);
  await day.read();
  assert.equal(day.done, 30_000);
  appendFileSync(file, rest + line(30_002));
  const again = performance.now();
  await Promise.all([day.read(), day.read()]);
  assert.deepEqual([day.done, day.unread], [30_002, 0]);
  assert.ok(performance.now() - again < first / 4, "the whole day was read again");
  t.diagnostic(`first ${first.toFixed(0)} ms, the new end ${(performance.now() - again).toFixed(1)} ms`);
});
