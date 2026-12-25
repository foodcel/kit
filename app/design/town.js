// The town as pieces: one island for each game, the workshop, the PC, the boat with a new version, rain over what is stuck.
const GRASS = "#6fa35c", SAND = "#d9c48f", FOX = 30;
/** One island: a plot for every step of the game. Done: a house. In work: poles and a crane. Not begun: a dashed outline. */
function island(id, ox, oy, cols, rows, style, workers) {
  const g = of(id), l = land(ox, oy), G = 2.3, w = cols * G + 0.9, d = rows * G + 0.9, spots = [];
  l.box(-0.7, -0.7, -1.1, w + 1.4, d + 1.4, 0.55, SAND, -99); l.box(-0.2, -0.2, -0.55, w + 0.4, d + 0.4, 0.55, style.ground ?? GRASS, -98);
  for (let i = 0; i < g.all; i++) {
    const x = 0.7 + (i % cols) * G, y = 0.7 + Math.floor(i / cols) * G, k = x + y + 1.6, lit = workers.includes(i);
    if (i < g.done) {
      const h = style.h(i), c = style.wall[i % style.wall.length], r = style.roof[(i * 7) % style.roof.length];
      l.box(x, y, 0, 1.6, 1.6, h, c, k); l.box(x - 0.1, y - 0.1, h, 1.8, 1.8, 0.28, r, k + 0.1);
      for (let z = 0.4; z + 0.5 < h; z += 0.95) for (const q of [0.25, 0.95]) { const on = lit ? "#ffd977" : "#2a3b44"; l.pane(k + 0.05, 0, x + q, y + 1.6, z, 0.42, 0.5, on); l.pane(k + 0.05, 1, x + 1.6, y + q, z, 0.42, 0.5, on); }
    } else if (lit) {
      const h = style.h(i) + 0.5; l.box(x, y, 0, 1.6, 1.6, h * 0.45, "#b9b4a8", k);
      for (const [a, b] of [[0, 1.6], [1.6, 1.6], [1.6, 0], [0, 0]]) l.line(k + 0.2, "#f0e6cf", 1.6, "", [x + a, y + b, 0], [x + a, y + b, h]);
      for (let z = h * 0.6; z <= h + 0.01; z += h * 0.4) l.line(k + 0.2, "#f0e6cf", 1.6, "", [x, y, z], [x + 1.6, y, z], [x + 1.6, y + 1.6, z], [x, y + 1.6, z], [x, y, z]);
      l.box(x - 0.25, y - 0.25, 0, 0.18, 0.18, h + 1.6, "#f2c14e", k - 1.5); l.box(x - 0.25, y - 0.25, h + 1.6, 2.1, 0.18, 0.18, "#f2c14e", k - 1.4); l.line(k + 0.3, "#f0e6cf", 1, "", [x + 1.5, y - 0.1, h + 1.6], [x + 1.5, y - 0.1, h + 0.2]);
    } else l.line(k - 1, "#ffffff70", 1.3, "4 4", [x, y], [x + 1.6, y], [x + 1.6, y + 1.6], [x, y + 1.6], [x, y]);
    spots[i] = l.p(x + 0.8, y + 0.8, (i < g.done ? style.h(i) + 0.3 : 0.4));
  }
  workers.forEach((i) => { const [a, b] = l.p(0.7 + (i % cols) * G + 1.75, 0.7 + Math.floor(i / cols) * G + 1.9, 0); l.put(i === -1 ? 999 : 0.7 + (i % cols) * G + 0.7 + Math.floor(i / cols) * G + 3.2, `<image href="pics/fox.png" x="${a - 13}" y="${b - 24}" width="26" height="26"/>`); });
  return { svg: l.draw(), spots, l, w, d };
}
const low = (a) => (i) => a[(i * 5) % a.length];
const LOOK = {
  lab: [8, 5, { ground: "#7f8a78", h: low([1.6, 2.6, 2, 3.4, 1.4]), wall: ["#8b7f72", "#a08a76", "#74757a"], roof: ["#5a4a42", "#6d5a4a"] }, [7, 15, 22]],
  city: [7, 4, { h: low([2.8, 4.4, 2, 5.2, 3.2, 3.8]), wall: ["#e9e4d8", "#c9dbe6", "#f0cfb4"], roof: ["#c8553d", "#4f6d7a", "#8a9ba3"] }, [13, 17]],
  shop: [4, 3, { h: low([1.5, 1.9, 1.5, 2.3]), wall: ["#c79b74", "#dcb58c", "#b98a63"], roof: ["#8f3029", "#a5382f"] }, [3, 7, 9]],
  hat: [3, 2, { h: low([1.8]), wall: ["#b9a0d6"], roof: ["#7d5aa8"] }, [1]],
};
// Other things being made: a shed for each, a crate for every piece that is finished.
function workshop(ox, oy) { const l = land(ox, oy); l.box(-0.7, -0.7, -1.1, 10.4, 8.6, 0.55, SAND, -99); l.box(-0.2, -0.2, -0.55, 9.4, 7.6, 0.55, "#8d9a7b", -98);
  OTHER.forEach((o, r) => { const y = 0.5 + r * 2.4; l.box(0.4, y, 0, 1.9, 1.6, 1.7, ["#b8574a", "#d19a3f", "#4f7f9b"][r], y + 1.6); l.box(0.3, y - 0.1, 1.7, 2.1, 1.8, 0.25, "#e8e2d4", y + 1.7); l.pane(y + 1.8, 1, 2.3, y + 0.4, 0, 0.8, 1.1, r < 2 ? "#ffd977" : "#2a3b44");
    for (let i = 0; i < o.all; i++) { const x = 3 + (i % 6) * 0.95, z = y + (i >= 6 ? 0.95 : 0); if (i < o.done) l.box(x, z, 0, 0.7, 0.7, 0.7, "#d8b27a"); else l.line(x + z, "#ffffff70", 1.1, "3 3", [x, z], [x + 0.7, z], [x + 0.7, z + 0.7], [x, z + 0.7], [x, z]); }
    if (r < 2) { const [a, b] = l.p(2.9, y + 1.7); l.put(y + 4.6, `<image href="pics/fox.png" x="${a - 13}" y="${b - 24}" width="26" height="26"/>`); } });
  return l.draw(); }
// The PC: a battery for each GB, a chimney for each core.
function power(ox, oy) { const l = land(ox, oy); l.box(-0.7, -0.7, -1.1, 13, 6.6, 0.55, "#8e959b", -99); l.box(-0.2, -0.2, -0.55, 12, 5.6, 0.55, "#a9b0b5", -98);
  for (let i = 0; i < 32; i++) { const x = 0.4 + (i % 8) * 0.85, y = 0.5 + Math.floor(i / 8) * 1.2, c = i < PC.others ? "#5d666d" : i < PC.others + PC.studios ? "#f2f4f5" : null; if (c) l.box(x, y, 0, 0.62, 0.8, 1.1, c); else l.line(x + y, "#33414a", 1.2, "3 3", [x, y], [x + 0.62, y], [x + 0.62, y + 0.8], [x, y + 0.8], [x, y]); }
  for (let i = 0; i < 16; i++) { const x = 7.7 + (i % 4) * 0.95, y = 0.5 + Math.floor(i / 4) * 1.2, h = 0.3 + 3.2 * [0.9, 0.3, 0.6, 0.2, 0.5, 0.8, 0.25, 0.4, 0.7, 0.2, 0.55, 0.3, 0.45, 0.35, 0.6, 0.15][i]; l.box(x, y, 0, 0.6, 0.6, h, "#dfe4e7"); }
  return l.draw(); }
// A new version, tied up until the owner says yes.
function boat(ox, oy) { const l = land(ox, oy), box = l.box; box(0, 0, -0.9, 5.4, 1.9, 0.7, "#f2f4f5", 0); box(0.1, 0.2, -0.2, 1.2, 1.5, 1.5, "#f2f4f5", 1); l.pane(1.1, 1, 1.3, 0.5, 0.5, 0.9, 0.5, "#ffd977");
  [["#c8553d", 1.7], ["#4f7f9b", 2.8], ["#d19a3f", 3.9]].forEach(([c, x], i) => { box(x, 0.3, -0.2, 0.95, 1.3, 0.8, c, 2 + i); if (i < 2) box(x, 0.3, 0.6, 0.95, 1.3, 0.8, ["#4f8f5e", "#c8553d"][i], 2.5 + i); });
  l.line(9, "#f2f4f5", 2, "", [0.7, 1, 1.3], [0.7, 1, 3.2]); const [a, b] = l.p(0.7, 1, 3.2); l.put(10, `<path d="M${a} ${b}h26l-7 7 7 7h-26z" fill="#ff8a2a"/>`); return l.draw(); }
const cloud = ([hx, hy]) => `<g fill="#8fa0aa"><circle cx="${hx - 34}" cy="${hy}" r="17"/><circle cx="${hx - 8}" cy="${hy - 10}" r="24"/><circle cx="${hx + 24}" cy="${hy - 2}" r="19"/><rect x="${hx - 50}" y="${hy}" width="92" height="17" rx="8.5"/></g><g stroke="#a9c3d1" stroke-width="2" stroke-linecap="round">${[-38, -20, -2, 16, 32].map((x, i) => `<path d="M${hx + x} ${hy + 26 + (i % 2) * 8}l-5 14M${hx + x - 7} ${hy + 50 + (i % 2) * 8}l-5 14"/>`).join("")}</g>`;
