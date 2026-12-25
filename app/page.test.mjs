// Every screen of the page with the example's data, without a browser: nothing undefined in it, and each tag closed.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { build } from "./build.mjs";

const home = join(mkdtempSync(join(tmpdir(), "kit-page-")), "home"), here = (f) => join(import.meta.dirname, f), url = "http://127.0.0.1:4187";
execFileSync(process.execPath, [here("../board/example.mjs"), home]);
// The player's folder: kit's files under other jobs' names, and one player that is open but free. Job 40807 is there as here.
const theirs = join(home, "..", "player"), jobs = (n) => join("jobs", String(n)), read = (p) => JSON.parse(readFileSync(p, "utf8"));
for (const n of [40807, 40800]) cpSync(join(home, jobs(n)), join(theirs, jobs(n)), { recursive: true });
for (const d of ["line", "days"]) mkdirSync(join(theirs, d));
writeFileSync(join(theirs, jobs(40807), "call.json"), JSON.stringify({ ...read(join(home, jobs(40807), "call.json")), title: "Buy a slime" }));
writeFileSync(join(theirs, jobs(40807), "shot-2.png"), ""); writeFileSync(join(theirs, jobs(40807), "shot-10.png"), "");
const alive = () => writeFileSync(join(theirs, "now.json"), JSON.stringify({ at: Date.now(), waiting: [], trouble: [], studios: [{ pid: 1, state: "plays", job: 40807, part: "2 of 5: walks to the shop", since: Date.now() - 5000, gb: 1, cpu: 0 }, { pid: 2, state: "empty", since: 0, gb: 1, cpu: 0 }] }));
const host = spawn(process.execPath, [here("look.mjs"), home, "4187"], { env: { ...process.env, KIT_PLAYER_HOME: theirs } });
await new Promise((up) => host.stdout.once("data", up));
after(() => { host.kill(); rmSync(join(home, ".."), { recursive: true, force: true }); });

// As much of a browser as the page needs to write its text: `html` is the last thing it wrote.
Uint8Array.fromBase64 ??= (s) => new Uint8Array(Buffer.from(s, "base64"));
let html = "", store = {};
const real = fetch, nothing = { childNodes: [], children: [], focus() {}, addEventListener() {}, scrollTo() {}, closest: () => null };
Object.assign(globalThis, {
  localStorage: { getItem: (k) => store[k] ?? null, setItem: (k, v) => { store[k] = v; } }, innerWidth: 1180, addEventListener() {}, setInterval() {}, matchMedia: () => ({ matches: true }),
  document: { hidden: false, body: nothing, activeElement: nothing, addEventListener() {}, querySelector: () => ({ ...nothing, clientWidth: 1180 }), createElement: () => ({ content: nothing, set innerHTML(v) { html = v; } }) },
  fetch: (path, o) => real(url + path, { ...o, headers: { origin: url } }),
});
const page = build(), script = page.slice(page.indexOf('<script type="module">') + 22, page.lastIndexOf("</script>"));
await import(`data:text/javascript;base64,${Buffer.from(`${script}\nglobalThis.page = { ui, act, tick, draw, l: () => l, day: () => day, measured: (s) => { samples = s; }, ended: (j) => { gone = j; }, hush: (t = 0) => { heard = t; }, player: () => player, readPlayers: () => reading, opened, jobs };`).toString("base64")}`);
const { ui, act, tick, draw, l, day, measured, ended, hush, player, readPlayers, opened, jobs: read_ } = globalThis.page;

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
  await act(`job:${job.job}`); await act(`sure:${job.job}`); assert.match(whole("open job"), /Its work so far is lost.*Stop now.*Keep running/s); assert.doesNotMatch(whole("open job"), />(Close|Cancel)</); await act("close");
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
  // On a phone: the open job and the question are sheets, and a tab's icon stands over its name.
  globalThis.innerWidth = 393; await act("page:now"); await act("view:list"); await act(`job:${job.job}`); assert.match(whole("a sheet"), /class="shade" data-key="pane"[^>]*data-do="close"><aside class="pane sheet"/); assert.match(html, /<svg[^>]*>.*?<\/svg>Finished</s); await act("close");
  for (const p of ["view:wall", "page:done", "page:pc"]) { await act(p); whole(p); } assert.doesNotMatch(html, /data-do="pause"/);
  await act(`review:${l().asks[0].job}`); whole("the question, a sheet"); await act("back");
  globalThis.innerWidth = 1180; await act("page:now"); await act("view:list");
  Object.assign(l(), { running: [], waiting: [], asks: [], kept: [], paused: true }); await Promise.resolve(); assert.match(html, /<main/);
  assert.match(whole("nothing runs"), /Last finished/); assert.equal(whole("nothing runs").match(/class="job"/g).length, 5);
});

test("the players: their own jobs, however alike the numbers", async () => {
  alive(); await tick(); await readPlayers(); await act("page:player"); await readPlayers();
  const [busy, free] = player().open, wall = whole("the players");
  assert.equal(player().open.length, 2); assert.match(wall, /2 players open/); assert.match(wall, /1 at work/); assert.match(wall, /Buy a slime.*Walks to the shop/s); assert.match(wall, /Player 2.*Open, nothing to do/s); assert.equal(free.job, undefined);
  assert.match(wall, /aria-label="Pause all in the Roblox Player"/);
  player().paused = true; assert.match(whole("the players, paused"), />Paused<.*>2 players open · 1 still at work</s); player().paused = false;
  await act("view:list"); assert.match(whole("the players as a list"), /Open, nothing to do/); assert.equal(ui.view, "list");
  // The job 40807 of kit and that of the player stay two.
  assert.notEqual(busy.job.job, 40807); await act(`job:${busy.job.job}`); await tick();
  assert.equal(ui.page, "player"); assert.equal(opened().title, "Buy a slime"); assert.match(whole("a player's job"), /<h2>Buy a slime<\/h2>.*Step 2 of 5/s); assert.equal(read_.get(busy.job.job).pictures.at(-1), "shot-10.png");
  await act("page:done"); await act(`job:${[...player().runs.values()][0]?.job ?? busy.job.job}`); assert.equal(ui.page, "player"); await act("close");
  // Nobody writes any more: no player is open, and kit's page does not mind.
  player().open = []; assert.match(whole("no player"), /No Roblox Player is open/); assert.doesNotMatch(html, /data-do="pause"/);
});
