// What the five designs share: the same example hour of work, the window's title bar, small helpers.
// Every number, name and chat is made up; the pictures are kit's own test pictures.
const GAMES = [
  { id: "shop", name: "Slime Shop", done: 9, all: 11, now: "Version 41 waits for your yes", color: "#4caf6e" },
  { id: "city", name: "Palm City", done: 17, all: 28, now: "Lights along the harbour", color: "#4a90d9" },
  { id: "lab", name: "Old Lab", done: 22, all: 40, now: "The lift and the long stairs", color: "#d9604a" },
  { id: "hat", name: "Hat Trade", done: 1, all: 5, now: "Same error 7 times in 54 min", color: "#a06bd0", stuck: true },
];
const OTHER = [
  { id: "wear", name: "Hats and headphones", done: 8, all: 12, now: "Headphones on every head" },
  { id: "fx", name: "Sparks and smoke", done: 5, all: 9, now: "Sparks for the win screen" },
  { id: "store", name: "Store pictures", done: 3, all: 4, now: "Palm City at sunset" },
];
/** The 11 Studios: what each does, step n of m, seconds, picture, memory in GB, processor in %. */
const S = [
  { n: 1, g: "city", title: "Drive away from the gas station", chat: "Harbour chat", part: "holds W for 5 s", at: 3, of: 5, s: 21, pic: "town2", gb: 2.4, cpu: 7 },
  { n: 2, g: "shop", title: "Does Buy take the coins?", chat: "Shop chat", part: 'clicks "Buy"', at: 3, of: 5, s: 12, pic: "player", gb: 1.4, cpu: 4 },
  { n: 3, g: "lab", title: "The lift stops at the top", chat: "Lift chat", part: "takes a picture", at: 4, of: 4, s: 8, pic: "lift", gb: 1.9, cpu: 6 },
  { n: 4, g: "lab", title: "He can climb the stairs", chat: "Stairs chat", part: "holds W", at: 2, of: 3, s: 14, pic: "stairs", gb: 1.9, cpu: 5 },
  { n: 5, g: "lab", title: "Rust on the pipe", chat: "Texture chat", part: "looks up close", at: 1, of: 2, s: 4, pic: "pipe", gb: 1.7, cpu: 3 },
  { n: 6, g: "city", title: "The first message can be closed", chat: "Phone chat", part: "taps the message", at: 2, of: 4, s: 9, pic: "town1", gb: 2.2, cpu: 5 },
  { n: 7, g: "shop", title: "Shop menu on a phone", chat: "Menu chat", part: "taps Blue shield", at: 2, of: 3, s: 11, pic: "menu", gb: 1.3, cpu: 2 },
  { n: 8, g: "hat", title: "Two players trade a hat", chat: "Trade chat", part: "waits for player 2", at: 4, of: 6, s: 15, pic: "late", gb: 2.6, cpu: 6 },
  { n: 9, g: "wear", title: "Headphones on every head", chat: "Hat chat", part: "tries head 3", at: 2, of: 4, s: 6, pic: "phones", gb: 0.9, cpu: 2 },
  { n: 10, g: "fx", title: "Sparks for the win screen", chat: "Effects chat", part: "takes a picture", at: 3, of: 3, s: 5, pic: "boom", gb: 0.8, cpu: 3 },
  { n: 11, g: "shop", title: "Old saves still load", chat: "Save chat", part: "the place opens", at: 1, of: 3, s: 2, pic: "house", gb: 0.7, cpu: 1 },
];
const WAIT = [["Boat turns in 4 seconds", "Boat chat", 2.9, "city"], ["Count parts without an anchor", "Map chat", 1.1, "lab"], ["Late player joins", "Rounds chat", 2.6, "hat"]];
const PC = { all: 32, others: 9.6, kept: 2, cpu: 44, studios: 17.8 };
const of = (id) => [...GAMES, ...OTHER].find((g) => g.id === id);
const I = (d) => `<svg viewBox="0 0 10 10"><path d="${d}"/></svg>`;
const bar = `<div class="bar"><img src="pics/fox.png"><span>studio kit</span>${I("M0 5H10")}${I("M.5 .5H9.5V9.5H.5Z")}${I("M0 0L10 10M10 0L0 10")}</div>`;
const img = (p, style = "") => `<div class="pic" style="background-image:url(pics/${p}.jpg);${style}"></div>`;
/** The same "random" numbers on every load. */
let seed = 11; const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
/** A stacked history: what other apps take, and the Studios on top of it. Values 0 to 1. */
const HIST = Array.from({ length: 120 }, (_, i) => { const u = i / 119, w = Math.min(1, Math.max(0, (u - 0.12) * 5)) * (u > 0.55 && u < 0.62 ? 0.35 : 1); return { mo: 0.3 + 0.02 * Math.sin(i / 7), ms: w * (0.5 + 0.05 * Math.sin(i / 5) + 0.03 * rnd()), co: 0.14 + 0.04 * rnd(), cs: w * (0.26 + 0.1 * Math.sin(i / 3.3) + 0.12 * rnd()) }; });
const area = (w, h, a, b, ca, cb) => { const x = (i) => ((i / 119) * w).toFixed(1), y = (v) => (h - v * h).toFixed(1); const top = (f) => HIST.map((p, i) => `L${x(i)} ${y(f(p))}`).join("");
  return `<svg width="${w}" height="${h}" style="display:block"><path d="M0 ${h}${top((p) => p[a] + p[b])}L${w} ${h}Z" fill="${cb}"/><path d="M0 ${h}${top((p) => p[a])}L${w} ${h}Z" fill="${ca}"/></svg>`; };
