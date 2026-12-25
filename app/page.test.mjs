// Every screen of the page with the example's data, without a browser: nothing undefined in it, and each tag closed.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { build } from "./build.mjs";

const home = join(mkdtempSync(join(tmpdir(), "kit-page-")), "home"), here = (f) => join(import.meta.dirname, f), url = "http://127.0.0.1:4187";
execFileSync(process.execPath, [here("../board/example.mjs"), home]);
const host = spawn(process.execPath, [here("look.mjs"), home, "4187"]);
await new Promise((up) => host.stdout.once("data", up));
after(() => { host.kill(); rmSync(join(home, ".."), { recursive: true, force: true }); });

// As much of a browser as the page needs to write its text: `html` is the last thing it wrote.
Uint8Array.fromBase64 ??= (s) => new Uint8Array(Buffer.from(s, "base64"));
let html = "", store = {};
const real = fetch, nothing = { childNodes: [], children: [], focus() {}, closest: () => null };
Object.assign(globalThis, {
  localStorage: { getItem: (k) => store[k] ?? null, setItem: (k, v) => { store[k] = v; } }, innerWidth: 1180, addEventListener() {}, setInterval() {}, matchMedia: () => ({ matches: true }),
  document: { hidden: false, body: nothing, activeElement: nothing, addEventListener() {}, querySelector: () => ({ ...nothing, clientWidth: 1180 }), createElement: () => ({ content: nothing, set innerHTML(v) { html = v; } }) },
  fetch: (path, o) => real(url + path, { ...o, headers: { origin: url } }),
});
const page = build(), script = page.slice(page.indexOf('<script type="module">') + 22, page.lastIndexOf("</script>"));
await import(`data:text/javascript;base64,${Buffer.from(`${script}\nglobalThis.page = { ui, act, tick, draw, l: () => l, day: () => day, measured: (s) => { samples = s; }, ended: (j) => { gone = j; }, hush: (t = 0) => { heard = t; } };`).toString("base64")}`);
const { ui, act, tick, draw, l, day, measured, ended, hush } = globalThis.page;

function whole(name) {
  draw();
  const text = html.replace(/data:image[^"]*/g, "");
  assert.doesNotMatch(text, /undefined|NaN|\[object|Infinity/, name);
  const open = [];
  for (const [, end, tag, self] of text.matchAll(/<(\/?)([a-z][a-z0-9]*)(?:"[^"]*"|[^>"])*?(\/?)>/gi)) if (!self && tag !== "img") end ? assert.equal(open.pop(), tag, name) : open.push(tag);
  assert.deepEqual(open, [], name);
  return text;
}
test("every screen is whole", async () => {
  await tick(); await new Promise((r) => setTimeout(r, 1200)); await tick();
  const job = l().running[0], bad = [...day().runs.values()].find((r) => !r.ok);
  assert.match(whole("list"), /3 running/);
  await act(`job:${job.job}`); await act(`sure:${job.job}`); assert.match(whole("open job"), /Stop now/); await act("close");
  ended([{ ...job, job: 1, ended: Date.now(), run: { ...bad, job: 1, key: job.key } }]); assert.match(whole("its own result"), new RegExp(`data-key="1".*?${bad.why.split(/["']/)[0]}`, "s")); whole("a job that has just ended"); ended([]);
  l().waiting = [1, 2, 3].map((n) => ({ ...job, job: 900 + n, why: "needs 1 more Studio, 0 to give: Studio lets this PC open 12 at most, 12 are open" }));
  ui.open = "for a free Studio"; assert.match(whole("the line"), /3 waiting for a free Studio/);
  for (const v of ["wall", "town"]) { await act(`view:${v}`); whole(v); }
  await act("page:done"); whole("finished"); await act("failing:1"); await act(`job:${bad.job}`); assert.match(whole("a failed job"), /Failed (at|\d+ times)/);
  await act("page:pc"); whole("this PC, new");
  measured(Array.from({ length: 90 }, (_, i) => [new Date().setHours(0, 0, 0, 0) + i * 60_000, 20, 40, 3, 12])); assert.match(whole("this PC"), /Studios 3\.0 GB, other programs 17\.0 GB/); await act("cpu:1"); whole("processor");
  await act(`review:${l().asks[0].job}`); assert.match(whole("the question"), /Players get it at once/); 
  // What the tests say when he is asked: never more than kit knows.
  const { folder, place } = ui.review, mine = () => [...day().runs.values()].filter((r) => r.folder === folder), says = (name) => /class="tests">(.*?)<\/div><\/div>.*?(<button[^>]*data-do="yes".*?<\/button>)/s.exec(whole(name)).slice(1);
  for (const r of mine()) r.ok = true;
  assert.match(says("all pass")[0], /<svg.*No job is failing/); assert.match(says("all pass")[1], /class="yes".*>Publish</);
  const old = mine()[0]; Object.assign(old, { ok: false, failed_at: 1 }); day().published.push({ to: place, at: Date.now(), why: "version 45" });
  assert.match(says("failed before the last publish, and still")[0], /1 job still fails/); assert.match(says("still fails")[1], /class="" .*>Publish anyway</);
  old.ok = true; l().stale = Date.now();
  assert.match(says("kit is silent")[0], /No answer from kit, these results may be old/); assert.doesNotMatch(says("kit is silent")[0], /<svg|No job is failing/); assert.match(says("kit is silent")[1], / disabled>/);
  // The same when nothing else waits: then core.ts has no word for it.
  l().stale = null; hush(); assert.match(says("kit is silent, nothing waits")[1], / disabled>/);
  hush(Date.now() + 60_000); assert.match(says("the clock was set back")[1], / disabled>/);
  await act("back");
  Object.assign(l(), { running: [], waiting: [], asks: [], kept: [], paused: true }); await Promise.resolve(); assert.match(html, /<main/);
});
