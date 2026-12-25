// The window frame both designs share.
const X = '<svg viewBox="0 0 10 10"><path d="M0 0L10 10M10 0L0 10"/></svg>', M = '<svg viewBox="0 0 10 10"><path d="M0 5H10"/></svg>', B = '<svg viewBox="0 0 10 10"><rect x=".5" y=".5" width="9" height="9" rx="1"/></svg>';
const bar = (small) => `<div class="bar"><img src="pics/fox.png"><span>studio kit</span>${small ? B + X : M + B + X}</div>`;
const pic = (p) => { const [name, fit] = p.split(" "); return `<div class="pic" style="background-image:url(pics/${name}.jpg)${fit ? ";background-size:contain;background-repeat:no-repeat" : ""}"></div>`; };
