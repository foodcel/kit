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
const ui = { view: kept("view") ?? "list", page: "now", job: null, nth: 0, review: null, failing: false, only: "", cpu: false, sure: 0, says: "" };
let day = null, l = null, error = "", pc = null, before = null, samples = (kept("load") ?? []).filter((s) => s[0] > Date.now() - 24 * HOUR);
const chats = new Map(kept("chats")), jobs = new Map(), pictures = new Map();
const nameOf = (id) => chats.get(id)?.title ?? (id.startsWith("thr_") ? "A chat" : id || "A chat");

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
    chats.delete(id); chats.set(id, { title: c?.title || had?.title || "A chat", todos: c?.todos ?? had?.todos ?? [], read: now });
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

/** Every project of today, by its folder: what is done, who works there, the steps out of its chats' to-do lists. */
function projects(stuck) {
  const all = new Map(), get = (name) => { const f = day.folders.get(name); return all.get(name) ?? all.set(name, { name, jobs: f?.done ?? 0, failed: f?.failed ?? 0, ms: f?.ms ?? 0, ids: new Set(f?.chats), last: f?.last ?? Date.now(), running: [], waiting: [], asks: null, stuck: null }).get(name); };
  for (const name of day.folders.keys()) get(name);
  for (const j of l.running) { const p = get(j.folder); p.running.push(j); p.ids.add(j.chat); }
  for (const j of l.waiting) get(j.folder).waiting.push(j);
  for (const j of l.asks) { const p = get(j.folder); p.asks = j; p.ids.add(j.chat); }
  for (const s of stuck) get(s.run.folder).stuck = s;
  return [...all.values()].map((p) => {
    const todos = [...p.ids].flatMap((id) => chats.get(id)?.todos ?? []);
    return { ...p, chats: p.ids.size, all: todos.length, done: todos.filter((t) => t.status === "completed").length, next: todos.filter((t) => t.status === "pending").map((t) => t.text) };
  }).sort((a, b) => a.name.localeCompare(b.name, "en", { numeric: true }));
}
/** What needs him, the most pressing first. */
function needs(stuck) {
  const wants = { publish: "wants to publish", draft: "wants to save a version on Roblox, not live", cloud: "wants to run in Roblox's cloud" };
  return [
    ...(error ? [{ title: "kit's folder cannot be read", text: error }] : []),
    ...(l.stale !== null ? [{ title: "kit does not answer", text: l.stale ? `since ${clock(l.stale)}, and jobs wait` : "and jobs wait" }] : []),
    ...l.trouble.map((t) => ({ title: t.say, text: `since ${clock(t.since)}` })),
    ...l.asks.map((a) => ({ title: `${a.folder} ${wants[a.what] ?? `asks: ${a.what}`}`, text: a.say, go: `review:${a.job}`, button: "Review" })),
    ...stuck.map((s) => ({ title: `${nameOf(s.id)} is stuck`, text: `Same error ${s.stuck.n} times in ${span(s.run.at - s.stuck.since)}`, go: `job:${s.run.job}`, button: "Look", job: s.run.job, key: s.run.key })),
  ];
}

// ---- How it draws
const arrow = (d) => `<svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.4"><path d="${d}"/></svg>`, CLOSE = arrow("M1 1L9 9M9 1L1 9");
const cap = (t, more = 'class="cap"') => `<div ${more.includes("class=") ? more : `class="cap" ${more}`}>${t}</div>`, fact = (a, b) => `<div class="row fact"><span class="grow soft">${a}</span><span class="num cut">${esc(b)}</span></div>`;
const seg = (list) => `<div class="seg">${list.map(([go, t, on]) => `<button data-do="${go}" class="${on ? "on" : ""}">${t}</button>`).join("")}</div>`;
const head = (t, sub, right = "", more = "") => `<div class="head ${more}"><div class="grow"><h1 class="cut">${t}</h1><div class="soft cut">${sub}</div></div>${right}</div>`;
const stepList = (steps, at, h) => steps.map((t, i) => `<div class="row" style="height:${h}px;gap:8px;${i + 1 === at ? "" : "color:var(--soft)"}">${arrow(i + 1 < at ? "M1 5.5L4 8L9 2" : i + 1 === at ? "M3 1L7 5L3 9" : "")}<span class="cut">${esc(t)}</span></div>`).join("");
const stuckOn = (list, j) => list.find((n) => n.key === j.key);
const again = (n) => n.text.replace(/ in .*/, "");
const hours = () => { const h = new Date().getHours(); return day.hours[h] ? `This hour ${day.hours[h].toLocaleString("en")} finished, ${day.fails[h] || "none"} failed.` : "Nothing finished yet this hour."; };
/** What the line waits for: "memory", "the processor" ("the processor is full: 9 Studios burn 14.2 of 16"), "a free Studio" (kit says "needs 1 more Studio, 0 to give: Studio lets this PC open 12 at most, 12 are open"), else nothing in particular. */
const lacks = (w) => (/needs [\d.]+ GB/.test(w.why) ? "memory" : /needs \d+ more Studio/.test(w.why) ? "a free Studio" : /^the processor/.test(w.why) ? "the processor" : "");
const waits = () => { const on = l.waiting[0] && lacks(l.waiting[0]); return !l.waiting.length ? "" : `${l.waiting.length === 1 ? "1 waits" : `${l.waiting.length} wait`}${on && l.waiting.every((w) => lacks(w) === on) ? ` for ${on}` : ""}. `; };
/** "needs 1.1 GB of memory, 0.2 to give and 2 stay free": the job's own part of it. */
const why = (w) => { const gb = /needs ([\d.]+) GB/.exec(w.why)?.[1]; return gb ? `Needs ${gb} GB` : lacks(w) ? `For ${lacks(w)}` : esc(w.why[0].toUpperCase() + w.why.slice(1)); };

function working(list, ps) {
  const n = l.running.length, title = l.paused ? (n ? `Paused, ${n} still working` : "Paused") : n ? `${n} working` : "Nothing works right now";
  const top = head(title, waits() + hours(), `${seg([["view:list", "List", ui.view === "list"], ["view:wall", "Wall", ui.view === "wall"], ["view:town", "Town", ui.view === "town"]])}<button data-do="pause">${l.paused ? "Go on" : "Pause all"}</button>`, ui.view === "town" ? "sea" : "");
  return top + { list: rows, wall, town }[ui.view](list, ps);
}
function rows(list) {
  const row = (j) => { const s = stepOf(j), bad = stuckOn(list, j); return `<div class="t ${ui.job === j.job ? "sel" : ""}" data-do="job:${j.job}" data-key="${j.job}" tabindex="0"><span class="cut">${esc(j.title)}</span>${bad ? `<span class="row" style="gap:8px"><span class="dot"></span>${again(bad)}</span>` : `<span class="soft cut less">${esc(s.say)}</span>`}<span class="soft num less">${s.of ? `${s.at} of ${s.of}` : ""}</span><span class="soft cut">${esc(j.folder)}</span><span class="soft num" data-since="${j.since}">${span(Date.now() - j.since)}</span></div>`; };
  return `<div class="page now ${opened() ? "beside" : ""}">${l.running.length + l.waiting.length ? `<div class="t cap"><span>Job</span><span class="less">Doing now</span><span class="less">Step</span><span>For</span><span>Time</span></div>` : `<div class="none">The next job shows here by itself.</div>`}${l.running.map(row).join("")}
   ${l.waiting.length ? `<div class="cap" style="padding:18px 12px 6px;margin:0 -12px;border-bottom:1px solid var(--rule)">Waiting</div>${l.waiting.map((w) => `<div class="t soft" data-key="${w.job}"><span class="cut">${esc(w.title)}</span><span class="cut less">${why(w)}</span><span class="less"></span><span class="cut">${esc(w.folder)}</span><span class="num" data-since="${w.since}">${span(Date.now() - w.since)}</span></div>`).join("")}` : ""}
   ${l.kept.length ? `<div class="cap" style="padding:18px 12px 6px;margin:0 -12px;border-bottom:1px solid var(--rule)">Done, the game stays open for the chat's next job</div>${l.kept.map((j) => `<div class="t soft" data-key="${j.job}"><span class="cut">${esc(j.title)}</span><span class="less"></span><span class="less"></span><span class="cut">${esc(j.folder)}</span><span class="num">${span(Date.now() - j.since)}</span></div>`).join("")}` : ""}</div>`;
}
function tile(j, list) {
  const p = pictureOf(j), s = stepOf(j), bad = stuckOn(list, j), v = jobs.get(j.job), known = v?.steps.length && (!s.of || v.steps.length === s.of), rows = bad || !s.of ? 3 : 4, from = Math.max(0, Math.min(s.at - 2, (v?.steps.length ?? 0) - rows));
  return p.url ? `<div class="pic" style="background-image:url(${p.url})"><div class="flag">${bad ? '<span class="dot"></span>' : ""}<span class="grow cut">${bad ? again(bad) : esc(s.say)}</span><span class="soft">${p.say}</span></div></div>`
    : `<div class="pic steps">${known ? stepList(v.steps.slice(from, from + rows), s.at - from, 19) : s.of ? `<span class="soft">${esc(s.say)}</span>` : ""}${bad || !s.of ? `<div class="flag">${bad ? `<span class="dot"></span>${again(bad)}` : esc(s.say)}</div>` : ""}</div>`;
}
const wall = (list) => `<div class="page wall ${opened() ? "beside" : ""}" style="grid-template-columns:repeat(${Math.max(2, (l.running.length < 7 ? 3 : 4) - (opened() || innerWidth < 960 ? 1 : 0))},1fr)">${l.running.map((j) => `<div data-do="job:${j.job}" data-key="${j.job}" tabindex="0">${tile(j, list)}<div class="cut">${esc(j.title)}</div><div class="row soft"><span class="grow cut">${esc(j.folder)}</span><span class="num" data-since="${j.since}">${span(Date.now() - j.since)}</span></div></div>`).join("") || '<div class="none">The next job shows here by itself.</div>'}</div>
  ${l.waiting.length ? `<div class="row wait"><span class="soft">Waiting</span>${l.waiting.slice(0, 4).map((w) => `<span>${esc(short(w.title, 32))}<span class="soft num" style="margin-left:8px">${why(w)}</span></span>`).join("")}${l.waiting.length > 4 ? `<span class="soft">and ${l.waiting.length - 4} more</span>` : ""}</div>` : ""}`;
function town(list, ps) {
  const p = ps.find((x) => x.stuck), n = p && list.find((x) => x.job === p.stuck.run.job), t = pc?.total ?? 1;
  const card = n && { project: p, title: p.stuck.run.title, say: again(n), url: thumb(p.stuck.run.picture, p.stuck.run.picture_at), go: n.go };
  // Drawn again only when something in it has changed: a second going by changes nothing here.
  return `<!--town-->${townOf(ps, { other: Math.max(0, (pc?.used ?? 0) - (l.studios?.gb ?? 0)) / t, studios: (l.studios?.gb ?? 0) / t, cpu: Math.round(Math.max(0, pc?.cpu ?? 0) / 10) / 10, say: `${Math.round(pc?.used ?? 0)} of ${Math.round(t)} GB` }, l.waiting.length, card)}<div class="grow"></div>`;
}

/** What the open job is now: it runs, or it was the last run. Neither: its Studio was lost, he stopped it, or the day is new. */
const opened = () => ui.job && (l.running.find((j) => j.job === ui.job) ?? [...day.runs.values()].find((r) => r.job === ui.job));
/** The open job beside the page: one that runs, or the last run of one that has ended. */
function pane(list) {
  const j = opened(), run = j && j.part !== undefined && j, done = !run && j, v = jobs.get(ui.job);
  if (!j) return "";
  const s = run && stepOf(run), p = run ? pictureOf(run) : { url: thumb(done.picture, done.picture_at), at: done.picture_at, say: "" }, bad = list.find((n) => n.key === j.key), a = v?.answer, failed = day.runs.get(j.key), st = bad && day.chatList(Date.now()).find((c) => c.id === j.chat)?.stuck;
  const printed = (a?.parts ?? []).map((x) => x.value).filter(Boolean).join("\n");
  return `<div class="pane" data-key="${ui.job}"><div class="row" style="margin-bottom:12px"><b class="grow cut">${esc(j.title)}</b><button class="bare" data-do="close" title="Close">${CLOSE}</button></div><div class="in">
   ${p.url ? `<div class="pic" style="background-image:url(${p.url})"></div>${cap(run ? (p.at ? `Picture from the last run, ${clock(p.at)}` : "Picture from this run") : `Picture, ${clock(p.at)}`, 'style="margin:8px 0"')}` : ""}
   ${failed && !failed.ok && (bad || !run) ? `${cap("The error", 'class="cap top"')}<div class="out copy">${esc(failed.why.slice(0, 600))}</div>` : ""}
   ${st ? `${cap(`${st.n} times`, 'class="cap top"')}${fact("First", clock(st.since))}${fact("Last", clock(failed.at))}` : ""}
   ${run ? `${s.of ? `${cap(`${bad ? "Trying again, step" : "Step"} ${s.at} of ${s.of}`, 'class="cap top"')}${v?.steps.length === s.of && !bad ? stepList(v.steps, s.at, 26) : fact("Doing now", s.say)}` : fact("Doing now", s.say) + (v?.steps.length ? cap(many(v.steps.length, "step"), 'class="cap top"') + stepList(v.steps, 0, 26) : "")}<div style="height:12px"></div><div class="row fact"><span class="grow soft">Running for</span><span class="num" data-since="${run.since}">${span(Date.now() - run.since)}</span></div>${fact("Memory", `${run.gb.toFixed(1)} GB`)}`
    : `${cap(done.ok ? "Passed" : "Failed", 'class="cap top"')}${fact("At", clock(done.at))}${fact("Took", span(done.ms))}${done.n > 1 ? fact("Runs today", `${done.n}, ${done.failed} failed`) : ""}`}
   ${fact("For", j.folder)}${fact("Chat", nameOf(j.chat))}${printed && !run ? `${cap("Printed", 'class="cap top"')}<div class="out copy">${esc(printed.slice(0, 1500))}</div>` : ""}</div>${run ? `<button style="margin-top:12px" data-do="stop:${run.job}">${ui.sure === run.job ? "Stop it now? Its work so far is lost" : "Stop this job"}</button>` : ""}${ui.says ? `<div class="soft" style="margin-top:8px">${esc(ui.says)}</div>` : ""}</div>`;
}

const resultOf = (r) => `<span class="cut ${r.ok ? "soft" : ""}">${r.ok ? (r.failed ? `Passed, failed ${r.failed === 1 ? "once" : `${r.failed} times`} before` : "Passed") : `Failed: ${esc(r.why.split("\n")[0])}`}</span>`;
function finished(ps) {
  const all = [...day.runs.values()], bad = all.filter((r) => !r.ok), shown = (ui.failing ? bad : all).filter((r) => !ui.only || r.folder === ui.only).sort((a, b) => b.at - a.at);
  return `${head(`${day.done.toLocaleString("en")} finished today`, `${many(all.length, "different job")}. ${bad.length ? `${bad.length.toLocaleString("en")} of them still fail${bad.length === 1 ? "s" : ""}.` : "None of them fails now."}`, `${seg([["failing:", "All", !ui.failing], ["failing:1", "Still failing", ui.failing]])}<select data-do="only"><option value="">All projects</option>${ps.map((p) => `<option ${p.name === ui.only ? "selected" : ""}>${esc(p.name)}</option>`).join("")}</select>`)}
   <div class="page done now ${opened() ? "beside" : ""}"><div class="t cap"><span>Job</span><span>Result</span><span class="less">For</span><span class="less">Runs</span><span>Last</span></div>${shown.slice(0, 200).map((r) => `<div class="t ${ui.job === r.job ? "sel" : ""}" data-do="job:${r.job}" data-key="${esc(r.key)}" tabindex="0"><span class="cut">${esc(r.title)}</span>${resultOf(r)}<span class="soft cut less">${esc(r.folder)}</span><span class="soft num less">${r.n}</span><span class="soft num">${clock(r.at)}</span></div>`).join("") || '<div class="none">Nothing here.</div>'}${shown.length > 200 ? `<div class="none">and ${shown.length - 200} more</div>` : ""}</div>`;
}

function project(p) {
  const runs = [...day.runs.values()].filter((r) => r.folder === p.name).sort((a, b) => b.at - a.at), it = (a, b = "", go = "") => `<div class="row line" ${go}><span class="grow cut">${esc(a)}</span><span class="soft num" ${typeof b === "number" ? `data-since="${b}"` : ""}>${typeof b === "number" ? span(Date.now() - b) : b}</span></div>`;
  const shots = p.all ? [] : runs.filter((r) => r.picture).slice(0, 8).map((r) => [r, thumb(r.picture, r.picture_at)]).filter((x) => x[1]);
  const isle = p.all ? island(p) : null, [x0, y0, x1, y1] = isle?.box ?? [];
  const sub = `${p.all ? `${p.done} of ${many(p.all, "step")} done. ` : ""}${many(p.jobs, "job")} finished today, ${p.failed || "none"} failed.${p.all ? "" : " Its chats keep no to-do list, so there are no steps."}`;
  return `${head(esc(p.name), sub)}<div class="page last">${p.all ? `<div style="height:4px;border-radius:2px;background:var(--up)"><div style="width:${(p.done / p.all) * 100}%;height:4px;border-radius:2px;background:var(--kit)"></div></div>` : ""}
   <div class="${p.all ? "two" : ""}" style="margin-top:${p.all ? 24 : 0}px"><div>${cap("Working now", 'style="height:24px"')}${p.running.map((j) => it(j.title, j.since)).join("") || '<div class="none">Nothing right now</div>'}
   ${p.waiting.length ? cap("Waiting", 'style="height:24px;margin-top:14px"') + p.waiting.map((w) => it(w.title, w.since)).join("") : ""}
   ${p.next.length ? cap("Next", 'style="height:24px;margin-top:14px"') + p.next.slice(0, 3).map((t) => it(t)).join("") + (p.next.length > 3 ? `<div class="none">and ${p.next.length - 3} more</div>` : "") : ""}</div>
   ${isle ? `<svg viewBox="${x0} ${y0} ${x1 - x0} ${y1 - y0}" style="width:100%;height:300px">${isle.svg}</svg>` : ""}</div>
   ${shots.length ? `${cap("Last pictures", 'style="height:24px;margin-top:24px"')}<div class="wall">${shots.map(([r, url]) => `<div><div class="pic" style="background-image:url(${url})"></div><div class="cut">${esc(r.title)}</div><div class="soft num">${clock(r.picture_at)}</div></div>`).join("")}</div>` : ""}
   ${cap("Last finished", 'style="height:24px;margin-top:24px"')}${runs.slice(0, 12).map((r) => `<div class="t"><span class="cut">${esc(r.title)}</span>${resultOf(r)}<span class="soft cut">${esc(nameOf(r.chat))}</span><span class="soft num">${clock(r.at)}</span></div>`).join("") || '<div class="none">Nothing yet today</div>'}</div>`;
}

function thisPc(ps) {
  if (!(pc?.cpu >= 0)) return head("This PC", "");
  const cpu = ui.cpu, all = cpu ? 100 : pc.total, unit = (v) => (cpu ? `${Math.round(v)}%` : `${v.toFixed(1)} GB`), used = cpu ? pc.cpu : pc.used, ofJob = (j) => (cpu ? (j.cpu / pc.cores) * 100 : j.gb), studios = Math.min(used, cpu ? ((l.studios?.cpu ?? 0) / pc.cores) * 100 : (l.studios?.gb ?? 0));
  // Who holds it now. What is too narrow for its name goes into one part.
  const each = ps.map((p) => [p.name, sum(p.running, ofJob)]).filter((x) => x[1] > 0).sort((a, b) => b[1] - a[1]), wide = each.filter((x) => x[1] / all > 0.08), rest = studios - sum(wide, (x) => x[1]);
  const part = (n, v, c, gap = 0) => (v / all < 0.002 ? "" : `<div style="flex:${v} 0 0;min-width:${v / all > 0.04 ? 0 : 4}px;margin-left:${gap}px"><div style="height:24px;border-radius:3px;background:${c}"></div><div class="cut" style="margin-top:8px">${v / all > 0.04 ? esc(n) : ""}&nbsp;</div><div class="soft num cut">${v / all > 0.04 ? unit(v) : ""}&nbsp;</div></div>`);
  const strip = `<div class="strip">${wide.map(([n, v]) => part(n, v, "var(--kit)")).join("")}${part(wide.length ? "Rest" : "Studios", rest, "var(--kit)")}${part("Other programs", used - studios, "var(--rest)", 12)}${part("Free", all - used, "var(--up)", 12)}</div>`;

  // The day, in steps of five minutes: what was measured while the app was open; else what the finished jobs say of the Studios.
  const now = Date.now(), midnight = new Date(now).setHours(0, 0, 0, 0), first = Math.min(...[day.hours.findIndex((n) => n), new Date(Math.max(midnight, samples.find((s) => s[0] > midnight)?.[0] ?? now)).getHours()].filter((n) => n >= 0)), from = midnight + first * HOUR, to = Math.max(now, from + HOUR);
  const bins = Array.from({ length: Math.ceil((now - from) / (5 * MINUTE)) }, (_, i) => { const t = from + i * 5 * MINUTE, s = samples.filter((x) => x[0] >= t && x[0] < t + 5 * MINUTE), mean = (k) => sum(s, (x) => x[k]) / s.length; return s.length ? [t, cpu ? mean(2) : mean(1), cpu ? mean(4) : mean(3)] : [t, null, cpu ? null : Math.min(all, day.gb[Math.floor((t - midnight) / (5 * MINUTE))] ?? 0)]; });
  // As wide as it is shown, so that its words keep their size.
  const W = Math.max(360, Math.round(document.querySelector(".main")?.clientWidth ?? 1108) - (innerWidth > 1080 ? 80 : 48)), X = 40, R = 122, w = W - X - R, h = 206, x = (t) => X + ((t - from) / (to - from)) * w, y = (v) => h - (Math.min(v, all) / all) * h, tx = (s, a, b, c = "#9c9da1", more = "") => `<text x="${a}" y="${b}" font-size="12" fill="${c}" ${more}>${s}</text>`, mid = 'text-anchor="middle"';
  const bar = (t, a, b, c) => (b - a < all / 400 ? "" : `<path d="M${x(t).toFixed(1)} ${y(a).toFixed(1)}V${y(b).toFixed(1)}H${Math.min(x(to), x(t + 5 * MINUTE)).toFixed(1)}V${y(a).toFixed(1)}Z" fill="${c}"/>`);
  const own = bins.map(([t, u, s]) => (u === null ? bar(t, 0, s ?? 0, "var(--kit)") : bar(t, 0, u - Math.min(s, u), "var(--rest)") + bar(t, u - Math.min(s, u), u, "var(--kit)"))).join("");
  const free = l.waiting.map((q) => /([\d.]+) stay free/.exec(q.why)?.[1]).find(Boolean); if (free) kept("free", +free);
  const lim = all - (kept("free") ?? 0), long = day.long_waits, about = sum(long, (q) => q[0]) / long.length, every = Math.max(1, Math.ceil((to - from) / HOUR / Math.min(6, w / 80))), marks = []; for (let t = first; from + (t - first) * HOUR < to - (to - from) / 24; t += every) marks.push(t);
  const label = (v) => y(v) + 4, at = bins.at(-1), top = at?.[1] ?? null;
  const graph = `<svg viewBox="0 0 ${W} ${h + 24}" style="display:block;width:100%;overflow:visible;margin-top:20px" shape-rendering="crispEdges">${[0, all / 2, all].map((v, i) => `<path d="M${X} ${y(v)}H${W - R}" stroke="#272729"/>${tx(cpu ? `${v}%` : i === 2 ? `${Math.round(v)} GB` : Math.round(v), 0, label(v))}`).join("")}${own}
    ${cpu || !kept("free") ? "" : `<path d="M${X} ${y(lim)}H${W - R}" stroke="#ededee" stroke-dasharray="3 4"/>${tx(`${kept("free")} GB stay free`, W - R + 12, label(lim))}`}${!cpu && long.length ? tx(`${many(long.length, "job")} waited over a minute`, Math.min(W - R - 90, Math.max(X + 90, x(about))), -8, "#ededee", mid) : ""}
    ${top === null ? "" : (studios < all / 400 ? "" : tx("Studios", W - R + 12, Math.min(h - 22, Math.max(cpu ? 10 : 30, label(top - studios / 2))), "#ededee")) + tx("Other programs", W - R + 12, Math.min(h - 2, label((top - studios) / 2)), "#ededee")}${marks.map((t) => tx(hour(t), x(from + (t - first) * HOUR), h + 20)).join("")}</svg>`;

  const last = new Date(now).getHours(), B = Math.round((W - (innerWidth > 1080 ? 48 : 24)) / 2), J = Array.from({ length: Math.max(6, last - first + 1) }, (_, i) => [day.hours[first + i] ?? 0, day.fails[first + i] ?? 0]), most = Math.max(1, ...J.map((j) => j[0])), L = 48, bw = Math.min(48, (B - L) / J.length), cx = (i) => L + i * bw + (bw - 4) / 2;
  const bars = !day.done ? '<div class="none" style="margin-top:10px">Nothing yet today</div>' : `<svg viewBox="0 0 ${B} 142" style="display:block;width:100%;margin-top:8px">${J.map(([a, b], i) => (first + i > last ? "" : `<rect x="${L + i * bw}" y="${92 - (a / most) * 72}" width="${bw - 4}" height="${(a / most) * 72}" rx="2" fill="var(--kit)"/>${tx(bw < 22 && a > 999 ? `${Math.round(a / 1000)}k` : a.toLocaleString("en"), cx(i), 86 - (a / most) * 72, "#9c9da1", mid)}${tx(b || "–", cx(i), 113, b ? "#ededee" : "#6a6b6f", mid)}`)).join("")}${tx("Done", 0, 90)}${tx("Failed", 0, 113)}${J.map((_, i) => (i % Math.max(1, Math.ceil(J.length / 5)) || first + i > last ? "" : tx(hour(first + i), cx(i), 138, "#9c9da1", mid))).join("")}</svg>`;
  const T = [...ps].sort((a, b) => b.ms - a.ms).filter((p) => p.ms).slice(0, 5), time = T.map((p) => `<div class="row" style="height:27px"><span class="cut" style="width:110px">${esc(p.name)}</span><div class="grow"><div style="width:${(p.ms / T[0].ms) * 100}%;height:10px;border-radius:2px;background:var(--kit)"></div></div><span class="soft num" style="width:86px;text-align:right">${span(p.ms)}</span></div>`).join("");
  const next = l.waiting.find((q) => lacks(q) === "memory"), full = { "a free Studio": "Every Studio is busy", "the processor": "The processor is full" }[l.waiting.map(lacks).find(Boolean)], title = (t, r = "") => `<div class="row"><b class="grow">${t}</b><span class="soft num">${r}</span></div>`;
  return `${head(cpu ? (pc.cpu > 90 ? "The processor is full" : "The processor has room") : next ? "No room for another Studio" : full ?? "Room for more Studios", cpu ? `${Math.round(pc.cpu)}% busy.` : `${(pc.total - pc.used).toFixed(1)} GB free. ${next ? `The next job ${why(next).replace("N", "n")}.` : full ? waits() : "No job waits for memory."}`, seg([["cpu:", "Memory", !cpu], ["cpu:1", "Processor", cpu]]))}<div class="page">${strip}
    <div class="row" style="margin-top:28px"><b>Today</b><span class="soft grow cut">${bins.filter((b) => b[1] === null).length > bins.length / 2 ? "Other programs are measured while this window is open" : ""}</span><span class="soft num">now <span class="ink">${cpu ? `${Math.round(used)}%` : `${used.toFixed(1)} of ${Math.round(all)} GB`}</span></span></div>${graph}
    <div class="two" style="margin-top:20px"><div>${title("Jobs an hour", !day.done ? "" : `${day.done.toLocaleString("en")} finished, ${sum(day.fails, (n) => n).toLocaleString("en")} failed`)}${bars}</div><div>${title("Studio time today")}<div style="margin-top:10px">${time || '<div class="none">Nothing yet today</div>'}</div></div></div></div>`;
}

/** The question itself. What he answers is what he was shown: `ui.review` is a copy, and core.ts compares it with the job's file. */
function review(ps) {
  const a = ui.review, p = ps.find((x) => x.name === a.folder), live_ = day.published.filter((r) => r.to === a.place).at(-1), mine = [...day.runs.values()].filter((r) => r.folder === a.folder), bad = mine.filter((r) => r.failed_at > (live_?.at ?? 0)).sort((x, y) => Number(x.ok) - Number(y.ok)).slice(0, 4), shots = mine.filter((r) => r.picture).sort((x, y) => y.picture_at - x.picture_at).slice(0, 3).map((r) => [r, thumb(r.picture, r.picture_at)]).filter((x) => x[1]);
  const f = (k, v) => `<div class="fact"><span class="soft">${k}</span><span class="copy">${esc(v)}</span></div>`, go = a.what === "publish" ? "Publish" : a.what === "draft" ? "Save it" : "Run it";
  return `<div class="shade" data-do="back"><div class="box" data-do="" role="dialog" aria-modal="true"><div class="row"><h2 class="grow">${a.what === "publish" ? `Publish ${esc(a.folder)}?` : a.what === "draft" ? `Save ${esc(a.folder)} on Roblox?` : `Run ${esc(a.folder)} in Roblox's cloud?`}</h2><button class="bare" data-do="back" title="Later">${CLOSE}</button></div><div class="soft" style="margin:4px 0 16px">${a.what === "publish" ? "Players get it at once. You can't take it back from here." : a.what === "draft" ? "Players do not get it." : "It runs on Roblox's own machines, not on this PC."}</div>
   ${shots.length ? `<div style="display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:8px;margin-bottom:14px">${shots.map(([r, url]) => `<div><div class="pic" style="background-image:url(${url})"></div>${cap(esc(r.title), 'class="cap cut" style="margin-top:6px"')}${cap(clock(r.picture_at))}</div>`).join("")}</div>` : ""}
   ${f("Asked by", `${nameOf(a.chat)}, ${span(Date.now() - a.since)} ago`)}${f("The job", a.title)}${a.say ? f("It says", a.say) : ""}${f("Place", a.place)}${f("Published today", live_ ? `${live_.why || "yes"}, ${clock(live_.at)}` : "not yet")}
   ${bad.length ? `${cap(`Failed ${live_ ? "since then" : "today"}`, 'class="cap top"')}${bad.map((r) => `<div class="row" style="height:28px"><span class="grow cut">${esc(r.title)}</span><span class="${r.ok ? "soft" : ""} num">${r.ok ? `passed at ${clock(r.at)}` : "still fails"}</span></div>`).join("")}` : ""}
   ${p?.running.length ? `${cap("Still running", 'class="cap top"')}<div>${p.running.map((j) => esc(j.title)).join(", ")}</div>` : ""}
   ${ui.says ? `<div style="margin-top:14px"><span class="dot" style="margin-right:8px"></span>${esc(ui.says)}</div>` : ""}<div class="row act"><button class="no" data-do="no">Don't ${go.toLowerCase()}</button><button class="yes" data-do="yes">${go}</button></div></div></div>`;
}

function shell(list, ps) {
  const n = list[Math.min(ui.nth, list.length - 1)], turn = list.length > 1 ? `<span class="row soft num" style="gap:4px"><button class="bare" data-do="turn:-1" title="The one before">${arrow("M7 1L3 5L7 9")}</button>${Math.min(ui.nth, list.length - 1) + 1} of ${list.length}<button class="bare" data-do="turn:1" title="The next one">${arrow("M3 1L7 5L3 9")}</button></span>` : "";
  const button = n?.go ? (n.job && n.job === ui.job ? '<button data-do="close">Close</button>' : `<button class="yes" data-do="${n.go}">${n.button}</button>`) : "";
  if (innerWidth < 560) return `<div class="small"><div class="row" style="gap:10px;height:24px;margin-bottom:8px"><img src="${FOX}" width="20" height="20"><b>${l.paused ? "Paused" : `${l.running.length} working`}</b></div><div class="row cap" style="justify-content:space-between;margin-bottom:10px"><span>${waits().replace(". ", "") || "Nothing waits"}</span><span>${day.fails[new Date().getHours()]} failed this hour</span><span>${Math.round(pc?.used ?? 0)} of ${Math.round(pc?.total ?? 0)} GB</span></div>
    <div class="mini">${l.running.map((j) => { const { url } = pictureOf(j); return `<div class="pic ${url ? "" : "word"}" title="${esc(j.title)}" ${url ? `style="background-image:url(${url})"` : ""}>${url ? "" : esc(j.title)}${stuckOn(list, j) ? '<span class="dot"></span>' : ""}</div>`; }).join("")}</div>
    ${n ? `<div style="border-top:1px solid var(--rule);margin:14px -16px 0;padding:12px 16px 0"><div class="row" style="gap:10px"><span class="dot"></span><b class="grow cut">${esc(n.title)}</b>${turn}</div><div class="row" style="margin-top:4px;min-height:32px"><span class="soft grow cut" style="padding-left:18px">${esc(n.text)}</span>${n.button === "Review" ? button : ""}</div></div>` : ""}</div>${ui.review ? review(ps) : ""}`;
  const nav = (go, t, r, on, dot) => `<button data-do="${go}" class="row ${on ? "on" : ""}"><span class="grow cut">${esc(t)}</span>${dot ? '<span class="dot"></span>' : ""}<span class="cap num">${r}</span></button>`, p = ui.page.startsWith("p:") && ps.find((x) => x.name === ui.page.slice(2));
  const body = p ? project(p) : ui.page === "done" ? finished(ps) : ui.page === "pc" ? thisPc(ps) : working(list, ps);
  return `<div class="side">${nav("page:now", "Working now", l.running.length, ui.page === "now")}${nav("page:done", "Finished", day.done.toLocaleString("en"), ui.page === "done")}<div class="list"><div class="cap"><span>${ps.length ? "Projects" : ""}</span>${ps.some((x) => x.all) ? "<span>done</span>" : ""}</div>${ps.map((x) => nav(`page:p:${x.name}`, x.name, x.all ? `${x.done}/${x.all}` : "", x === p, x.asks || x.stuck)).join("")}</div>${nav("page:pc", "This PC", pc ? `${Math.round(pc.used)} of ${Math.round(pc.total)} GB` : "", ui.page === "pc")}</div>
   <div class="main">${body}${ui.job && !p && ui.page !== "pc" ? pane(list) : ""}${n ? `<div class="row bar"><span class="dot"></span><span class="grow cut"><b>${esc(n.title)}</b><span class="soft" style="margin-left:12px">${esc(n.text)}</span></span>${turn}${button}</div>` : '<div class="row bar soft">Nothing needs you.</div>'}</div>${ui.review ? review(ps) : ""}`;
}

/** Makes `a` what `b` is and keeps every node that can stay: a click, the focus and the scrolled place outlive the second. */
function morph(a, b) {
  for (let i = 0; i < b.childNodes.length; i++) {
    let x = a.childNodes[i]; const y = b.childNodes[i], key = y.dataset?.key;
    if (key && x?.dataset?.key !== key) { const found = [...a.children].find((c) => c.dataset.key === key); if (found) { a.insertBefore(found, x); x = found; } }
    if (!x) { a.append(y.cloneNode(true)); continue; }
    if (x.nodeName !== y.nodeName || x.dataset?.key !== key) { a.insertBefore(y.cloneNode(true), x); if (!x.dataset?.key || x.nodeName !== y.nodeName) x.remove(); continue; }
    if (x.nodeType !== 1) { if (x.data !== y.data) x.data = y.data; continue; }
    if (x.isEqualNode(y)) continue;
    for (const { name, value } of [...y.attributes]) if (x.getAttribute(name) !== value) x.setAttribute(name, value);
    for (const { name } of [...x.attributes]) if (!y.hasAttribute(name)) x.removeAttribute(name);
    morph(x, y);
  }
  while (a.childNodes.length > b.childNodes.length) a.lastChild.remove();
}
let shown = "";
function draw() {
  if (error && !l) { document.body.innerHTML = `<div class="page" style="padding:40px"><h1>${esc(error)}</h1></div>`; shown = ""; return; }
  if (!l || !day) return;
  const stuck = day.chatList(Date.now()).filter((c) => c.stuck).map((c) => ({ ...c, run: [...day.runs.values()].filter((r) => r.chat === c.id && !r.ok).sort((a, b) => b.at - a.at)[0] })).filter((s) => s.run);
  const ps = projects(stuck);
  // A new day begins without yesterday's projects and jobs.
  if (ui.page.startsWith("p:") && !ps.some((p) => p.name === ui.page.slice(2))) ui.page = "now";
  if (!ps.some((p) => p.name === ui.only)) ui.only = "";
  const html = shell(needs(stuck), ps);
  if (html === shown) return;
  const next = document.createElement("template"); next.innerHTML = html;
  morph(document.body, next.content); shown = html;
}

// ---- What he does
const DO = {
  view: (v) => { ui.view = v; kept("view", v); ui.job = null; }, page: (p) => { ui.page = p; ui.job = null; }, job: (n) => { if (ui.page.startsWith("p:") || ui.page === "pc") ui.page = "now"; ui.job = ui.job === +n ? null : +n; ui.says = ""; ui.sure = 0; }, close: () => { ui.job = null; }, back: () => { ui.review = null; ui.says = ""; },
  turn: (n) => { ui.nth = Math.max(0, ui.nth + +n); }, failing: (v) => { ui.failing = !!v; ui.job = null; }, cpu: (v) => { ui.cpu = !!v; }, review: (n) => { ui.review = l.asks.find((a) => a.job === +n) ?? null; ui.says = ""; }, pause: () => pause("", !l.paused),
  stop: async (n) => { if (ui.sure !== +n) { ui.sure = +n; return; } ui.sure = 0; ui.says = "Stopping"; draw(); await ask("stop", { job: +n }); ui.says = ""; ui.job = null; },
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
  try { await DO[name]?.(i < 0 ? "" : go.slice(i + 1)); } catch (e) { ui.says = e.message; }
  await tick();
}
addEventListener("click", (e) => { const go = e.target.closest?.("[data-do]")?.dataset.do; if (go && go !== "only") act(go); });
addEventListener("change", (e) => { if (e.target.dataset.do === "only") { ui.only = e.target.value; draw(); } });
addEventListener("keydown", (e) => { if (e.key === "Escape") act(ui.review ? "back" : "close"); else if (e.key === "Enter" && e.target.matches("div[data-do]")) act(e.target.dataset.do); });
addEventListener("resize", draw);

let ticking = null;
const tick = () => (ticking ??= (async () => {
  const now = Date.now(), file = dayFile("", now);
  if (day?.file !== file) day = new Day(file);
  await day.read();
  const all = await live("", now);
  // A Studio that keeps a game open has done its job: nothing of it runs, nothing can be stopped.
  l = { ...all, running: all.running.filter((j) => !j.held), kept: all.running.filter((j) => j.held) }; error = "";
  const seen = ui.page === "now" && ui.view === "wall" || innerWidth < 560 ? l.running : l.running.filter((j) => j.job === ui.job);
  await Promise.all([measure(now), ...seen.map(look), ui.job && !seen.length ? look({ job: ui.job }) : null]);
  names();
})().catch((e) => { error = e.message; }).finally(() => { ticking = null; draw(); }));
// Nobody looks at a hidden window: it rests, and reads everything again when it comes back.
setInterval(() => { if (!document.hidden) tick(); }, 1000);
document.addEventListener("visibilitychange", () => { if (!document.hidden) tick(); });
tick();
