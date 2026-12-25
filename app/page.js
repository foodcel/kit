// The page: once a second it reads what goes on (board/core.ts) and draws what has changed. It writes only the owner's own clicks:
// a yes or a no, the pause, a stop.
import { answerFar, ask, bytes, pcDay, readdir, readFile } from "./host.js";
import { Day, dayFile, jobView, live, pause, respond } from "../board/core.ts";

const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const short = (s, n) => (s.length > n ? `${s.slice(0, n - 1)}…` : s), many = (n, one, more = `${one}s`) => `${n.toLocaleString("en")} ${n === 1 ? one : more}`;
const sum = (l, f) => l.reduce((n, x) => n + f(x), 0), MINUTE = 60_000, HOUR = 60 * MINUTE;
const clock = (t) => new Date(t).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" }).toLowerCase(), hour = (h) => `${h % 12 || 12} ${h < 12 || h === 24 ? "am" : "pm"}`;
const span = (ms) => { const s = Math.max(0, Math.round(ms / 1000)); return s < 60 ? `${s} s` : s < 3600 ? `${Math.floor(s / 60)} min` : `${Math.floor(s / 3600)} h ${String(Math.floor((s % 3600) / 60)).padStart(2, "0")} min`; };
const kept = (k, v) => { if (v === undefined) try { return JSON.parse(localStorage.getItem(k)); } catch { return null; } localStorage.setItem(k, JSON.stringify(v)); };

// ---- What the page knows
const ui = { view: kept("view") ?? "list", page: "now", job: null, need: "", review: null, shots: [], open: "", failing: false, only: "", cpu: false, sure: 0, stopping: 0, paused: null, says: "", at: "" };
/** A job that has ended stays so long, to show how: page.html fades it in the last of that time. */
const STAYS = 2500;
let day = null, l = null, gone = [], known = {}, error = "", pc = null, before = null, samples = (kept("load") ?? []).filter((s) => s[0] > Date.now() - 24 * HOUR);
const chats = new Map(kept("chats")), jobs = new Map(), pictures = new Map(), broken = new Set();
const OTHER = "Other";
/** What he calls things: the chat's name and its project in Cloudroom. A chat it does not know has no name, and its jobs stand under "Other". */
const nameOf = (id) => chats.get(id)?.title ?? "", gameOf = (id) => chats.get(id)?.game || OTHER, from = (j) => line(gameOf(j.chat) === OTHER ? "" : gameOf(j.chat), nameOf(j.chat));
const inOrder = (a, b) => (a === OTHER) - (b === OTHER) || a.localeCompare(b, "en", { numeric: true });

/** This PC, every 10 s, and one point a minute for the graph: [when, GB in use, % busy, GB of the Studios, % of the Studios]. */
async function measure(now) {
  if (pc?.cpu >= 0 && now - pc.at < 10_000) return;
  const p = await ask("pc"), cpu = before && p.all > before.all ? ((p.busy - before.busy) / (p.all - before.all)) * 100 : (pc?.cpu ?? -1);
  before = p; pc = { at: now, total: p.total, used: p.total - p.free, cpu, cores: p.cores };
  const last = samples.at(-1)?.[0] ?? 0;
  if (cpu < 0 || now - last < MINUTE) return;
  if (pcDay() && now - last > 2 * MINUTE) samples = (await ask("hours").catch(() => null)) ?? samples; // the phone slept, the PC did not
  samples = [...samples.filter((s) => s[0] > now - 24 * HOUR), [now, pc.used, cpu, l?.studios?.gb ?? 0, ((l?.studios?.cpu ?? 0) / p.cores) * 100].map((n) => Math.round(n * 100) / 100)];
  kept("load", samples);
}
/** Names and to-do lists come from Cloudroom, one chat after the other: it is slow. The ones at work every two minutes, the others every half hour. */
let asking = false;
async function names() {
  if (asking) return;
  asking = true;
  for (;;) {
    const now = Date.now(), busy = new Set([...l.running, ...l.waiting, ...l.asks].map((j) => j.chat)), id = [...busy, ...day.chats.keys()].find((c) => c.startsWith("thr_") && now - (chats.get(c)?.read ?? 0) > (busy.has(c) ? 2 : 30) * MINUTE);
    if (!id || document.hidden) break;
    const c = await ask("chat", { chat: id }).catch(() => null), had = chats.get(id);
    if (c?.project && !(c.project in known)) known = await ask("projects").catch(() => known);
    chats.delete(id); chats.set(id, { title: c?.title || had?.title || "", game: known[c?.project] ?? had?.game ?? "", todos: c?.todos ?? had?.todos ?? [], read: now });
    draw();
  }
  kept("chats", [...chats].slice(-80));
  asking = false;
}
/** A running job's own steps and pictures: its text never changes, its folder does. */
async function look(j) {
  const had = jobs.get(j.job);
  if (had?.answer || (had && Date.now() - had.read < 3000)) return;
  jobs.set(j.job, { steps: had?.steps ?? [], ...had, read: Date.now() });
  // While it runs only new pictures can come: its text is read once, its answer when it has ended.
  if (j.part !== undefined && had?.text) { const names = await readdir(`jobs/${j.job}`).catch(() => null); if (!names) return; const pictures = names.filter((n) => /\.(png|jpe?g)$/i.test(n)); return void jobs.set(j.job, { ...had, pictures, read: Date.now() }); }
  const v = await jobView("", j.job);
  if (had?.text && !v.text) return; // not read: what was there stays
  const steps = had?.steps?.length ? had.steps : stepsOf(v.text, v.nth);
  jobs.set(j.job, { ...v, steps, read: Date.now() });
  if (jobs.size > 60) jobs.delete(jobs.keys().next().value);
}

/** A picture as a small blob: the files are up to 4,000 pixels wide. `null` while it comes and when there is none. Three come at a time. */
let coming = 0, came = "";
function thumb(path, at) {
  if (!path) return null;
  const key = `${path}|${at}`, had = pictures.get(key);
  if (had !== undefined || coming > 2) return had ?? null;
  pictures.set(key, null); coming++;
  ask("picture", { path }).then(async (b64) => {
    const map = await createImageBitmap(new Blob([bytes(b64)]), { resizeWidth: 800, resizeQuality: "medium" }), c = new OffscreenCanvas(map.width, map.height);
    c.getContext("2d").drawImage(map, 0, 0); map.close();
    pictures.set(key, came = URL.createObjectURL(await c.convertToBlob({ type: "image/jpeg", quality: 0.8 }))); broken.delete(path);
    if (pictures.size > 160) { const [k, url] = pictures.entries().next().value; if (url) URL.revokeObjectURL(url); pictures.delete(k); }
  }).catch(() => { broken.add(path); setTimeout(() => pictures.delete(key), 10_000); }).finally(() => { coming--; draw(); came = ""; }); // half written, or gone: another try later
  return null;
}
/** The pictures of a job, the newest last: of the run before, then its own. `any`: one is there or comes, its place is kept free. `old`: the one on top is not of this run, and says so. */
function pictureOf(j) {
  const ended = j.run ?? (j.part === undefined ? j : null), run = ended ?? day.runs.get(j.key), own = j.part === undefined ? [] : (jobs.get(j.job)?.pictures ?? []).slice(-2);
  const all = [[run?.picture, run?.picture_at], ...own.map((n) => [`jobs/${j.job}/${n}`, 0])].filter((p) => p[0]).map(([path, at]) => ({ url: thumb(path, at), path, at })), here = all.filter((p) => p.url), at = here.at(-1)?.at;
  return { any: all.some((p) => !broken.has(p.path)), urls: here.slice(-2).map((p) => p.url), old: at && at !== ended?.at ? `<div class="flag">${ended ? "Earlier" : "Last"} run, ${clock(at)}</div>` : "" };
}

/** kit's words for a step, as a person says them. The words are those of src/job.rs. */
const SAY = [
  [/^(edit|change|build)\b/, () => "Edits the place"], [/^(server|run|play|lua|luau|code|script|exec|eval|assert|check|expect|print|return|until|waituntil|waitfor) *(until\b)? *(.*)/, (_, w, u, r) => (u || /until|waitfor/.test(w) ? "Waits for a check" : "Runs a check on the server")],
  [/^(client|local|localscript)\b *(player=(\d+))? *(until\b)? *(.*)/, (_, w, p, n, u, r) => (u ? "Waits for a check" : `Runs a check as player ${n ?? 1}`)], [/^(game|start|launch)\b.*?(players=(\d+))?/, (m) => { const n = /players=(\d+)/.exec(m.input)?.[1]; return n > 1 ? `Starts the game with ${n} players` : "Starts the game"; }],
  [/^(key|press|hold|keypress|keydown|move|walk) +(\S+) *(\d+m?s)?/, (_, w, k, t) => (t ? `Holds ${k} for ${t.replace(/(\d)(m?s)/, "$1 $2")}` : `Presses ${k}`)], [/^(type|input|text) +(.*)/, (_, w, t) => `Types “${t.replace(/^"|"$/g, "")}”`],
  [/^(click|tap|button) +(.*)/, (_, w, t) => `Clicks “${t.replace(/^"|"$/g, "")}”`], [/^(hover|mouse) +(.*)/, (_, w, t) => `Points at “${t.replace(/^"|"$/g, "")}”`], [/^(wait|sleep|delay|pause) *(\S*)/, (_, w, t) => `Waits ${t.replace(/(\d)(m?s)$/, "$1 $2")}`],
  [/^(shot|screenshot|screen|picture|image|photo|capture|snapshot|look)\b/, () => "Takes a picture"], [/^(noerrors|errors|error|log|logs|console|output)\b/, () => "Looks for errors"], [/^(save|store|write)\b/, () => "Saves the place"], [/^(keep|stay)\b/, () => "Keeps the game open"], [/^(diff|compare)\b/, () => "Compares two places"],
  [/^(tree|list|ls|outline|contents|explorer|dump|read|source|sources|scripts|hierarchy)\b/, () => "Reads the place"], [/^(pull|sync)\b/, () => "Takes the edits home"], [/^(publish|upload|deploy)\b/, (m) => (/\bdraft\b/.test(m.input) ? "Saves a draft on Roblox" : "Publishes")], [/^cloud\b/, () => "Runs in Roblox's cloud"], [/^(studio|tool|mcp) +(\S+)/, (_, w, t) => `Uses ${t.replaceAll("_", " ")}`],
];
function say(text) {
  for (const [r, f] of SAY) { const m = r.exec(text); if (m) return f.length === 1 ? f(m) : f(...m); }
  return text ? text[0].toUpperCase() + text.slice(1) : "";
}
/** The steps of the `nth` job of a text: each line that begins with `--@`. */
function stepsOf(text, nth) {
  const all = [[]];
  for (const line of text.split("\n")) { const w = /^\s*--@\s*(.*\S)/.exec(line)?.[1]; if (!w) continue; if (/^(job|title|name)\b/.test(w)) { if (all.at(-1).length || all.length > 1 || all.named) all.push([]); all.named = true; } else all.at(-1).push(say(w)); }
  return all[nth] ?? all[0];
}
/** "3 of 5: click Buy": where a running job is. */
const stepOf = (j) => { const m = /^(\d+) of (\d+): (.*)$/s.exec(j.part); return m ? { at: +m[1], of: +m[2], say: say(m[3]) } : { at: 0, of: 0, say: j.part[0].toUpperCase() + j.part.slice(1) }; };

/** Every game of today: what is done, who works on it, the steps out of its chats' to-do lists. */
function games(stuck) {
  const all = new Map(), get = (name) => all.get(name) ?? all.set(name, { name, jobs: 0, ms: 0, ids: new Set(), last: 0, running: [], asks: null, stuck: null }).get(name);
  for (const c of day.chats.values()) { const g = get(gameOf(c.id)); g.jobs += c.done; g.ms += c.ms; g.last = Math.max(g.last, c.last); g.ids.add(c.id); }
  for (const j of l.running) { const g = get(gameOf(j.chat)); g.running.push(j); g.ids.add(j.chat); }
  for (const j of l.asks) { const g = get(gameOf(j.chat)); g.asks = j; g.ids.add(j.chat); }
  for (const s of stuck) get(gameOf(s.id)).stuck = s;
  return [...all.values()].map((g) => { const todos = [...g.ids].flatMap((id) => chats.get(id)?.todos ?? []); return { ...g, chats: g.ids.size, all: todos.length, done: todos.filter((t) => t.status === "completed").length }; }).sort((a, b) => inOrder(a.name, b.name));
}
/** What a publish is called: by its folder, which is the exact one, in the game's spelling when both say the same. */
const called = (a) => { const plain = (t) => t.toLowerCase().replace(/[^\p{L}\p{N}]/gu, ""), game = gameOf(a.chat); return plain(game) === plain(a.folder) ? game : a.folder; };
/** Its files cannot be read, and not only for a moment. */
const unread = () => error && Date.now() - l.at > 5000;
/** What needs him, the most pressing first. */
function needs(stuck) {
  const wants = { publish: "wants to publish", draft: "wants to save a version on Roblox, not live", cloud: "wants to run in Roblox's cloud" };
  return [
    ...(unread() ? [{ title: "kit's folder cannot be read", text: error }] : []),
    ...(ui.says && !ui.job && !ui.review ? [{ title: "That did not work", text: ui.says }] : []),
    ...(l.stale !== null ? [{ title: "kit does not answer", text: l.stale ? `since ${clock(l.stale)}, and jobs wait` : "and jobs wait" }] : []),
    ...l.trouble.map((t) => ({ title: t.say, text: `since ${clock(t.since)}` })),
    ...l.asks.map((a) => ({ title: `${called(a)} ${wants[a.what] ?? `asks: ${a.what}`}`, text: a.say, go: `review:${a.job}`, button: "Review" })),
    ...stuck.map((s) => ({ title: `“${s.run.title}” keeps failing`, text: `Same error ${s.stuck.n} times in ${span(s.run.at - s.stuck.since)}`, go: `job:${s.run.job}`, button: "Look", job: s.run.job, key: s.run.key })),
  ];
}

// ---- How it draws
const icon = (d) => `<svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.4"><path d="${d}"/></svg>`, CLOSE = icon("M1 1L9 9M9 1L1 9"), TICK = icon("M1 5.5L4 8L9 2"), NEXT = icon("M3 1L7 5L3 9");
const frame = (urls, more = "") => `<div class="pic">${urls.map((u) => `<i ${u === came ? 'class="new"' : ""} data-key="${u}" style="background-image:url(${u})"></i>`).join("")}${more}</div>`;
const label = (t) => `<div class="cap label">${t}</div>`, fact = (a, b, c = "") => `<div class="fact"><span class="soft">${a}</span><span class="copy ${c}">${esc(b)}</span></div>`;
/** All of a text, in its scrolling well. */
const full = (t) => `<div class="well out copy">${esc(t.length > 20_000 ? `${t.slice(0, 20_000)}\nCut here` : t)}</div>`;
const seg = (list) => `<div class="seg">${list.map(([go, t, on]) => `<button data-do="${go}" class="${on ? "on" : ""}">${t}</button>`).join("")}</div>`;
const head = (t, sub, right = "") => `<div class="head"><div class="sum"><h1 class="cut num">${t}</h1><div class="soft cut">${sub}</div></div>${right}</div>`;
/** Of a long list only the seven around the one it is at, and how many more there are. */
const stepList = (steps, at, icon = NEXT) => {
  const n = steps.length, row = (is, mark, t) => `<div class="row step ${is}">${mark}<span class="cut">${esc(t)}</span></div>`;
  let from = n > 9 ? Math.min(Math.max(at - 4, 0), n - 7) : 0; if (from < 2) from = 0;
  let to = n > 9 ? from + 7 : n; if (n - to < 2) to = n;
  return (from ? row("soft", TICK, `${from} done`) : "") + steps.slice(from, to).map((t, k) => { const i = from + k; return row(i + 1 === at ? "now" : "soft", t && i + 1 < at ? TICK : i + 1 === at ? icon : "<i></i>", t); }).join("") + (to < n ? row("soft", "<i></i>", `${n - to} more`) : "");
};
const stuckOn = (list, j) => list.find((n) => n.key === j.key), again = (n) => n.text.replace(/ in .*/, "");
const line = (...parts) => parts.filter(Boolean).join(" · ");
/** What the line waits for: "memory", "the processor" ("the processor is full: 9 Studios burn 14.2 of 16"), "a free Studio" (kit says "needs 1 more Studio, 0 to give: Studio lets this PC open 12 at most, 12 are open"), else kit's own words. */
const lacks = (w) => (l.paused ? "until you resume" : /needs [\d.]+ GB/.test(w.why) ? "for memory" : /needs \d+ more Studio/.test(w.why) ? "for a free Studio" : /^the processor/.test(w.why) ? "for the processor" : /^its Studio starts/.test(w.why) ? (w.why.includes("slow") ? "for a Studio, Roblox is slow" : "for a Studio to start") : /^kit has not/.test(w.why) ? "for kit to start" : `(${w.why})`);
/** The line, one entry for each reason: fifty jobs that wait for the same thing are one thing to read. */
const lineUp = () => [...Map.groupBy(l.waiting, lacks)].map(([on, jobs]) => ({ on, jobs, say: `${jobs.length.toLocaleString("en")} waiting ${on}` }));
/** The size of the window, and what a phone (or a window as narrow) has no room for: the town. */
const phone = () => innerWidth <= 560, tall = () => globalThis.innerHeight ?? 760, view = () => (phone() && ui.view === "town" ? "list" : ui.view);

/** How a job stands, in one line: what it does, what keeps failing, or how it ended. */
function stand(j, list) {
  const s = stepOf(j), bad = stuckOn(list, j), is = j.run;
  return { loud: is || bad || ui.stopping === j.job, bar: s.of && !is ? `<div class="bar" style="--n:${s.of > 12 ? 1 : s.of}"><i style="transform:scaleX(${((s.at - 0.5) / s.of).toFixed(3)})"></i></div>` : "", say: ui.stopping === j.job ? '<span class="soft">Stopping</span>' : is ? (is.ok ? `<span class="row tight end">${TICK}Passed</span>` : `<span class="row tight end bad">${CLOSE}<span class="cut">${esc(is.why.split("\n")[0])}</span></span>`) : bad ? `<span class="row tight"><span class="dot"></span>${again(bad)}</span>` : `<span class="cut" title="${s.of ? `Step ${s.at} of ${s.of}` : ""}">${esc(s.say)}</span>` };
}
const age = (j) => span((j.ended ?? Date.now()) - j.since);
/** The jobs that run, and for a moment those that have just ended, in the order they began: nothing trades places under the mouse. */
const atWork = () => [...l.running, ...gone.filter((j) => Date.now() - j.ended < STAYS)].sort((a, b) => a.since - b.since || a.job - b.job);

function working(list, ps) {
  const n = l.running.length, h = new Date().getHours();
  const sub = line(!l.paused ? "" : n ? `${n} still running` : "New jobs wait until you resume", day.hours[h] ? `${day.hours[h].toLocaleString("en")} finished this hour` : "", day.fails[h] ? `${day.fails[h].toLocaleString("en")} failed` : "", l.kept.length ? `${many(l.kept.length, "game stays", "games stay")} open for the next job` : "");
  return head(l.paused ? "Paused" : n ? `${n} running` : "Nothing is running", sub) + { list: rows, wall, town }[view()](list, ps);
}
function rows(list) {
  const groups = Map.groupBy(atWork(), (j) => gameOf(j.chat)), names = [...groups.keys()].sort(inOrder);
  const row = (j) => { const s = stand(j, list); return `<div class="job ${ui.job === j.job ? "sel" : ""} ${j.ended ? "gone" : ""}" ${OUT(j)} data-do="job:${j.job}" data-key="${j.job}" tabindex="0"><span class="cut" title="${esc(j.title)}">${esc(j.title)}</span><div class="row does">${s.say}${s.bar}</div><span class="soft cut chat">${esc(nameOf(j.chat))}</span><span class="num soft">${age(j)}</span></div>`; };
  return `<div class="page live ${fresh()}" data-key="list">${names.map((g) => `<div class="group ${groups.get(g).every((j) => j.ended) ? "gone" : ""}" ${OUT({ ended: groups.get(g).every((j) => j.ended) })} data-key="g:${esc(g)}">${names.length > 1 || g !== OTHER ? `<div class="cap">${esc(g)}</div>` : ""}${groups.get(g).map(row).join("")}</div>`).join("")}${queue()}</div>`;
}
/** Who ends fades where he stands and is gone by then; who is stopped or lost fades as he leaves. */
const OUT = (j) => (j.ended ? "" : 'data-out="none"');
/** Two lines have no room for its name with game and chat: they get a third. About 6.6 px for a letter. */
const long = (j) => (`${j.title}${from(j)}`.length * 6.6 > innerWidth - (opened() && innerWidth > 799 ? 360 : 0) - 100 ? "long" : "");
/** What waits, under the list and under the wall. A click shows which jobs. */
const queue = () => (l.waiting.length ? `<div class="waits ${ui.open ? "open" : ""}" data-key="waits">${lineUp().map(({ on, jobs, say }) => { const open = ui.open === on; return `<button class="row" data-do="waits:${esc(on)}" aria-expanded="${open}"><span class="turn ${open ? "on" : ""}">${NEXT}</span><span class="cut">${esc(say)}</span></button>${open ? jobs.slice(0, 100).map((w) => `<div class="job" data-key="${w.job}"><span class="cut">${esc(w.title)}</span><span></span><span class="soft cut chat">${esc(from(w))}</span><span class="num soft">${span(Date.now() - w.since)}</span></div>`).join("") + (jobs.length > 100 ? `<div class="none">and ${jobs.length - 100} more</div>` : "") : ""}`; }).join("")}</div>` : "");
/** A tile keeps its place while its job runs. A place that gets free is filled by a new job, else by the last tile. */
let seats = [], room = 0;
function seated() {
  const all = new Map(atWork().map((j) => [j.job, j])), come = [...all.keys()].filter((n) => !seats.includes(n));
  seats = [...seats.map((n) => (all.has(n) ? n : come.shift())), ...come];
  for (let i; (i = seats.indexOf(undefined)) >= 0; ) { const last = seats.pop(); if (i < seats.length) seats[i] = last; }
  return seats.map((n) => all.get(n));
}
/** Three to six in a row: the fewest with which all fit, while a picture stays 200 px wide; more jobs scroll. One job less does not change the size. */
function wall(list) {
  const all = seated(), n = all.length; if (n > room || n < room - 1) room = n;
  const W = innerWidth - 24 - (opened() && innerWidth > 799 ? 360 : 0), most = phone() ? 1 : Math.max(1, Math.min(6, Math.floor(W / 224))), high = tall() - 112 - (list.length ? 56 : 0) - (l.waiting.length ? 49 : 0);
  let cols = Math.min(3, most); while (cols < most && Math.ceil(room / cols) * (((W / cols - 24) * 9) / 16 + 64) > high) cols++;
  const tile = (j) => { const s = stand(j, list), p = pictureOf(j); return `<div class="tile ${ui.job === j.job ? "sel" : ""} ${j.ended ? "gone" : ""}" ${OUT(j)} data-do="job:${j.job}" data-key="${j.job}" tabindex="0">${frame(p.urls, p.any ? p.old : `<div class="cut ${s.loud ? "" : "soft"}">${s.say}</div>`)}${s.bar || '<div class="bar"></div>'}<div class="row"><b class="grow cut" title="${esc(j.title)}">${esc(j.title)}</b><span class="soft num">${age(j)}</span></div><div class="row cap ${s.loud ? "loud" : ""}"><span class="cut">${esc(gameOf(j.chat))}${p.any ? " ·" : ""}</span>${p.any ? s.say : ""}</div></div>`; };
  return `<div class="page live ${fresh()}" data-key="wall">${all.length ? `<div class="wall" style="--cols:${cols}">${all.map(tile).join("")}</div>` : ""}${queue()}</div>`;
}
function town(list, ps) {
  const p = ps.find((x) => x.stuck), n = p && list.find((x) => x.job === p.stuck.run.job), t = pc?.total ?? 1, cpu = Math.max(0, pc?.cpu ?? 0);
  const card = n && { project: p, title: p.stuck.run.title, say: again(n), url: thumb(p.stuck.run.picture, p.stuck.run.picture_at), go: n.go };
  // How large it is drawn, so that its words keep their size: beside the open job, above the line of what needs him.
  const k = Math.min((innerWidth - (opened() && innerWidth > 799 ? 360 : 0)) / 1500, (tall() - (list.length ? 104 : 48)) / 1072);
  return townOf(ps, { other: Math.max(0, (pc?.used ?? 0) - (l.studios?.gb ?? 0)) / t, studios: (l.studios?.gb ?? 0) / t, cpu: Math.round(cpu / 10) / 10, say: `${Math.round(pc?.used ?? 0)} of ${Math.round(t)} GB · ${Math.round(cpu)}% busy` }, l.waiting.length, card, k);
}

/** At which step a job failed: its answer names it by number and by its words. 0: it does not say, or two steps read the same. */
function brokeAt(v) {
  const p = v?.answer?.parts?.find((x) => x.error), t = p && say(p.what), i = v?.steps.indexOf(t);
  return !t ? 0 : v.steps[p.n - 1] === t ? p.n : i === v.steps.lastIndexOf(t) ? i + 1 : 0;
}
/** What the open job is now: it runs, it was the last run, or it ended this second. None of them: its Studio was lost, he stopped it, or the day is new. */
const opened = () => ui.job && [...l.running, ...day.runs.values(), ...gone.map((j) => j.run)].find((j) => j?.job === ui.job);
function pane(list) {
  const j = opened(); if (!j) return "";
  const run = j.part !== undefined, s = run ? stepOf(j) : null, bad = stuckOn(list, j), v = jobs.get(j.job), last = run ? day.runs.get(j.key) : j, fails = last && !last.ok && (bad || !run), p = pictureOf(j);
  const same = bad && day.chatList(Date.now()).find((c) => c.id === j.chat)?.stuck, printed = run ? "" : (v?.answer?.parts ?? []).map((x) => x.value).filter(Boolean).join("\n"), known = v?.steps.length === s?.of;
  // Until its steps are read, the ones to come have their empty rows: nothing below them moves.
  const steps = !run ? [] : known ? v.steps : Array.from({ length: s.of || 1 }, (_, i) => (i + 1 === (s.at || 1) ? s.say : ""));
  const broke = run || j.ok ? 0 : brokeAt(v), picture = p.any ? frame(p.urls, p.old) : "", name = `<div class="about"><h2>${esc(j.title)}</h2><div class="soft cut">${esc(from(j) || j.folder)}</div>`;
  const shut = phone() ? '<button data-do="close">Close</button>' : "", stop = !run ? shut : ui.stopping === j.job ? `${shut}<button disabled>Stopping</button>` : ui.sure === j.job ? `<div class="cap">Its work so far is lost.</div><button class="strong" data-do="stop:${j.job}">Stop now</button>${shut}<button data-do="sure:0">Cancel</button>` : `${shut}<button data-do="sure:${j.job}">Stop this job</button>`;
  return `<aside class="pane" data-key="pane" tabindex="-1" ${phone() ? 'data-out="translateY(100%)"' : ""}><button class="bare shut" data-do="close" title="Close">${CLOSE}</button><div class="in" data-key="${j.job}">
   ${fails ? `${name}${label(same ? `Failed ${same.n} times since ${clock(same.since)}` : `Failed at ${clock(last.at)}`)}${full(last.why)}</div>${picture}` : `${picture}${name}</div>`}<div class="about">
   ${run ? `${label(s.of ? `${bad ? "Trying again, step" : "Step"} ${s.at} of ${s.of}` : "Now")}${stepList(steps, s.at || 1)}${s.of || !v?.steps.length ? "" : label("Then") + stepList(v.steps, 0)}` : broke ? label(`Step ${broke} of ${v.steps.length}`) + stepList(v.steps, broke, CLOSE) : ""}
   <div class="well">${run ? fact("Running for", age(j)) + fact("Memory", `${j.gb.toFixed(1)} GB`) : (j.ok ? fact("Passed", clock(j.at)) : "") + fact("Took", span(j.ms)) + (j.n > 1 ? fact("Runs today", line(j.n, j.failed && !same ? `${j.failed} failed` : "")) : "")}</div>
   ${printed ? `${label("Printed")}${full(printed)}` : ""}</div></div>
   ${ui.says || stop ? `<div class="foot">${ui.says ? `<div>${esc(ui.says)}</div>` : ""}${stop}</div>` : ""}</aside>`;
}

function finished(ps) {
  const all = [...day.runs.values()].filter((r) => !ui.only || gameOf(r.chat) === ui.only), bad = all.filter((r) => !r.ok), shown = (ui.failing ? bad : all).sort((a, b) => b.at - a.at), g = ps.find((p) => p.name === ui.only), runs = `${many(sum(shown, (r) => r.n), "run")} today`;
  const row = (r) => `<div class="job ${ui.job === r.job ? "sel" : ""} ${long(r)}" data-do="job:${r.job}" data-key="${esc(r.key)}" tabindex="0"><span class="cut" title="${esc(r.title)}">${esc(r.title)}</span>${r.ok ? `<span class="row tight soft">${TICK}Passed${r.failed ? ` after ${many(r.failed, "fail")}` : ""}</span>` : `<span class="row tight">${CLOSE}<span class="cut" title="${esc(r.why.slice(0, 300))}">${esc(r.why.split("\n")[0])}</span></span>`}<span class="soft cut chat">${esc(from(r))}</span><span class="soft num">${clock(r.at)}</span></div>`;
  if (!day.done) return head("Nothing has finished today", "");
  return `${head(ui.failing && !bad.length ? "Nothing is failing" : ui.failing ? `${bad.length.toLocaleString("en")} still failing` : `${many(all.length, "job")} today`, line(runs, ui.failing ? "" : `${bad.length.toLocaleString("en")} still failing`, g?.all ? `${g.done} of ${many(g.all, "to-do")} done` : ""), `${ps.length > 1 ? `<select data-do="only"><option value="">All games</option>${ps.map((p) => `<option ${p.name === ui.only ? "selected" : ""}>${esc(p.name)}</option>`).join("")}</select>` : ""}${seg([["failing:", "All", !ui.failing], ["failing:1", "Still failing", ui.failing]])}`)}
   <div class="page ${fresh()}" data-key="done">${shown.slice(0, 200).map(row).join("")}${shown.length > 200 ? `<div class="none">and ${(shown.length - 200).toLocaleString("en")} more</div>` : ""}</div>`;
}

function thisPc(ps) {
  if (!(pc?.cpu >= 0)) return head("This PC", "Measuring");
  const cpu = ui.cpu, all = cpu ? 100 : pc.total, unit = (v) => (cpu ? `${Math.round(v)}%` : `${v.toFixed(1)} GB`), used = cpu ? pc.cpu : pc.used, studios = Math.min(used, cpu ? ((l.studios?.cpu ?? 0) / pc.cores) * 100 : (l.studios?.gb ?? 0));
  const key = (c, t, n = "") => `<span class="row tight"><i style="background:${c}"></i>${t}${n && `<span class="soft num">${n}</span>`}</span>`, fill = (share, c) => `<i style="transform:scaleX(${share.toFixed(3)});background:${c}"></i>`, tx = (s, a, b, more = "") => `<text x="${a}" y="${b}" ${more}>${s}</text>`, mid = 'text-anchor="middle"';
  const card = (name, right, body) => `<div class="card"><div class="row keys"><b class="grow">${name}</b>${right}</div>${body}</div>`, over = (x, w, h, when, says, W) => `<g class="at ${ui.at === when ? "on" : ""}" data-at="${when}"><rect x="${x.toFixed(1)}" width="${w.toFixed(1)}" height="${h}" fill="transparent"/>${tx(`${when}: ${says}`, W, -22, 'text-anchor="end"')}</g>`;
  const strip = `<div class="bar strip">${fill(1, "var(--well)")}${fill(used / all, "var(--rest)")}${fill(studios / all, "var(--kit)")}</div><div class="row keys">${key("var(--kit)", "Studios", unit(studios))}${key("var(--rest)", "Other programs", unit(used - studios))}${key("var(--well)", "Free", unit(all - used))}</div>`;

  // The day in steps of five minutes, and only what was measured: while the window rests there is a gap. The step that is not over yet is left out: a few seconds of it would bend the edge.
  const now = Date.now(), STEP = 5 * MINUTE, today = samples.filter((s) => s[0] >= new Date(now).setHours(0, 0, 0, 0)), begin = Math.floor((today[0]?.[0] ?? now) / STEP) * STEP, to = Math.max(Math.floor(now / STEP) * STEP, begin + HOUR);
  const bins = [...Map.groupBy(today, (s) => Math.floor(s[0] / STEP) * STEP)].filter((b) => b[0] < Math.min(to, Math.max(now - STEP, begin + 2 * STEP))).map(([t, s]) => { const mean = (k) => sum(s, (x) => x[k]) / s.length, u = mean(cpu ? 2 : 1); return [t, u, Math.min(u, mean(cpu ? 4 : 3))]; });
  const W = innerWidth - (phone() ? 64 : 80), X = 48, h = 160, x = (t) => X + ((t - begin) / (to - begin)) * (W - X), y = (v) => h - (Math.min(v, all) / all) * h;
  const spans = []; for (const b of bins) if (b[0] - spans.at(-1)?.at(-1)[0] <= 2 * STEP) spans.at(-1).push(b); else spans.push([b]);
  /** From the ground line up to value `k`: through the middle of each step; both ends go on as steep as they came. */
  const area = (k, c) => spans.map((r) => { const a = r[0], z = r.at(-1), end = (e, n = e) => Math.max(0, e[k] + (e[k] - n[k]) / 2), p = (t, v) => `L${x(t).toFixed(1)} ${y(v).toFixed(1)}`; return `<path d="M${x(a[0]).toFixed(1)} ${h}${p(a[0], end(a, r[1]))}${r.map((b) => p(b[0] + STEP / 2, b[k])).join("")}${p(z[0] + STEP, end(z, r.at(-2)))}V${h}Z" fill="${c}"/>`; }).join("");
  const free = l.waiting.map((q) => /([\d.]+) stay free/.exec(q.why)?.[1]).find(Boolean); if (free) kept("free", +free);
  const keep = cpu ? 0 : (kept("free") ?? 0), every = HOUR * Math.max(1, Math.ceil((to - begin) / HOUR / Math.min(8, W / 80))), marks = []; for (let t = Math.ceil(begin / HOUR) * HOUR; t <= to; t += every) marks.push(t);
  const graph = bins.length < 2 ? '<div class="none">The graph begins now and grows while this window is open.</div>' : `<svg viewBox="0 0 ${W} ${h + 24}" class="graph" data-key="${cpu ? "cpu" : "memory"}">${[0, all / 2, all].map((v, i) => `<path class="line" d="M${X} ${y(v)}H${W}" stroke="var(--on)"/>${tx(cpu ? `${v}%` : i === 2 ? `${Math.round(v)} GB` : Math.round(v), 0, y(v) + 4)}`).join("")}
    ${area(1, "var(--rest)")}${area(2, "var(--kit)")}${keep ? `<path class="line" d="M${X} ${y(all - keep)}H${W}" stroke="var(--ink)" stroke-dasharray="4 4"/>` : ""}
    ${bins.map(([t, u, s]) => over(x(t), x(t + STEP) - x(t), h, clock(t), `Studios ${unit(s)}, other programs ${unit(u - s)}`, W)).join("")}${marks.filter((t) => x(t) > X + 16 && x(t) < W - 16).map((t) => tx(hour(new Date(t).getHours()), x(t), h + 20, mid)).join("")}</svg>`;

  const worked = ps.filter((p) => p.ms && p.name !== OTHER), T = [...worked].sort((a, b) => b.ms - a.ms).slice(0, 5), B = T.length && W >= 652 - 32 ? (W - 44) / 2 : W, last = new Date(now).getHours(), first = Math.max(0, Math.min(last, day.hours.findIndex((n) => n))), J = day.hours.slice(first, last + 1), most = Math.max(1, ...J), bw = Math.min(48, (B - X) / Math.max(6, J.length)), px = (n) => (n / most) * 96, failed = sum(day.fails, (n) => n);
  const bars = !day.done ? '<div class="none">Nothing yet today</div>' : `<svg viewBox="0 0 ${B} 128" class="graph"><path class="line" d="M${X} 104H${B}" stroke="var(--on)"/>${tx(most.toLocaleString("en"), 0, 12)}${tx(0, 0, 108)}${J.map((n, i) => { const f = day.fails[first + i], at = X + i * bw, up = f && Math.max(3, px(f)); return `<rect x="${at}" y="${104 - px(n)}" width="${bw - 4}" height="${px(n)}" fill="var(--rest)"/><rect x="${at}" y="${104 - Math.max(px(n), up)}" width="${bw - 4}" height="${up}" fill="var(--ink)"/>${i % Math.ceil(J.length / 6) ? "" : tx(hour(first + i), at + (bw - 4) / 2, 124, mid)}${over(at - 2, bw, 104, hour(first + i), `${(n - f).toLocaleString("en")} passed, ${f.toLocaleString("en")} failed`, B)}`; }).join("")}</svg>`;
  const time = T.map((p) => `<div class="row time"><span class="cut">${esc(p.name)}</span><div class="bar">${fill(p.ms / T[0].ms, "var(--kit)")}</div><span class="soft num">${span(p.ms)}</span></div>`).join("");
  return `${head(cpu ? `${Math.round(pc.cpu)}% busy` : `${(pc.total - pc.used).toFixed(1)} GB free`, line(cpu ? `${pc.cores} cores` : `${pc.used.toFixed(1)} of ${Math.round(pc.total)} GB used`, ...lineUp().filter((w) => !cpu || w.on === "for the processor").map((w) => esc(w.say))), seg([["cpu:", "Memory", !cpu], ["cpu:1", "Processor", cpu]]))}<div class="page pc" data-key="pc">${card(cpu ? "Processor today" : "Memory today", bins.length > 1 && keep ? `<span class="row tight cap"><svg width="16" height="2"><path d="M0 1H16" stroke="var(--ink)" stroke-dasharray="4 2"/></svg>${keep} GB stay free</span>` : "", strip + graph)}
    <div class="two">${card("Runs an hour", day.done ? key("var(--rest)", `${(day.done - failed).toLocaleString("en")} passed`) + key("var(--ink)", `${failed.toLocaleString("en")} failed`) : "", bars)}${time ? card("Studio time by game", `<span class="cap num">${T.length === worked.length ? `${span(sum(T, (p) => p.ms))} in all` : "top 5"}</span>`, time) : ""}</div></div>`;
}

/** The question itself. What he answers is what he was shown: `ui.review` is a copy, and core.ts compares it with the job's file. */
function review() {
  const a = ui.review, live_ = day.published.filter((r) => r.to === a.place).at(-1), same = (j) => j.folder.toLowerCase() === a.folder.toLowerCase(), mine = [...day.runs.values()].filter(same), bad = mine.filter((r) => !r.ok), good = mine.filter((r) => r.ok && r.failed_at > (live_?.at ?? 0)).length, silent = l.stale !== null || unread() || Math.abs(Date.now() - heard) > 10_000, busy = l.running.filter(same).length;
  const go = a.what === "publish" ? "Publish" : a.what === "draft" ? "Save it" : "Run it", fail = bad.length ? `${many(bad.length, "job")} still ${bad.length === 1 ? "fails" : "fail"}: ${bad.map((r) => r.title).join(", ")}` : "", state = silent ? "No answer from kit, these results may be old" : fail || (mine.length ? "No job is failing" : "No job has run today");
  return `<div class="shade" data-key="ask" data-out="${phone() ? "translateY(100%)" : "none"}" data-do="back"><div class="box" data-do="" role="dialog" aria-modal="true" tabindex="-1"><h2>${a.what === "publish" ? `Publish ${esc(called(a))}?` : a.what === "draft" ? `Save ${esc(called(a))} on Roblox?` : `Run ${esc(called(a))} in Roblox's cloud?`}</h2><button class="bare shut" data-do="back" title="Later">${CLOSE}</button><div class="soft">${a.what === "publish" ? "Players get it at once. You can't take it back from here." : a.what === "draft" ? "Players do not get it." : "It runs on Roblox's own machines, not on this PC."}</div>
   <div class="well">${fact("Version", a.title)}${fact("Last published", live_ ? `${live_.why || "today"}, ${clock(live_.at)}` : "not today")}${fact("Place", a.place)}${fact("Asked by", `${nameOf(a.chat) || "an unknown chat"}, ${span(Date.now() - a.since)} ago`)}${a.say ? fact("Agent says", a.say, "soft") : ""}</div>
   <div class="tests"><div class="row tight">${silent ? "" : bad.length ? CLOSE : mine.length ? TICK : ""}<span class="two-lines" title="${esc(state)}">${esc(state)}</span></div><div class="soft cut">${line(silent ? esc(fail) : "", good ? `${good} failed before and ${good === 1 ? "passes" : "pass"} now` : "", busy ? `${busy} still running` : "")}</div></div>
   ${ui.shots.some((r) => !broken.has(r.picture)) ? `<div class="shots">${ui.shots.filter((r) => !broken.has(r.picture)).map((r) => `<div>${frame([thumb(r.picture, r.picture_at)].filter(Boolean))}<div class="row cap"><span class="cut grow" title="${esc(r.title)}">${esc(r.title)}</span>${clock(r.picture_at)}</div></div>`).join("")}</div>` : ""}
   <div class="row act">${ui.says ? `<span class="row tight cap grow"><span class="dot"></span>${esc(ui.says)}</span>` : ""}<button data-do="no">Don't ${go.toLowerCase()}</button><button class="${bad.length ? "" : "yes"}" data-do="yes" ${silent ? "disabled" : ""}>${go}${bad.length ? " anyway" : ""}</button></div></div></div>`;
}

function shell(list, ps) {
  // What he looks at below stays there when something else comes: by its name, not by its place in the row.
  const id = (n) => n && (n.go ?? n.title), at = Math.max(0, list.findIndex((n) => id(n) === ui.need)), n = list[at], off = ui.review ? "inert" : "", under = off || (phone() && ui.page !== "pc" && opened() ? "inert" : ""), to = (n) => (n ? `data-do="turn:${esc(id(n))}"` : "disabled"), tab = (page, t) => `<button class="tab ${ui.page === page ? "on" : ""}" data-do="page:${page}">${t}</button>`;
  const turn = list.length > 1 ? `<span class="row tight soft num"><button class="bare" ${to(list[at - 1])} title="The one before">${icon("M7 1L3 5L7 9")}</button><span class="count">${at + 1} of ${list.length}</span><button class="bare" ${to(list[at + 1])} title="The next one">${NEXT}</button></span>` : "";
  return `<header ${under}><nav>${tab("now", "Now")}${tab("done", "Finished")}${tab("pc", "This PC")}</nav>${ui.page === "now" ? `<div class="views">${seg([["view:list", "List", view() === "list"], ["view:wall", "Wall", view() === "wall"], ["view:town", "Town", view() === "town"]])}</div>` : ""}<button class="pause" data-do="pause">${l.paused ? "Resume" : "Pause all"}</button></header>
   <main ${off} class="${ui.page === "now" && view() === "town" ? "sea" : ""}"><div class="view" ${under}>${ui.page === "done" ? finished(ps) : ui.page === "pc" ? thisPc(ps) : working(list, ps)}</div>${ui.page === "pc" ? "" : pane(list)}</main>
   ${n ? `<footer ${under} class="row" data-key="needs" data-out="translateY(8px)"><span class="dot"></span><span class="grow cut need" data-key="${esc(id(n))}"><b>${esc(n.title)}</b><span class="soft more">${esc(n.text)}</span></span>${turn}${n.go && n.job !== ui.job ? `<button class="yes" data-do="${n.go}">${n.button}</button>` : ""}</footer>` : ""}${ui.review ? review() : ""}`;
}

const still = matchMedia("(prefers-reduced-motion: reduce)"), GLIDE = { duration: 220, easing: "cubic-bezier(.2,.8,.2,1)" };
/** Where everything in sight stands that may get another place: what is chosen in the header, rows, tiles, names of games, the line of those that wait. */
function places() {
  const all = new Map(), put = (k, x, r = x.getBoundingClientRect()) => { if (r.bottom > 0 && r.top < innerHeight) all.set(k, [x, r]); };
  if (still.matches) return all;
  for (const x of document.querySelectorAll(".tab.on, .seg .on")) put(x.dataset.do.split(":")[0], x);
  for (const x of document.querySelectorAll(".page .job, .page .tile, .group > .cap, .waits:not(.open)")) put(page + (x.dataset.key ?? x.parentNode.dataset.key), x);
  const town = document.querySelector(".town"); if (town) { const { a, e, f } = town.getScreenCTM(); all.set("town", [town, { width: a, left: e, top: f }]); }
  const wall = document.querySelector(".wall"); if (wall) all.set("wall", [wall, { left: `${wall.style.cssText}${innerWidth > 799 && !!document.querySelector(".pane")}` }]);
  return all;
}
/** What has another place now glides there from the old one: a gap closes, columns make room, the choice slides over. The page is done already, this only shows how. */
function glide(old) {
  const now = places(), turned = old.has("wall") && now.has("wall") && old.get("wall")[1].left !== now.get("wall")[1].left;
  for (const [k, [x, r]] of now) {
    const [was, o] = old.get(k) ?? []; if (!o || (turned && x.matches(".tile"))) continue;
    const dx = o.left - r.left, dy = o.top - r.top;
    if (x.dataset.do && x.nodeName === "BUTTON") { if (was.dataset.do !== x.dataset.do || was !== x) x.animate({ transform: [`translateX(${dx}px) scaleX(${o.width / r.width})`, "none"] }, { ...GLIDE, pseudoElement: "::after" }); }
    else if (k === "wall") { if (turned) x.animate({ opacity: [0.3, 1] }, 140); } // other columns, or another width: the tiles would fly over each other
    else if (k === "town") { const z = o.width / r.width, m = x.parentNode.getBoundingClientRect(); if (Math.abs(z - 1) > 0.01) x.animate({ transform: [`translate(${o.left - z * r.left}px,${o.top - m.top - z * (r.top - m.top)}px) scale(${z})`, "none"] }, GLIDE); }
    else if (Math.abs(dx) + Math.abs(dy) > 1) x.animate({ transform: [`translate(${dx}px,${dy}px)`, "none"] }, GLIDE);
  }
}
/** What slid in slides out, as a picture of itself: the page under it is the new one already. */
function leave(x) {
  if (x.dataset?.out && !still.matches) {
    const { left, top, width, height } = x.getBoundingClientRect(), c = x.cloneNode(true);
    c.inert = true; c.classList.add("left"); c.style.cssText = `position:fixed;left:${left}px;top:${top}px;width:${width}px;height:${height}px`;
    document.documentElement.append(c);
    c.animate({ opacity: [1, phone() ? 1 : 0], transform: ["none", x.dataset.out] }, { duration: phone() ? 220 : 110, easing: "ease-in" }).finished.finally(() => c.remove());
  }
  x.remove();
}
/** Puts a node elsewhere. Safari has no `moveBefore`: there it counts as new, so its entry is held back until it stands, and the focus is given back. */
function move(a, found, x) {
  if (a.moveBefore) return a.moveBefore(found, x);
  const had = document.activeElement;
  found.classList.add("moved"); a.insertBefore(found, x); found.getBoundingClientRect(); found.classList.remove("moved");
  if (found.contains(had)) had.focus({ preventScroll: true });
}
/** Makes `a` what `b` is and keeps every node that can stay: a click, the focus and the scrolled place outlive the second. */
function morph(a, b) {
  // Who is gone goes first, so that nobody who stays has to change places: a node put elsewhere counts as new and slides in again.
  const stay = new Set([...b.childNodes].map((y) => y.dataset?.key));
  for (const x of [...a.childNodes]) if (x.dataset?.key && !stay.has(x.dataset.key)) leave(x);
  for (let i = 0; i < b.childNodes.length; i++) {
    let x = a.childNodes[i]; const y = b.childNodes[i], key = y.dataset?.key;
    if (key && x?.dataset?.key !== key) { const found = [...a.children].find((c) => c.dataset.key === key); if (found) { move(a, found, x); x = found; } }
    if (!x) { a.append(y.cloneNode(true)); continue; }
    if (x.nodeName !== y.nodeName || x.dataset?.key !== key) { a.insertBefore(y.cloneNode(true), x); if (!x.dataset?.key || x.dataset.key === key) leave(x); continue; }
    if (x.nodeType !== 1) { if (x.data !== y.data) x.data = y.data; continue; }
    if (x.isEqualNode(y)) continue;
    for (const { name, value } of [...y.attributes]) if (x.getAttribute(name) !== value) x.setAttribute(name, value);
    for (const { name } of [...x.attributes]) if (!y.hasAttribute(name)) x.removeAttribute(name);
    morph(x, y);
    if (x.nodeName === "SELECT") x.value = y.value; // once he has chosen, its attributes no longer rule it
  }
  while (a.childNodes.length > b.childNodes.length) leave(a.lastChild);
}
let shown = "", page = "", inPane = null;
/** Rows slide in when they are new, not when he turns to their page. */
const fresh = () => (page === ui.page + view() ? "on" : "");
function draw() {
  if (error && !l) { document.body.innerHTML = `<div class="page" style="padding:24px"><h1>${esc(error)}</h1></div>`; shown = ""; return; }
  if (!l || !day) return;
  const stuck = day.chatList(Date.now()).filter((c) => c.stuck).map((c) => ({ ...c, run: day.runs.get(c.stuck.key) })).filter((s) => s.run);
  const ps = games(stuck);
  if (!ps.some((p) => p.name === ui.only)) ui.only = ""; // a new day begins without yesterday's games
  const html = shell(needs(stuck), ps);
  if (html === shown) return;
  const next = document.createElement("template"); next.innerHTML = html;
  const old = places();
  morph(document.body, next.content); shown = html; page = ui.page + view(); glide(old);
  if (ui.review && !document.activeElement.closest(".box")) document.querySelector(".box").focus();
  // Where the job covers the page the focus goes into it, and afterwards back to its row. Beside the list it stays in the list.
  const job = opened() ? ui.job : null, was = inPane; inPane = job;
  if (job !== was && innerWidth < 800) (job ? document.querySelector(".pane") : document.querySelector(`.view [data-do="job:${was}"]`))?.focus({ preventScroll: true });
}

// ---- What he does
const DO = {
  view: (v) => { ui.view = v; kept("view", v); ui.job = null; }, page: (p) => { ui.page = p; ui.job = null; }, job: (n) => { if (ui.page === "pc") ui.page = "now"; ui.job = ui.job === +n ? null : +n; ui.sure = 0; }, close: () => { ui.job = null; }, back: () => { ui.review = null; },
  isle: (name) => {
    ui.job = null; if (!l.running.some((j) => gameOf(j.chat) === name)) { ui.page = "done"; ui.only = name; ui.failing = false; return; }
    DO.view("list"); draw(); const g = document.querySelector(`[data-key="g:${CSS.escape(name)}"]`); g?.scrollIntoView({ block: "start" }); g?.querySelector(".job").focus({ preventScroll: true });
  },
  turn: (id) => { ui.need = id; }, waits: (on) => { ui.open = ui.open === on ? "" : on; draw(); document.querySelector("[aria-expanded=true]")?.scrollIntoView({ block: "start" }); }, failing: (v) => { ui.failing = !!v; ui.job = null; }, cpu: (v) => { ui.cpu = !!v; }, review: (n) => { ui.review = l.asks.find((a) => a.job === +n) ?? null; ui.shots = [...day.runs.values()].filter((r) => r.picture && r.folder === ui.review?.folder).sort((x, y) => y.picture_at - x.picture_at).slice(0, 3); },
  pause: async () => { if (ui.paused !== null) return; l.paused = ui.paused = !l.paused; draw(); try { await pause("", ui.paused); await ticking; } finally { ui.paused = null; } }, // the button turns at once; a reading that began before the click does not turn it back
  sure: (n) => { ui.sure = +n; }, stop: async (n) => { ui.sure = 0; ui.stopping = +n; draw(); try { await ask("stop", { job: +n }); } finally { ui.stopping = 0; } if (ui.job === +n) ui.job = null; },
  yes: () => answer("yes"), no: () => answer("no"),
};
let answering = false;
const answered = new Map();
async function answer(as) {
  const { job, what, place, file } = ui.review;
  answering = true;
  try { await (answerFar ? answerFar(job, as === "yes", { what, place, file }) : respond("", job, as, { what, place, file })); answered.set(job, Date.now()); ui.review = null; } finally { answering = false; }
}
async function act(go) {
  const i = go.indexOf(":"), name = i < 0 ? go : go.slice(0, i);
  if (answering) return; // one answer at a time: the question stays until it is written
  ui.says = "";
  try { await DO[name]?.(i < 0 ? "" : go.slice(i + 1)); } catch (e) { ui.says = e.message; }
  draw(); // his click shows at once, the files after it
  await tick();
}
addEventListener("click", (e) => { const go = e.target.closest?.("[data-do]")?.dataset.do; if (go && go !== "only") act(go); });
// A finger has no pointer to rest on a graph: a tap shows the numbers of that place, a tap elsewhere hides them.
addEventListener("click", (e) => { const at = matchMedia("(hover:none)").matches && e.target.closest?.(".at")?.dataset.at; if ((at || "") !== ui.at) { ui.at = at || ""; draw(); } });
// The finger is down: by the time it is up, the job's steps are read and the pane opens whole.
addEventListener("pointerdown", (e) => { const n = +/^job:(\d+)/.exec(e.target.closest?.("[data-do]")?.dataset.do)?.[1]; if (n) look(l.running.find((j) => j.job === n) ?? { job: n }).catch(() => {}); });
addEventListener("change", (e) => { if (e.target.dataset.do === "only") { ui.only = e.target.value; ui.job = null; draw(); } });
addEventListener("keydown", (e) => { if (e.key === "Escape") act(ui.review ? "back" : ui.sure ? "sure:0" : "close"); else if ((e.key === "Enter" || e.key === " ") && e.target.matches("[data-do][tabindex='0']")) { e.preventDefault(); act(e.target.dataset.do); } });
addEventListener("resize", draw);

/** When kit last wrote what goes on. While a job asks it does so every second: nothing for 10 s means that nobody would hear a yes. */
let heard = 0;
/** core.ts takes a file it could not read for an empty one. So both are read once more: this throws when they cannot be, and is true when `all` lacks what they hold. A file that is not there is no failure: kit is new. */
async function missed(all, now) {
  const none = (e) => { if (/ENOENT|os error [23]\b/.test(e.message)) return null; throw e; };
  const [said, line] = await Promise.all([readFile("now.json").catch(none).then(JSON.parse), readdir("line").catch(none)]);
  heard = said?.at ?? 0;
  if (Math.abs(now - heard) > 5000) return false;
  return (said.studios.length > 0 && !all.studios?.n) || (!all.waiting.length && !all.asks.length && said.waiting.some((w) => line?.includes(String(w.job))));
}
let ticking = null;
const tick = () => (ticking ??= (async () => {
  const now = Date.now(), file = pcDay() ? `days/${pcDay()}.jsonl` : dayFile("", now);
  if (day?.file !== file) day = new Day(file);
  let all = await live("", now);
  await day.read(); // after it: who has just ended has his answer in there
  if (await missed(all, now)) { all = await live("", now); if (await missed(all, now)) throw new Error("its files do not come through"); } // the last state stays
  // A Studio that keeps a game open has done its job: nothing of it runs, nothing can be stopped.
  const had = l && now - l.at < 5000 ? l.running : [];
  // He has just answered it: kit is about to take it on, it does not wait in line.
  all.waiting = all.waiting.filter((w) => now - (answered.get(w.job) ?? 0) > 10_000 || !/^kit has not/.test(w.why));
  l = { ...all, paused: ui.paused ?? all.paused, at: now, running: all.running.filter((j) => !j.held), kept: all.running.filter((j) => j.held) }; error = "";
  // The last three that ended stay a moment, if they left an answer. (He stopped it: it just goes.)
  const over = had.filter((j) => !l.running.some((r) => r.job === j.job) && day.runs.get(j.key)?.job === j.job).map((j) => ({ ...j, ended: now, run: day.runs.get(j.key) })); // with its result: the next run of the same job may end meanwhile
  gone = [...gone, ...over].filter((j) => now - j.ended < STAYS).slice(-3);
  if (over.length) setTimeout(draw, STAYS);
  const seen = ui.page === "now" && view() === "wall" ? l.running : l.running.filter((j) => j.job === ui.job);
  await Promise.all([measure(now), ...seen.map(look), ui.job && !seen.length ? look({ job: ui.job }) : null]);
  names();
})().catch((e) => { error = e.message; }).finally(() => { ticking = null; draw(); }));
// Nobody looks at a hidden window: it rests, and reads everything again when it comes back.
setInterval(() => { if (!document.hidden) tick(); }, 1000);
document.addEventListener("visibilitychange", () => { if (!document.hidden) { if (l) draw(); tick(); } }); // drawn first: a question from before the sleep must not take a yes
tick();
