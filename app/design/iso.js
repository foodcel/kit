// A tiny drawing kit for the town: blocks seen from a corner, three flat shades each, painted back to front.
const C = 19, H = 19;
const shade = (hex, k) => "#" + [1, 3, 5].map((i) => Math.max(0, Math.min(255, Math.round(parseInt(hex.slice(i, i + 2), 16) * k))).toString(16).padStart(2, "0")).join("");
function land(ox, oy) {
  const p = (x, y, z = 0) => [ox + (x - y) * C, oy + ((x + y) * C) / 2 - z * H], P = (...q) => q.map((v) => p(...v).map((n) => n.toFixed(1)).join(" ")).join("L");
  const items = [], put = (key, svg) => items.push([key, svg]);
  const face = (d, c) => `<path d="M${d}Z" fill="${c}"/>`;
  const box = (x, y, z, w, d, h, c, key = x + y + (w + d) / 2 + z * 0.01) => put(key,
    face(P([x, y + d, z], [x + w, y + d, z], [x + w, y + d, z + h], [x, y + d, z + h]), shade(c, 0.78)) +
    face(P([x + w, y, z], [x + w, y + d, z], [x + w, y + d, z + h], [x + w, y, z + h]), shade(c, 0.58)) +
    face(P([x, y, z + h], [x + w, y, z + h], [x + w, y + d, z + h], [x, y + d, z + h]), c));
  const line = (key, c, w, dash, ...q) => put(key, `<path d="M${P(...q)}" fill="none" stroke="${c}" stroke-width="${w}"${dash ? ` stroke-dasharray="${dash}"` : ""} stroke-linejoin="round"/>`);
  /** A window on the wall towards us (side 0) or the right wall (side 1). */
  const pane = (key, side, x, y, z, w, h, c) => put(key, face(side ? P([x, y, z], [x, y + w, z], [x, y + w, z + h], [x, y, z + h]) : P([x, y, z], [x + w, y, z], [x + w, y, z + h], [x, y, z + h]), c));
  return { p, box, line, pane, put, draw: () => items.sort((a, b) => a[0] - b[0]).map((i) => i[1]).join("") };
}
