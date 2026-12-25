// The way out of the page: every file and every number comes through `ask`, answered by src/main.rs, or by look.mjs while the page is made.
// Below it stand the few calls of node that board/core.ts uses, so that the window runs the very file the board runs.
const web = globalThis.chrome?.webview, open_ = new Map();
let last = 0;
if (web) web.addEventListener("message", ({ data: { id, ok, error } }) => { const p = open_.get(id); open_.delete(id); error === undefined ? p?.[0](ok) : p?.[1](new Error(error)); });
export const ask = web
  ? (what, more = {}) => new Promise((...p) => { open_.set(++last, p); web.postMessage({ ...more, id: last, what }); })
  : async (what, more = {}) => { const r = await (await fetch("/ask", { method: "POST", body: JSON.stringify({ what, ...more }) })).json(); if (r.error !== undefined) throw new Error(r.error); return r.ok; };

/** Files come as base64: a message carries only text. */
export const bytes = (b64) => Uint8Array.fromBase64(b64);

// ---- node:fs/promises, inside kit's folder: its path is "" here, and the host allows nothing outside it
export const readdir = (path) => ask("list", { path });
export const readFile = async (path) => new TextDecoder().decode(bytes(await ask("read", { path, from: 0, most: 4e6 })));
export const stat = (path) => ask("stat", { path });
export const open = async (path) => {
  await stat(path);
  return { read: async (buf, _, most, from) => { const got = bytes(await ask("read", { path, from, most })); buf.set(got); return { bytesRead: got.length }; }, close: async () => {} };
};
/** A file that answers a question is always a new one: the host sees to that itself (`flag` in core.ts). */
export const writeFile = (path, text) => ask("write", { path, text });
export const link = (path, to) => ask("link", { path, to });
export const rm = (path) => ask("rm", { path });
// ---- node:path
export const join = (...p) => p.filter(Boolean).join("/");
export const basename = (p) => p.split(/[\\/]/).pop();
