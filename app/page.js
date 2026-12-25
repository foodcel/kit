// The page: once a second it reads what goes on (board/core.ts) and draws what has changed. It writes only the owner's own clicks:
// a yes or a no, the pause, a stop.
import { ask, bytes, readdir } from "./host.js";
import { Day, dayFile, jobView, live, pause, respond } from "../board/core.ts";

const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const short = (s, n) => (s.length > n ? `${s.slice(0, n - 1)}…` : s), many = (n, one, more = `${one}s`) => `${n.toLocaleString("en")} ${n === 1 ? one : more}`;
const sum = (l, f) => l.reduce((n, x) => n + f(x), 0), MINUTE = 60_000, HOUR = 60 * MINUTE;
const clock = (t) => new Date(t).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" }).toLowerCase(), hour = (h) => `${h % 12 || 12} ${h < 12 || h === 24 ? "am" : "pm"}`;
const span = (ms) => { const s = Math.max(0, Math.round(ms / 1000)); return s < 60 ? `${s} s` : s < 3600 ? `${Math.floor(s / 60)} min` : `${Math.floor(s / 3600)} h ${String(Math.floor((s % 3600) / 60)).padStart(2, "0")} min`; };
const kept = (k, v) => { if (v === undefined) try { return JSON.parse(localStorage.getItem(k)); } catch { return null; } localStorage.setItem(k, JSON.stringify(v)); };

// ---- What the page knows
const ui = { view: kept("view") ?? "list", page: "now", job: null, need: "", review: null, open: "", failing: false, only: "", cpu: false, sure: 0, says: "" };
/** A job that has ended stays so long, to show how: page.html folds it away in that time. */
const STAYS = 2500;
let day = null, l = null, gone = [], known = {}, error = "", pc = null, before = null, samples = (kept("load") ?? []).filter((s) => s[0] > Date.now() - 24 * HOUR);
const chats = new Map(kept("chats")), jobs = new Map(), pictures = new Map();
const OTHER = "Other";
/** What he calls things: the chat's name and its project in Cloudroom. A chat it does not know has no name, and its jobs stand under "Other". */
const nameOf = (id) => chats.get(id)?.title ?? "", gameOf = (id) => chats.get(id)?.game || OTHER, from = (j) => line(gameOf(j.chat) === OTHER ? "" : gameOf(j.chat), nameOf(j.chat));
const inOrder = (a, b) => (a === OTHER) - (b === OTHER) || a.localeCompare(b, "en", { numeric: true });

/** This PC, every 10 s, and one point a minute for the graph: [when, GB in use, % busy, GB of the Studios, % of the Studios]. */
async function measure(now) {
  if (pc?.cpu >= 0 && now - pc.at < 10_000) return;
  const p = await ask("pc"), cpu = before && p.all > before.all ? ((p.busy - before.busy) / (p.all - before.all)) * 100 : (pc?.cpu ?? -1);
  before = p; pc = { at: now, total: p.total, used: p.total - p.free, cpu, cores: p.cores };
  if (cpu < 0 || now - (samples.at(-1)?.[0] ?? 0) < MINUTE) return;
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
  if (j.part !== undefined && had?.text) { const pictures = (await readdir(`jobs/${j.job}`).catch(() => [])).filter((n) => /\.(png|jpe?g)$/i.test(n)); return void jobs.set(j.job, { ...had, pictures, read: Date.now() }); }
  const v = await jobView("", j.job), steps = had?.steps?.length ? had.steps : stepsOf(v.text, v.nth);
  jobs.set(j.job, { ...v, steps, read: Date.now() });
  if (jobs.size > 60) jobs.delete(jobs.keys().next().value);
}

/** A picture as a small blob: the files are up to 4,000 pixels wide. `null` while it comes and when there is none. */
function thumb(path, at) {
  if (!path) return null;
  const key = `${path}|${at}`, had = pictures.get(key);
  if (had !== undefined) return had;
  pictures.set(key, null);
  ask("picture", { path }).then(async (b64) => {
    const map = await createImageBitmap(new Blob([bytes(b64)]), { resizeWidth: 640, resizeQuality: "medium" }), c = new OffscreenCanvas(map.width, map.height);
    c.getContext("2d").drawImage(map, 0, 0); map.close();
    pictures.set(key, URL.createObjectURL(await c.convertToBlob({ type: "image/jpeg", quality: 0.8 })));
    if (pictures.size > 60) { const [k, url] = pictures.entries().next().value; if (url) URL.revokeObjectURL(url); pictures.delete(k); }
    draw();
  }).catch(() => setTimeout(() => pictures.delete(key), 10_000)); // half written, or gone: another try later
  return null;
}
/** The last picture of a job that runs: its own, else the one of the run before. */
function pictureOf(j) {
  const own = jobs.get(j.job)?.pictures?.at(-1), run = day.runs.get(j.key);
  return own ? { url: thumb(`jobs/${j.job}/${own}`, 0), say: "this run" } : run?.picture ? { url: thumb(run.picture, run.picture_at), say: "last run", at: run.picture_at } : { url: null };
}

/** kit's words for a step, as a person says them. The words are those of src/job.rs. */
const SAY = [
  [/^(edit|change|build)\b/, () => "Edits the place"], [/^(server|run|play|lua|luau|code|script|exec|eval|assert|check|expect|print|return|until|waituntil|waitfor) *(until\b)? *(.*)/, (_, w, u, r) => (u || /until|waitfor/.test(w) ? `Waits until ${r.replace(/ *max=\S+/, "")}` : "Runs a check on the server")],
  [/^(client|local|localscript)\b *(player=(\d+))? *(until\b)? *(.*)/, (_, w, p, n, u, r) => (u ? `Waits until ${r.replace(/ *max=\S+/, "")}` : `Runs a check as player ${n ?? 1}`)], [/^(game|start|launch)\b.*?(players=(\d+))?/, (m) => { const n = /players=(\d+)/.exec(m.input)?.[1]; return n > 1 ? `Starts the game with ${n} players` : "Starts the game"; }],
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
/** What needs him, the most pressing first. */
function needs(stuck) {
  const wants = { publish: "wants to publish", draft: "wants to save a version on Roblox, not live", cloud: "wants to run in Roblox's cloud" };
  return [
    ...(error ? [{ title: "kit's folder cannot be read", text: error }] : []),
    ...(ui.says && !ui.job && !ui.review ? [{ title: "That did not work", text: ui.says }] : []),
    ...(l.stale !== null ? [{ title: "kit does not answer", text: l.stale ? `since ${clock(l.stale)}, and jobs wait` : "and jobs wait" }] : []),
    ...l.trouble.map((t) => ({ title: t.say, text: `since ${clock(t.since)}` })),
    ...l.asks.map((a) => ({ title: `${called(a)} ${wants[a.what] ?? `asks: ${a.what}`}`, text: a.say, go: `review:${a.job}`, button: "Review" })),
    ...stuck.map((s) => ({ title: `“${s.run.title}” keeps failing`, text: `Same error ${s.stuck.n} times in ${span(s.run.at - s.stuck.since)}`, go: `job:${s.run.job}`, button: "Look", job: s.run.job, key: s.run.key })),
  ];
}

// ---- How it draws
const icon = (d) => `<svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.4"><path d="${d}"/></svg>`, CLOSE = icon("M1 1L9 9M9 1L1 9"), TICK = icon("M1 5.5L4 8L9 2"), NEXT = icon("M3 1L7 5L3 9");
const label = (t) => `<div class="cap top">${t}</div>`, fact = (a, b) => `<div class="fact"><span class="soft">${a}</span><span class="copy">${esc(b)}</span></div>`;
const seg = (list) => `<div class="seg">${list.map(([go, t, on]) => `<button data-do="${go}" class="${on ? "on" : ""}">${t}</button>`).join("")}</div>`;
const head = (t, sub, right = "") => `<div class="head"><div class="grow"><h1 class="cut">${t}</h1><div class="soft cut">${sub}</div></div>${right}</div>`;
const stepList = (steps, at) => steps.map((t, i) => `<div class="row step ${i + 1 === at ? "" : "soft"}">${i + 1 < at ? TICK : i + 1 === at ? NEXT : "<i></i>"}<span class="cut">${esc(t)}</span></div>`).join("");
const stuckOn = (list, j) => list.find((n) => n.key === j.key), again = (n) => n.text.replace(/ in .*/, "");
const line = (...parts) => parts.filter(Boolean).join(" · ");
/** What the line waits for: "memory", "the processor" ("the processor is full: 9 Studios burn 14.2 of 16"), "a free Studio" (kit says "needs 1 more Studio, 0 to give: Studio lets this PC open 12 at most, 12 are open"), else kit's own words. */
const lacks = (w) => (/needs [\d.]+ GB/.test(w.why) ? "for memory" : /needs \d+ more Studio/.test(w.why) ? "for a free Studio" : /^the processor/.test(w.why) ? "for the processor" : /^its Studio starts/.test(w.why) ? (w.why.includes("slow") ? "for a Studio, Roblox is slow" : "for a Studio to start") : `(${w.why})`);
/** The line, one entry for each reason: fifty jobs that wait for the same thing are one thing to read. */
const lineUp = () => [...Map.groupBy(l.waiting, lacks)].map(([on, jobs]) => ({ on, jobs, say: `${jobs.length.toLocaleString("en")} waiting ${on}` }));
/** A narrow window has room for the list alone. */
const view = () => (innerWidth <= 560 ? "list" : ui.view);

/** How a job stands, in one line: what it does, what keeps failing, or how it ended. */
function stand(j, list) {
  const s = stepOf(j), bad = stuckOn(list, j), is = j.ended && day.runs.get(j.key), share = is?.ok ? 1 : (s.at - 0.5) / s.of;
  return { bar: s.of ? `<div class="bar"><i style="transform:scaleX(${share.toFixed(3)})"></i></div>` : "", say: is ? (is.ok ? `<span class="row tight">${TICK}Passed</span>` : `<span class="cut">Failed: ${esc(is.why.split("\n")[0])}</span>`) : bad ? `<span class="row tight"><span class="dot"></span>${again(bad)}</span>` : `<span class="cut" title="${s.of ? `Step ${s.at} of ${s.of}` : ""}">${esc(s.say)}</span>` };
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
  const row = (j) => { const s = stand(j, list); return `<div class="job ${ui.job === j.job ? "sel" : ""} ${j.ended ? "gone" : ""}" data-do="job:${j.job}" data-key="${j.job}" tabindex="0"><span class="cut" title="${esc(j.title)}">${esc(j.title)}<span class="soft chat">${esc(nameOf(j.chat))}</span></span><div class="row does">${s.say}${s.bar}</div><span class="num soft">${age(j)}</span></div>`; };
  return `<div class="page live ${fresh()}" data-key="list">${names.map((g) => `<div class="group ${groups.get(g).every((j) => j.ended) ? "gone" : ""}" data-key="g:${esc(g)}">${names.length > 1 || g !== OTHER ? `<div class="cap">${esc(g)}</div>` : ""}${groups.get(g).map(row).join("")}</div>`).join("") || EMPTY}${queue()}</div>`;
}
const EMPTY = '<div class="none">Jobs your agents send show up here.</div>';
/** What waits, under the list and under the wall. A click shows which jobs. */
const queue = () => (l.waiting.length ? `<div class="waits" data-key="waits">${lineUp().map(({ on, jobs, say }) => { const open = ui.open === on; return `<button class="row" data-do="waits:${esc(on)}" aria-expanded="${open}"><span class="turn ${open ? "on" : ""}">${NEXT}</span><span class="cut">${esc(say)}</span></button>${open ? jobs.slice(0, 100).map((w) => `<div class="job" data-key="${w.job}"><span class="cut">${esc(w.title)}<span class="soft chat">${esc(nameOf(w.chat))}</span></span><span class="soft cut">${gameOf(w.chat) === OTHER ? "" : esc(gameOf(w.chat))}</span><span class="num soft">${span(Date.now() - w.since)}</span></div>`).join("") + (jobs.length > 100 ? `<div class="none">and ${jobs.length - 100} more</div>` : "") : ""}`; }).join("")}</div>` : "");
/** Jobs with a picture first; the others are words, and as low as words are. */
function wall(list) {
  const all = atWork().map((j) => [j, pictureOf(j)]), few = all.length < 7 ? "few" : "";
  const tile = ([j, p]) => { const s = stand(j, list); return `<div class="tile ${ui.job === j.job ? "sel" : ""} ${j.ended ? "gone" : ""}" data-do="job:${j.job}" data-key="${j.job}" tabindex="0">${p.url ? `<div class="pic" style="background-image:url(${p.url})">${p.at ? `<span class="flag">Last run, ${clock(p.at)}</span>` : ""}</div>` : ""}<div class="words"><div class="row"><b class="grow cut" title="${esc(j.title)}">${esc(j.title)}</b><span class="num soft">${age(j)}</span></div><div class="soft row">${s.say}</div><div class="cap cut">${esc(from(j))}</div></div>${s.bar}</div>`; };
  const grid = (key, some) => (some.length ? `<div class="wall ${few}" data-key="${key}">${some.map(tile).join("")}</div>` : "");
  return `<div class="page live ${fresh()}" data-key="wall">${grid("pictures", all.filter((x) => x[1].url))}${grid("words", all.filter((x) => !x[1].url))}${all.length ? "" : EMPTY}${queue()}</div>`;
}
function town(list, ps) {
  const p = ps.find((x) => x.stuck), n = p && list.find((x) => x.job === p.stuck.run.job), t = pc?.total ?? 1;
  const card = n && { project: p, title: p.stuck.run.title, say: again(n), url: thumb(p.stuck.run.picture, p.stuck.run.picture_at), go: n.go };
  return townOf(ps, { other: Math.max(0, (pc?.used ?? 0) - (l.studios?.gb ?? 0)) / t, studios: (l.studios?.gb ?? 0) / t, cpu: Math.round(Math.max(0, pc?.cpu ?? 0) / 10) / 10, say: `${Math.round(pc?.used ?? 0)} of ${Math.round(t)} GB` }, l.waiting.length, card);
}

/** What the open job is now: it runs, it was the last run, or it ended this second. None of them: its Studio was lost, he stopped it, or the day is new. */
const opened = () => ui.job && [...l.running, ...day.runs.values(), ...gone].find((j) => j.job === ui.job);
function pane(list) {
  const j = opened(); if (!j) return "";
  const run = j.part !== undefined, s = run ? stepOf(j) : null, bad = stuckOn(list, j), v = jobs.get(j.job), last = day.runs.get(j.key), fails = last && !last.ok && (bad || !run), p = run ? pictureOf(j) : { url: thumb(j.picture, j.picture_at), at: j.picture_at };
  const same = bad && day.chatList(Date.now()).find((c) => c.id === j.chat)?.stuck, printed = run ? "" : (v?.answer?.parts ?? []).map((x) => x.value).filter(Boolean).join("\n"), known = v?.steps.length === s?.of;
  return `<aside class="pane" data-key="pane" data-out="translateX(8px)"><div class="row"><b class="grow cut">${esc(j.title)}</b><button class="bare" data-do="close" title="Close">${CLOSE}</button></div><div class="soft cut">${esc(from(j) || j.folder)}</div><div class="in" data-key="${j.job}">
   ${fails ? `${label(same ? `Failed ${same.n} times since ${clock(same.since)}` : `Failed at ${clock(last.at)}`)}<div class="out copy">${esc(last.why.slice(0, 600))}</div>` : ""}
   ${run ? `${label(s.of ? `${bad ? "Trying again, step" : "Step"} ${s.at} of ${s.of}` : "Now")}${known ? stepList(v.steps, s.at) : `<div>${esc(s.say)}</div>${s.of || !v?.steps.length ? "" : label("Then") + stepList(v.steps, 0)}`}` : ""}
   ${p.url ? `<div class="pic" style="background-image:url(${p.url})"></div><div class="cap">${p.at ? `${run ? "Last run, " : ""}${clock(p.at)}` : "This run"}</div>` : ""}
   ${label("Details")}${run ? fact("Running for", age(j)) + fact("Memory", `${j.gb.toFixed(1)} GB`) : (j.ok ? fact("Passed", clock(j.at)) : "") + fact("Took", span(j.ms)) + (j.n > 1 ? fact("Runs today", line(j.n, j.failed ? `${j.failed} failed` : "")) : "")}
   ${printed ? `${label("Printed")}<div class="out copy">${esc(printed.slice(0, 1500))}</div>` : ""}</div>
   ${ui.says ? `<div>${esc(ui.says)}</div>` : ""}${!run || j.ended ? "" : ui.sure === j.job ? `<div class="soft">Its work so far is lost.</div><div class="row pair"><button data-do="sure:0">Cancel</button><button data-do="stop:${j.job}">Stop now</button></div>` : `<button data-do="sure:${j.job}">Stop this job</button>`}</aside>`;
}

function finished(ps) {
  const all = [...day.runs.values()].filter((r) => !ui.only || gameOf(r.chat) === ui.only), bad = all.filter((r) => !r.ok), shown = (ui.failing ? bad : all).sort((a, b) => b.at - a.at), g = ps.find((p) => p.name === ui.only), runs = `${many(g ? g.jobs : day.done, "run")} today`;
  const row = (r) => `<div class="job ${ui.job === r.job ? "sel" : ""}" data-do="job:${r.job}" data-key="${esc(r.key)}" tabindex="0"><span class="cut" title="${esc(r.title)}">${esc(r.title)}<span class="soft chat">${esc(from(r))}</span></span>${r.ok ? `<span class="row tight soft">${TICK}Passed${r.failed ? ` after ${many(r.failed, "fail")}` : ""}</span>` : `<span class="row tight">${CLOSE}<span class="cut" title="${esc(r.why.slice(0, 300))}">${esc(r.why.split("\n")[0])}</span></span>`}<span class="soft num">${clock(r.at)}</span></div>`;
  return `${head(ui.failing ? `${bad.length.toLocaleString("en")} still failing` : `${many(all.length, "job")} today`, line(runs, ui.failing ? "" : `${bad.length.toLocaleString("en")} still failing`, g?.all ? `${g.done} of ${many(g.all, "step")} done` : ""), `${ps.length > 1 ? `<select data-do="only"><option value="">All games</option>${ps.map((p) => `<option ${p.name === ui.only ? "selected" : ""}>${esc(p.name)}</option>`).join("")}</select>` : ""}${seg([["failing:", "All", !ui.failing], ["failing:1", "Still failing", ui.failing]])}`)}
   <div class="page" data-key="done">${shown.slice(0, 200).map(row).join("") || '<div class="none">Nothing here.</div>'}${shown.length > 200 ? `<div class="none">and ${(shown.length - 200).toLocaleString("en")} more</div>` : ""}</div>`;
}

function thisPc(ps) {
  if (!(pc?.cpu >= 0)) return head("This PC", "Measuring");
  const cpu = ui.cpu, all = cpu ? 100 : pc.total, unit = (v) => (cpu ? `${Math.round(v)}%` : `${v.toFixed(1)} GB`), used = cpu ? pc.cpu : pc.used, studios = Math.min(used, cpu ? ((l.studios?.cpu ?? 0) / pc.cores) * 100 : (l.studios?.gb ?? 0));
  const parts = [["Studios", studios, "var(--kit)"], ["Other programs", used - studios, "var(--rest)"], ["Free", all - used, "var(--up)"]];
  const strip = `<div class="strip">${parts.filter((p) => p[1] > all / 500).map(([, v, c]) => `<i style="flex-grow:${v.toFixed(2)};background:${c}"></i>`).join("")}</div><div class="row keys">${parts.map(([n, v, c]) => `<span class="row tight"><i style="background:${c}"></i>${n}<span class="soft num">${unit(v)}</span></span>`).join("")}</div>`;

  // The day in steps of five minutes, and only what was measured: while the window rests there is a gap. As wide as it is shown, so that its words keep their size.
  const now = Date.now(), STEP = 5 * MINUTE, today = samples.filter((s) => s[0] >= new Date(now).setHours(0, 0, 0, 0)), begin = Math.floor((today[0]?.[0] ?? now) / STEP) * STEP, to = Math.max(now, begin + HOUR);
  const bins = [...Map.groupBy(today, (s) => Math.floor(s[0] / STEP) * STEP)].map(([t, s]) => { const mean = (k) => sum(s, (x) => x[k]) / s.length, u = mean(cpu ? 2 : 1); return [t, u, Math.min(u, mean(cpu ? 4 : 3))]; });
  const W = Math.max(320, (document.querySelector(".view")?.clientWidth ?? 1132) - 48), X = 48, h = 160, x = (t) => Math.min(W, X + ((t - begin) / (to - begin)) * (W - X)), y = (v) => h - (Math.min(v, all) / all) * h, tx = (s, a, b, more = "") => `<text x="${a}" y="${b}" ${more}>${s}</text>`, mid = 'text-anchor="middle"';
  const block = (t, a, b, c, more = "") => `<path d="M${x(t).toFixed(1)} ${y(a).toFixed(1)}V${y(b).toFixed(1)}H${x(t + STEP).toFixed(1)}V${y(a).toFixed(1)}Z" fill="${c}">${more}</path>`;
  const free = l.waiting.map((q) => /([\d.]+) stay free/.exec(q.why)?.[1]).find(Boolean); if (free) kept("free", +free);
  const lim = all - (kept("free") ?? 0), every = HOUR * Math.max(1, Math.ceil((to - begin) / HOUR / Math.min(8, W / 80))), marks = []; for (let t = Math.ceil(begin / HOUR) * HOUR; t < to; t += every) marks.push(t);
  const graph = bins.length < 2 ? '<div class="none">The graph begins now and grows while this window is open.</div>' : `<svg viewBox="0 0 ${W} ${h + 24}" class="graph">${[0, all / 2, all].map((v, i) => `<path d="M${X} ${y(v)}H${W}" stroke="var(--rule)"/>${tx(cpu ? `${v}%` : i === 2 ? `${Math.round(v)} GB` : Math.round(v), 0, y(v) + 4)}`).join("")}
    ${bins.map(([t, u, s]) => block(t, 0, u - s, "var(--rest)") + block(t, u - s, u, "var(--kit)")).join("")}${cpu || !kept("free") ? "" : `<path d="M${X} ${y(lim)}H${W}" stroke="var(--ink)" stroke-dasharray="3 4"/>`}
    ${bins.map(([t, u, s]) => block(t, 0, all, "transparent", `<title>${clock(t)}: Studios ${unit(s)}, other programs ${unit(u - s)}</title>`)).join("")}${marks.filter((t) => x(t) < W - 40).map((t) => tx(hour(new Date(t).getHours()), x(t), h + 20)).join("")}</svg>`;

  const T = ps.filter((p) => p.ms && p.name !== OTHER).sort((a, b) => b.ms - a.ms).slice(0, 5), B = T.length && W > 700 ? Math.round((W - 48) / 2) : W, last = new Date(now).getHours(), first = Math.max(0, Math.min(last, day.hours.findIndex((n) => n))), J = day.hours.slice(first, last + 1), most = Math.max(1, ...J), bw = Math.min(48, (B - X) / Math.max(6, J.length)), px = (n) => (n / most) * 96;
  const bars = !day.done ? '<div class="none">Nothing yet today</div>' : `<svg viewBox="0 0 ${B} 128" class="graph"><path d="M${X} 104H${B}" stroke="var(--rule)"/>${tx(most.toLocaleString("en"), 0, 14)}${tx(0, 0, 108)}${J.map((a, i) => { const f = day.fails[first + i], at = X + i * bw, up = f ? Math.max(3, px(f)) : 0; return `<rect x="${at}" y="${104 - px(a)}" width="${bw - 4}" height="${px(a)}" fill="var(--kit)"/><rect x="${at}" y="${104 - Math.max(px(a), up)}" width="${bw - 4}" height="${up}" fill="var(--ink)"/>${i % Math.ceil(J.length / 6) ? "" : tx(hour(first + i), at + (bw - 4) / 2, 124, mid)}<rect x="${at}" y="8" width="${bw - 4}" height="96" fill="transparent"><title>${hour(first + i)}: ${a.toLocaleString("en")} finished, ${f.toLocaleString("en")} of them failed</title></rect>`; }).join("")}</svg>`;
  const time = T.map((p) => `<div class="row time"><span class="cut">${esc(p.name)}</span><div class="grow"><i style="width:${(p.ms / T[0].ms) * 100}%"></i></div><span class="soft num">${span(p.ms)}</span></div>`).join("");
  const key = (c, t) => `<span class="row tight"><i style="background:${c}"></i>${t}</span>`;
  return `${head(cpu ? `${Math.round(pc.cpu)}% busy` : `${(pc.total - pc.used).toFixed(1)} GB free`, lineUp().map((w) => esc(w.say)).join(" · ") || "No job waits.", seg([["cpu:", "Memory", !cpu], ["cpu:1", "Processor", cpu]]))}<div class="page pc" data-key="pc">${strip}
    <div class="row"><b class="grow">Today</b>${bins.length > 1 && !cpu && kept("free") ? `<span class="cap">Above the dashed line: ${kept("free")} GB that stay free</span>` : ""}</div>${graph}
    <div class="${B < W ? "two" : ""}"><div><div class="row keys"><b class="grow">Jobs an hour</b>${day.done ? key("var(--kit)", `${day.done.toLocaleString("en")} finished`) + key("var(--ink)", `${sum(day.fails, (n) => n).toLocaleString("en")} failed`) : ""}</div>${bars}</div>${time ? `<div><b>Studio time by game</b>${time}</div>` : ""}</div></div>`;
}

/** The question itself. What he answers is what he was shown: `ui.review` is a copy, and core.ts compares it with the job's file. */
function review() {
  const a = ui.review, live_ = day.published.filter((r) => r.to === a.place).at(-1), mine = [...day.runs.values()].filter((r) => r.folder === a.folder), since = mine.filter((r) => r.failed_at > (live_?.at ?? 0)), bad = since.filter((r) => !r.ok), good = since.length - bad.length, busy = l.running.filter((j) => j.folder === a.folder);
  const shots = mine.filter((r) => r.picture).sort((x, y) => y.picture_at - x.picture_at).slice(0, 3).map((r) => [r, thumb(r.picture, r.picture_at)]).filter((x) => x[1]), go = a.what === "publish" ? "Publish" : a.what === "draft" ? "Save it" : "Run it";
  return `<div class="shade" data-key="ask" data-out="none" data-do="back"><div class="box" data-do="" role="dialog" aria-modal="true" tabindex="-1"><div class="row"><h2 class="grow">${a.what === "publish" ? `Publish ${esc(called(a))}?` : a.what === "draft" ? `Save ${esc(called(a))} on Roblox?` : `Run ${esc(called(a))} in Roblox's cloud?`}</h2><button class="bare" data-do="back" title="Later">${CLOSE}</button></div><div class="soft">${a.what === "publish" ? "Players get it at once. You can't take it back from here." : a.what === "draft" ? "Players do not get it." : "It runs on Roblox's own machines, not on this PC."}</div>
   <div class="facts">${fact("Asks for", a.title)}${a.say ? fact("It says", a.say) : ""}${fact("Last published", live_ ? `${live_.why || "today"}, ${clock(live_.at)}` : "not today")}${fact("Place", a.place)}${fact("Asked by", `${from(a) || "an unknown chat"}, ${span(Date.now() - a.since)} ago`)}</div>
   ${bad.length ? `${label(`${many(bad.length, "job")} still ${bad.length === 1 ? "fails" : "fail"}`)}${bad.slice(0, 4).map((r) => `<div class="row tight">${CLOSE}<span class="cut">${esc(r.title)}</span></div>`).join("")}${bad.length > 4 ? `<div class="soft">and ${bad.length - 4} more</div>` : ""}` : ""}
   ${line(good ? `${good} failed before and ${good === 1 ? "passes" : "pass"} now` : "", busy.length ? `${busy.length} still running` : "") ? `<div class="soft">${line(good ? `${good} failed before and ${good === 1 ? "passes" : "pass"} now` : "", busy.length ? `${busy.length} still running` : "")}</div>` : ""}
   ${shots.length ? `<div class="shots">${shots.map(([r, url]) => `<div class="pic" title="${esc(r.title)}, ${clock(r.picture_at)}" style="background-image:url(${url})"></div>`).join("")}</div>` : ""}
   ${ui.says ? `<div class="row tight"><span class="dot"></span>${esc(ui.says)}</div>` : ""}<div class="row act"><button data-do="no">Don't ${go.toLowerCase()}</button><button class="yes" data-do="yes">${go}</button></div></div></div>`;
}

function shell(list, ps) {
  // What he looks at below stays there when something else comes: by its name, not by its place in the row.
  const id = (n) => n && (n.go ?? n.title), at = Math.max(0, list.findIndex((n) => id(n) === ui.need)), n = list[at], off = ui.review ? "inert" : "", to = (n) => (n ? `data-do="turn:${esc(id(n))}"` : "disabled"), tab = (page, t) => `<button class="tab ${ui.page === page ? "on" : ""}" data-do="page:${page}">${t}</button>`;
  const turn = list.length > 1 ? `<span class="row tight soft num"><button class="bare" ${to(list[at - 1])} title="The one before">${icon("M7 1L3 5L7 9")}</button>${at + 1} of ${list.length}<button class="bare" ${to(list[at + 1])} title="The next one">${NEXT}</button></span>` : "";
  return `<header ${off}>${tab("now", "Now")}${tab("done", "Finished")}${tab("pc", "This PC")}<span class="grow"></span>${ui.page === "now" ? `<div class="views">${seg([["view:list", "List", ui.view === "list"], ["view:wall", "Wall", ui.view === "wall"], ["view:town", "Town", ui.view === "town"]])}</div><button data-do="pause">${l.paused ? "Resume" : "Pause all"}</button>` : ""}</header>
   <main ${off} class="${ui.page === "now" && view() === "town" ? "sea" : ""}"><div class="view">${ui.page === "done" ? finished(ps) : ui.page === "pc" ? thisPc(ps) : working(list, ps)}</div>${ui.page === "pc" ? "" : pane(list)}</main>
   ${n ? `<footer ${off} class="row" data-key="needs" data-out="translateY(8px)"><span class="dot"></span><span class="grow cut"><b>${esc(n.title)}</b><span class="soft chat">${esc(n.text)}</span></span>${turn}${n.go && n.job !== ui.job ? `<button class="yes" data-do="${n.go}">${n.button}</button>` : ""}</footer>` : ""}${ui.review ? review() : ""}`;
}

/** What slid in slides out, as a picture of itself: the page under it is the new one already. */
function leave(x) {
  if (x.dataset?.out && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
    const { left, top, width, height } = x.getBoundingClientRect(), c = x.cloneNode(true);
    c.inert = true; c.style.cssText = `position:fixed;transition:none;left:${left}px;top:${top}px;width:${width}px;height:${height}px`;
    document.documentElement.append(c);
    c.animate({ opacity: [1, 0], transform: ["none", x.dataset.out] }, { duration: 110, easing: "ease-in" }).finished.finally(() => c.remove());
  }
  x.remove();
}
/** Makes `a` what `b` is and keeps every node that can stay: a click, the focus and the scrolled place outlive the second. */
function morph(a, b) {
  // Who is gone goes first, so that nobody who stays has to change places: a node put elsewhere counts as new and slides in again.
  const stay = new Set([...b.childNodes].map((y) => y.dataset?.key));
  for (const x of [...a.childNodes]) if (x.dataset?.key && !stay.has(x.dataset.key)) leave(x);
  for (let i = 0; i < b.childNodes.length; i++) {
    let x = a.childNodes[i]; const y = b.childNodes[i], key = y.dataset?.key;
    if (key && x?.dataset?.key !== key) { const found = [...a.children].find((c) => c.dataset.key === key); if (found) { a.moveBefore(found, x); x = found; } }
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
let shown = "", page = "";
/** Rows slide in when they are new, not when he turns to their page. */
const fresh = () => (page === ui.page + view() ? "on" : "");
function draw() {
  if (error && !l) { document.body.innerHTML = `<div class="page" style="padding:40px"><h1>${esc(error)}</h1></div>`; shown = ""; return; }
  if (!l || !day) return;
  const stuck = day.chatList(Date.now()).filter((c) => c.stuck).map((c) => ({ ...c, run: [...day.runs.values()].filter((r) => r.chat === c.id && !r.ok).sort((a, b) => b.at - a.at)[0] })).filter((s) => s.run);
  const ps = games(stuck);
  if (!ps.some((p) => p.name === ui.only)) ui.only = ""; // a new day begins without yesterday's games
  const html = shell(needs(stuck), ps);
  if (html === shown) return;
  const next = document.createElement("template"); next.innerHTML = html;
  morph(document.body, next.content); shown = html; page = ui.page + view();
  if (ui.review && !document.activeElement.closest(".box")) document.querySelector(".box").focus();
}

// ---- What he does
const DO = {
  view: (v) => { ui.view = v; kept("view", v); ui.job = null; }, page: (p) => { ui.page = p; ui.job = null; }, job: (n) => { if (ui.page === "pc") ui.page = "now"; ui.job = ui.job === +n ? null : +n; ui.sure = 0; }, close: () => { ui.job = null; }, back: () => { ui.review = null; },
  turn: (id) => { ui.need = id; }, waits: (on) => { ui.open = ui.open === on ? "" : on; draw(); document.querySelector("[aria-expanded=true]")?.scrollIntoView({ block: "start" }); }, failing: (v) => { ui.failing = !!v; ui.job = null; }, only: (name) => { ui.page = "done"; ui.only = name; ui.failing = false; ui.job = null; }, cpu: (v) => { ui.cpu = !!v; }, review: (n) => { ui.review = l.asks.find((a) => a.job === +n) ?? null; }, pause: () => pause("", !l.paused),
  sure: (n) => { ui.sure = +n; }, stop: async (n) => { ui.sure = 0; ui.says = "Stopping"; draw(); await ask("stop", { job: +n }); ui.says = ""; ui.job = null; },
  yes: () => answer("yes"), no: () => answer("no"),
};
let answering = false;
async function answer(as) {
  const { job, what, place, file } = ui.review;
  answering = true;
  try { await respond("", job, as, { what, place, file }); ui.review = null; } finally { answering = false; }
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
addEventListener("change", (e) => { if (e.target.dataset.do === "only") { ui.only = e.target.value; ui.job = null; draw(); } });
addEventListener("keydown", (e) => { if (e.key === "Escape") act(ui.review ? "back" : "close"); else if (e.key === "Enter" && e.target.matches("div[data-do]")) act(e.target.dataset.do); });
addEventListener("resize", draw);

let ticking = null;
const tick = () => (ticking ??= (async () => {
  const now = Date.now(), file = dayFile("", now);
  if (day?.file !== file) day = new Day(file);
  const all = await live("", now);
  await day.read(); // after it: who has just ended has his answer in there
  // A Studio that keeps a game open has done its job: nothing of it runs, nothing can be stopped.
  const had = l && now - l.at < 5000 ? l.running : [];
  l = { ...all, at: now, running: all.running.filter((j) => !j.held), kept: all.running.filter((j) => j.held) }; error = "";
  // The last three that ended stay a moment, if they left an answer. (He stopped it: it just goes.)
  const over = had.filter((j) => !l.running.some((r) => r.job === j.job) && day.runs.get(j.key)?.job === j.job).map((j) => ({ ...j, ended: now }));
  gone = [...gone, ...over].filter((j) => now - j.ended < STAYS).slice(-3);
  if (over.length) setTimeout(draw, STAYS);
  const seen = ui.page === "now" && view() === "wall" ? l.running : l.running.filter((j) => j.job === ui.job);
  await Promise.all([measure(now), ...seen.map(look), ui.job && !seen.length ? look({ job: ui.job }) : null]);
  names();
})().catch((e) => { error = e.message; }).finally(() => { ticking = null; draw(); }));
// Nobody looks at a hidden window: it rests, and reads everything again when it comes back.
setInterval(() => { if (!document.hidden) tick(); }, 1000);
document.addEventListener("visibilitychange", () => { if (!document.hidden) tick(); });
tick();
