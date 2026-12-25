//! The Town: an island for each game, a house for each step of its chats' to-do lists, a fox for each job that runs.
//! The picture of app/town.js, whose units (1500 x 1072) stay the places here; what comes out is in points.
use crate::op::*;
use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Town {
    /// Between the header and the footer, without the open job.
    pub room: Rect,
    pub games: Vec<Game>,
    pub pc: Pc,
    pub waiting: usize,
    pub card: Option<Card>,
    /// The job that is open: its fox gets a ring.
    pub open: Option<u64>,
    /// What the mouse points at.
    pub over: Option<Hit>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game {
    pub name: String,
    /// To-dos of its chats.
    pub done: usize,
    pub all: usize,
    pub chats: usize,
    /// Jobs of today, said when there are no to-dos.
    pub jobs: usize,
    /// When its last job ended.
    pub last: i64,
    pub running: Vec<Job>,
    pub asks: Option<Ask>,
    pub stuck: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Job {
    pub id: u64,
    pub title: String,
    pub fails: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ask {
    pub job: u64,
    /// "publish", "draft" or "cloud", in kit's words.
    pub what: String,
}

/// Shares from 0 to 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pc {
    pub other: f32,
    pub studios: f32,
    /// In steps of 0.1, or the chimneys never rest.
    pub cpu: f32,
    pub say: String,
}

/// The job that keeps failing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub job: u64,
    pub game: String,
    pub title: String,
    pub say: String,
    pub picture: Option<(PathBuf, i64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Job(u64),
    Game(String),
    /// The question of this job.
    Publish(u64),
    Pc,
    Waiting,
    Card(u64),
}

const SEA: u32 = 0xff16303c;
const WAVE: u32 = 0xff20404d;
const INK: u32 = 0xffededed;
const SOFT: u32 = 0xffa9bdc6;
const NEED: u32 = 0xffff8a2a;
const BG: u32 = 0xff1a1a1a;
const BG_SOFT: u32 = 0xffa3a3a3;
const WELL: u32 = 0xff141414;
const KIT: u32 = 0xff86b0c2;
const SAND: u32 = 0xffd9c48f;
const LIT: u32 = 0xffffd977;
const CRANE: u32 = 0xfff2c14e;
const POLE: u32 = 0xfff0e6cf;
const HULL: u32 = 0xfff2f4f5;

/// Units for a step on the ground and for one up, and from house to house.
const C: f32 = 19.0;
const GAP: f32 = 2.3;
/// The smallest place for a finger or a mouse.
const TARGET: f32 = 24.0;
const NAME: f32 = 180.0;
const MOST: usize = 40;

struct Look {
    ground: u32,
    h: &'static [f32],
    wall: &'static [u32],
    roof: &'static [u32],
}
const GRASS: u32 = 0xff6fa35c;
const LOOKS: [Look; 5] = [
    Look {
        ground: GRASS,
        h: &[2.8, 4.4, 2.0, 5.2, 3.2, 3.8],
        wall: &[0xffe9e4d8, 0xffc9dbe6, 0xfff0cfb4],
        roof: &[0xffc8553d, 0xff4f6d7a, 0xff8a9ba3],
    },
    Look {
        ground: GRASS,
        h: &[1.5, 1.9, 1.5, 2.3],
        wall: &[0xffc79b74, 0xffdcb58c, 0xffb98a63],
        roof: &[0xff8f3029, 0xffa5382f],
    },
    Look {
        ground: 0xff7f8a78,
        h: &[1.6, 2.6, 2.0, 3.4, 1.4],
        wall: &[0xff8b7f72, 0xffa08a76, 0xff74757a],
        roof: &[0xff5a4a42, 0xff6d5a4a],
    },
    Look {
        ground: GRASS,
        h: &[1.8, 2.2, 1.6],
        wall: &[0xffb9a0d6, 0xffcbb8e2],
        roof: &[0xff7d5aa8, 0xff6b4c94],
    },
    Look {
        ground: GRASS,
        h: &[2.2, 1.7, 3.0],
        wall: &[0xffe8e2d4, 0xffcfd8c4],
        roof: &[0xff4f7f9b, 0xffd19a3f],
    },
];
/// The same look for the same name, every day.
fn look_of(name: &str) -> &'static Look {
    let first = |c: char| c.encode_utf16(&mut [0; 2])[0] as u32;
    let n = name.chars().fold(7u32, |n, c| n.wrapping_mul(31).wrapping_add(first(c)));
    &LOOKS[n as usize % LOOKS.len()]
}

fn shade(color: u32, by: f32) -> u32 {
    let part = |at: u32| (((color >> at & 255) as f32 * by).round() as u32) << at;
    0xff000000 | part(16) | part(8) | part(0)
}
fn meet(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}
fn holds(a: &Rect, b: &Rect) -> bool {
    b.x >= a.x && b.y >= a.y && b.x + b.w <= a.x + a.w && b.y + b.h <= a.y + a.h
}
fn both(a: &Rect, b: &Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    rect(x, y, (a.x + a.w).max(b.x + b.w) - x, (a.y + a.h).max(b.y + b.h) - y)
}
fn moved(r: &Rect, (x, y): (f32, f32)) -> Rect {
    rect(r.x + x, r.y + y, r.w, r.h)
}
fn share(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}
/// "1 job", "1,204 jobs"
fn jobs(n: usize) -> String {
    let mut s = n.to_string();
    for at in (1..s.len()).rev().filter(|at| (s.len() - at) % 3 == 0).collect::<Vec<_>>() {
        s.insert(at, ',');
    }
    format!("{s} job{}", if n == 1 { "" } else { "s" })
}

type P3 = (f32, f32, f32);

/// Blocks seen from a corner, three flat shades each, painted back to front.
struct Land {
    o: (f32, f32),
    /// Points for a unit.
    s: f32,
    /// The houses before the one that is drawn now: where on the ground, how high.
    front: Vec<P3>,
    items: Vec<(f32, Op)>,
}
/// If a point lies behind a house: seen from here a house is a hexagon.
fn behind((x, y, z): P3, &(hx, hy, h): &P3) -> bool {
    let (a, b) = ((x - y - hx + hy).abs(), (x + y - hx - hy) / 2.0 - z);
    a < 1.58 && b > a / 2.0 - h + 0.02 && b < 1.58 - a / 2.0
}
impl Land {
    fn new(o: (f32, f32), s: f32) -> Self {
        Land { o, s, front: vec![], items: vec![] }
    }
    fn p(&self, (x, y, z): P3) -> (f32, f32) {
        (self.o.0 + (x - y) * C * self.s, self.o.1 + ((x + y) / 2.0 - z) * C * self.s)
    }
    /// What goes from one point of the ground to another and so high.
    fn around(&self, (x, y, z): P3, w: f32, d: f32, h: f32) -> Rect {
        let (left, right) = (self.p((x, y + d, z)).0, self.p((x + w, y, z)).0);
        let (top, low) = (self.p((x, y, z + h)).1, self.p((x + w, y + d, z)).1);
        rect(left, top, right - left, low - top)
    }
    fn quad(&mut self, key: f32, q: [P3; 4], color: u32) {
        if !self.front.iter().any(|f| q.iter().all(|&p| behind(p, f))) {
            self.items.push((key, Op::Shape { points: q.map(|p| self.p(p)).to_vec(), color }));
        }
    }
    fn walls(&mut self, key: f32, (x, y, z): P3, (w, d, h): P3, c: u32) {
        let (r, l, t) = (x + w, y + d, z + h);
        self.quad(key, [(x, l, z), (r, l, z), (r, l, t), (x, l, t)], shade(c, 0.78));
        self.quad(key, [(r, y, z), (r, l, z), (r, l, t), (r, y, t)], shade(c, 0.58));
    }
    fn block(&mut self, key: f32, at: P3, size: P3, c: u32) {
        self.walls(key, at, size, c);
        let ((x, y, z), (w, d, h)) = (at, size);
        let t = z + h;
        self.quad(key, [(x, y, t), (x + w, y, t), (x + w, y + d, t), (x, y + d, t)], c);
    }
    /// A window on the wall towards us or, `right`, on the right one.
    fn pane(&mut self, key: f32, right: bool, (x, y, z): P3, w: f32, h: f32, c: u32) {
        let (r, l) = if right { (x, y + w) } else { (x + w, y) };
        self.quad(key, [(x, y, z), (r, l, z), (r, l, z + h), (x, y, z + h)], c);
    }
    fn line(&mut self, key: f32, color: u32, wide: f32, dash: f32, q: &[P3]) {
        let points = q.iter().map(|&p| self.p(p)).collect();
        self.items
            .push((key, Op::Line { points, wide: wide * self.s, dash: dash * self.s, color }));
    }
    fn square(&mut self, key: f32, color: u32, wide: f32, dash: f32, at: P3, w: f32, d: f32) {
        let (x, y, z) = at;
        let q = [(x, y, z), (x + w, y, z), (x + w, y + d, z), (x, y + d, z), (x, y, z)];
        self.line(key, color, wide, dash, &q);
    }
    /// A fox that stands here, `big` times as large.
    fn fox(&mut self, key: f32, at: P3, big: f32) {
        let ((x, y), s) = (self.p(at), self.s * big);
        // It grows from its feet.
        let low = y + 2.0 * self.s;
        self.items.push((key, Op::Fox(rect(x - 13.0 * s, low - 26.0 * s, 26.0 * s, 26.0 * s))));
    }
    fn draw(mut self, ops: &mut Vec<Op>) {
        self.items.sort_by(|a, b| a.0.total_cmp(&b.0));
        ops.extend(self.items.into_iter().map(|i| i.1));
    }
}

/// One game on its place. More than 40 steps: a house stands for several.
struct Isle<'a> {
    game: &'a Game,
    look: &'static Look,
    land: Land,
    cols: usize,
    plots: usize,
    built: usize,
    w: f32,
    d: f32,
    /// Around all that is drawn, but for the tip of a crane.
    r: Rect,
    foot: (f32, f32),
    /// Who has a house, and where a click means it.
    foxes: Vec<(usize, &'a Job, Rect)>,
}
impl<'a> Isle<'a> {
    /// `place`: x, y, width and height in units; `o`, `k`: where they begin, points for a unit.
    fn new(game: &'a Game, place: [f32; 4], o: (f32, f32), k: f32) -> Self {
        let look = look_of(&game.name);
        let each = game.all.div_ceil(MOST).max(1);
        let plots = if game.all > 0 { game.all.div_ceil(each) } else { game.chats.clamp(2, MOST) };
        let built = if game.done < game.all { game.done / each } else { plots };
        let cols = (plots as f32 * 1.7).sqrt().ceil() as usize;
        let (w, d) = (cols as f32 * GAP + 0.9, plots.div_ceil(cols) as f32 * GAP + 0.9);
        let high =
            look.h.iter().fold(0.0, |a: f32, &b| a.max(b)) + if game.stuck { 5.0 } else { 2.0 };
        let one = Land::new((0.0, 0.0), 1.0);
        let top = one.p((-0.7, -0.7, 0.0)).1.min(one.p((1.0, 1.0, high)).1);
        let mut r = one.around((-0.7, -0.7, -1.1), w + 1.4, d + 1.4, 0.0);
        r = rect(r.x, top, r.w, r.y + r.h - top);
        let [x, y, pw, ph] = place;
        let z = (pw / r.w).min(ph / r.h).min(1.1);
        let at = (x + (pw - r.w * z) / 2.0, y + (ph - r.h * z) / 2.0);
        let land = Land::new((o.0 + (at.0 - r.x * z) * k, o.1 + (at.1 - r.y * z) * k), z * k);
        let foot = land.p((w + 0.7, d + 0.7, -1.1));
        let r = land.around((-0.7, -0.7, -1.1), w + 1.4, d + 1.4, 0.55);
        let mut isle = Isle { game, look, land, cols, plots, built, w, d, r, foot, foxes: vec![] };
        let tops = (0..built).map(|i| isle.solid(i).y);
        let cloud = game.stuck.then(|| isle.sky().y);
        let top = tops.chain(cloud).fold(r.y, f32::min);
        isle.r = rect(r.x, top, r.w, r.y + r.h - top);
        isle
    }
    fn at(&self, i: usize) -> (f32, f32) {
        (0.7 + (i % self.cols) as f32 * GAP, 0.7 + (i / self.cols) as f32 * GAP)
    }
    fn high(&self, i: usize) -> f32 {
        self.look.h[i * 5 % self.look.h.len()]
    }
    fn solid(&self, i: usize) -> Rect {
        let (x, y) = self.at(i);
        let h = self.high(i) + if i < self.built { 0.28 } else { 0.5 };
        self.land.around((x - 0.1, y - 0.1, 0.0), 1.8, 1.8, h)
    }
    /// The houses that can hide something at this one.
    fn front(&self, i: usize) -> Vec<P3> {
        [(1, 0), (0, 1), (1, 1), (2, 1), (1, 2), (2, 2)]
            .iter()
            .filter(|(c, _)| i % self.cols + c < self.cols)
            .map(|(c, r)| i + c + r * self.cols)
            .filter(|&j| j < self.built)
            .map(|j| (self.at(j).0, self.at(j).1, self.high(j) + 0.28))
            .collect()
    }
    fn cloud(&self) -> (f32, f32) {
        self.land.p((self.w / 2.0 - 0.6, self.d / 2.0 - 0.6, 6.2))
    }
    fn sky(&self) -> Rect {
        let ((x, y), s) = (self.cloud(), self.land.s);
        rect(x - 51.0 * s, y - 34.0 * s, 94.0 * s, 51.0 * s)
    }
    /// The first fox builds the next house, the others are in the last ones. Where two targets lie over each other
    /// the front one has the shared part; where it would cover the other's face, the fox takes the next house.
    fn settle(&mut self, room: &Rect, boats: &[Rect]) {
        let game = self.game;
        let mut jobs = game.running.iter();
        let (mut next, s) = (jobs.next(), self.land.s);
        let cloud = self.sky();
        for n in 0..self.plots {
            let Some(job) = next else { break };
            let i = if self.built < self.plots {
                (self.built + self.plots - n) % self.plots
            } else {
                self.plots - 1 - n
            };
            let (x, y) = self.at(i);
            let (at, size) = (self.land.p((x + 1.75, y + 1.9, 11.0 / C)), TARGET.max(26.0 * s));
            let r = rect(at.0 - size / 2.0, at.1 - size / 2.0, size, size);
            if holds(room, &r)
                && !(game.stuck && cloud.has(at))
                && !boats.iter().any(|b| meet(b, &r))
                && !self.foxes.iter().any(|f| f.2.has(at))
            {
                self.foxes.push((i, job, r));
                next = jobs.next();
            }
        }
        // From the back to the front.
        self.foxes.sort_by_key(|f| f.0 % self.cols + f.0 / self.cols);
    }
    fn draw(mut self, open: Option<u64>, over: Option<&Hit>, ops: &mut Vec<Op>) {
        let (look, w, d) = (self.look, self.w, self.d);
        self.land.block(-99.0, (-0.7, -0.7, -1.1), (w + 1.4, d + 1.4, 0.55), SAND);
        self.land.block(-98.0, (-0.2, -0.2, -0.55), (w + 0.4, d + 0.4, 0.55), look.ground);
        for i in 0..self.plots {
            let ((x, y), h, front) = (self.at(i), self.high(i), self.front(i));
            let lit = self.foxes.iter().any(|f| f.0 == i);
            // Out of whole numbers: houses side by side get the very same.
            let k = (i % self.cols + i / self.cols) as f32 * GAP + 3.0;
            let l = &mut self.land;
            if i < self.built {
                l.front = front;
                l.walls(k, (x, y, 0.0), (1.6, 1.6, h), look.wall[i % look.wall.len()]);
                let roof = look.roof[i * 7 % look.roof.len()];
                l.block(k + 0.1, (x - 0.1, y - 0.1, h), (1.8, 1.8, 0.28), roof);
                let (glass, mut z) = (if lit { LIT } else { 0xff2a3b44 }, 0.4);
                while z + 0.5 < h {
                    for q in [0.25, 0.95] {
                        l.pane(k + 0.05, false, (x + q, y + 1.6, z), 0.42, 0.5, glass);
                        l.pane(k + 0.05, true, (x + 1.6, y + q, z), 0.42, 0.5, glass);
                    }
                    z += 0.95;
                }
                l.front.clear();
            } else if lit {
                let t = h + 0.5;
                l.block(k, (x, y, 0.0), (1.6, 1.6, t * 0.45), 0xffb9b4a8);
                for (a, b) in [(0.0, 1.6), (1.6, 1.6), (1.6, 0.0), (0.0, 0.0)] {
                    l.line(k + 0.2, POLE, 1.6, 0.0, &[(x + a, y + b, 0.0), (x + a, y + b, t)]);
                }
                for z in [t * 0.6, t] {
                    l.square(k + 0.2, POLE, 1.6, 0.0, (x, y, z), 1.6, 1.6);
                }
                l.block(k - 1.5, (x - 0.25, y - 0.25, 0.0), (0.18, 0.18, t + 1.6), CRANE);
                l.block(k - 1.4, (x - 0.25, y - 0.25, t + 1.6), (2.1, 0.18, 0.18), CRANE);
            } else {
                l.square(k - 1.0, 0x70ffffff, 1.3, 4.0, (x, y, 0.0), 1.6, 1.6);
            }
        }
        for (i, job, _) in &self.foxes {
            let (x, y) = self.at(*i);
            let (key, at, l) = (500.0 + x + y, (x + 1.75, y + 1.9, 0.0), &mut self.land);
            if open == Some(job.id) {
                let ((a, b), s) = (l.p(at), l.s);
                let turn = |i: i32| (i as f32 / 24.0 * std::f32::consts::TAU).sin_cos();
                let points = (0..=24).map(turn).map(|(y, x)| (a + 17.0 * s * x, b + 8.0 * s * y));
                let points = points.collect();
                l.items.push((key, Op::Line { points, wide: 2.5 * s, dash: 0.0, color: !0 }));
            }
            l.fox(key, at, if over == Some(&Hit::Job(job.id)) { 1.25 } else { 1.0 });
        }
        let (at, s) = (self.cloud(), self.land.s);
        self.land.draw(ops);
        if self.game.stuck {
            cloud(at, s, ops);
        }
    }
}

fn cloud((x, y): (f32, f32), s: f32, ops: &mut Vec<Op>) {
    let color = 0xff8fa0aa;
    for (a, b, r) in [(-34.0, 0.0, 17.0), (-8.0, -10.0, 24.0), (24.0, -2.0, 19.0)] {
        ops.push(Op::Circle { at: (x + a * s, y + b * s), radius: r * s, color });
    }
    let r = rect(x - 50.0 * s, y, 92.0 * s, 17.0 * s);
    ops.push(Op::Fill { r, round: 8.5 * s, color });
    for (i, q) in [-38.0, -20.0, -2.0, 16.0, 32.0].into_iter().enumerate() {
        let low = (i % 2) as f32 * 8.0;
        for (a, b) in [(q, 26.0 + low), (q - 7.0, 50.0 + low)] {
            let points = vec![(x + a * s, y + b * s), (x + (a - 5.0) * s, y + (b + 14.0) * s)];
            ops.push(Op::Line { points, wide: 2.0 * s, dash: 0.0, color: 0xffa9c3d1 });
        }
    }
}

/// The PC: 32 batteries for its memory, 16 chimneys for its processor.
fn power(pc: &Pc, mut l: Land, ops: &mut Vec<Op>) {
    const TALL: [f32; 16] =
        [0.9, 0.3, 0.6, 0.2, 0.5, 0.8, 0.25, 0.4, 0.7, 0.2, 0.55, 0.3, 0.45, 0.35, 0.6, 0.15];
    let (other, all) = (share(pc.other) * 32.0, (share(pc.other) + share(pc.studios)) * 32.0);
    l.block(-99.0, (-0.7, -0.7, -1.1), (13.0, 6.6, 0.55), 0xff8e959b);
    l.block(-98.0, (-0.2, -0.2, -0.55), (12.0, 5.6, 0.55), 0xffa9b0b5);
    for i in 0..32 {
        let (x, y) = (0.4 + (i % 8) as f32 * 0.85, 0.5 + (i / 8) as f32 * 1.2);
        if (i as f32) < all {
            let color = if (i as f32) < other { 0xff5d666d } else { KIT };
            l.block(x + y + 0.71, (x, y, 0.0), (0.62, 0.8, 1.1), color);
        } else {
            l.square(x + y, 0xff33414a, 1.2, 3.0, (x, y, 0.0), 0.62, 0.8);
        }
    }
    for (i, tall) in TALL.iter().enumerate() {
        let (x, y) = (7.7 + (i % 4) as f32 * 0.95, 0.5 + (i / 4) as f32 * 1.2);
        let h = 0.3 + 6.0 * share(pc.cpu) * tall;
        l.block(x + y + 0.6, (x, y, 0.0), (0.6, 0.6, h), 0xffdfe4e7);
    }
    l.draw(ops);
}

/// What waits for the owner's yes, tied up at its island.
fn boat(mut l: Land, ops: &mut Vec<Op>) {
    l.block(0.0, (0.0, 0.0, -0.9), (5.4, 1.9, 0.7), HULL);
    l.block(1.0, (0.1, 0.2, -0.2), (1.2, 1.5, 1.5), HULL);
    l.pane(1.1, true, (1.3, 0.5, 0.5), 0.9, 0.5, LIT);
    let load = [(0xffc8553d, 1.7, 0xff4f8f5e), (0xff4f7f9b, 2.8, 0xffc8553d), (0xffd19a3f, 3.9, 0)];
    for (i, (low, x, high)) in load.into_iter().enumerate() {
        l.block(2.0 + i as f32, (x, 0.3, -0.2), (0.95, 1.3, 0.8), low);
        if high != 0 {
            l.block(2.5 + i as f32, (x, 0.3, 0.6), (0.95, 1.3, 0.8), high);
        }
    }
    l.line(9.0, HULL, 2.0, 0.0, &[(0.7, 1.0, 1.3), (0.7, 1.0, 3.2)]);
    let ((a, b), s) = (l.p((0.7, 1.0, 3.2)), l.s);
    let flag = [(0.0, 0.0), (26.0, 0.0), (19.0, 7.0), (26.0, 14.0), (0.0, 14.0)];
    let points = flag.iter().map(|(x, y)| (a + x * s, b + y * s)).collect();
    l.items.push((10.0, Op::Shape { points, color: NEED }));
    l.draw(ops);
}

/// The words, and what they must not lie on.
struct Words<'a> {
    room: Rect,
    m: &'a dyn Measure,
    solid: Vec<Rect>,
}
impl Words<'_> {
    /// How far these have to move to lie free, the nearest place first. None: there is no room.
    fn free(&self, these: &[Rect]) -> Option<(f32, f32)> {
        let all = these.iter().skip(1).fold(*these.first()?, |a, b| both(&a, b));
        let (r, edge) = (self.room, 4.0);
        if all.w > r.w - 2.0 * edge || all.h > r.h - 2.0 * edge {
            return None;
        }
        let x = all.x.clamp(r.x + edge, r.x + r.w - edge - all.w) - all.x;
        let y = all.y.clamp(r.y + edge, r.y + r.h - edge - all.h) - all.y;
        let fits = |by| {
            holds(&r, &moved(&all, by))
                && these.iter().all(|t| {
                    let t = moved(t, by);
                    !self.solid.iter().any(|s| meet(s, &t))
                })
        };
        (0..60i32).find_map(|n| {
            (0..=n).find_map(|i| {
                [(i, n), (-i, n), (n, i), (-n, i), (n, -i), (-n, -i), (i, -n), (-i, -n)]
                    .into_iter()
                    .map(|(a, b)| (x + a as f32 * 6.0, y + b as f32 * 6.0))
                    .find(|&by| fits(by))
            })
        })
    }
    /// Lines below each other, the first one's top left at `at` (`mid`: its top middle).
    fn say(
        &mut self,
        (x, y): (f32, f32),
        mid: bool,
        lines: &[(&str, Type, u32)],
        ops: &mut Vec<Op>,
    ) -> Option<Rect> {
        let mut rs = vec![];
        for (i, (text, font, _)) in lines.iter().enumerate() {
            let w = self.m.wide(text, *font).ceil().min(NAME) + 1.0;
            rs.push(rect(if mid { x - w / 2.0 } else { x }, y + 16.0 * i as f32, w, 16.0));
        }
        let by = self.free(&rs)?;
        for (r, &(text, font, color)) in rs.iter_mut().zip(lines) {
            *r = moved(r, by);
            // A little air beside the next one.
            self.solid.push(rect(r.x - 4.0, r.y, r.w + 8.0, r.h));
            let text = text.to_string();
            ops.push(Op::Text { r: *r, text, font, right: false, wrap: false, color, copy: false });
        }
        rs.into_iter().reduce(|a, b| both(&a, &b))
    }
}

/// Who lies where, as x, y, width and height: the one that asks beside the free water, the stuck one above its card,
/// the rest by size.
const FIRST: usize = 2;
const MID: usize = 4;
const PLACES: [[f32; 4]; 5] = [
    [690.0, 100.0, 720.0, 470.0],
    [70.0, 490.0, 620.0, 370.0],
    [90.0, 150.0, 470.0, 310.0],
    [1070.0, 600.0, 380.0, 300.0],
    [735.0, 490.0, 320.0, 320.0],
];
fn places(t: &Town) -> Vec<(&Game, usize)> {
    let carded = |g: &Game| t.card.as_ref().is_some_and(|c| c.game == g.name);
    let mut list: Vec<&Game> = t.games.iter().collect();
    list.sort_by_key(|g| {
        let needs = g.asks.is_some() || g.stuck;
        std::cmp::Reverse((carded(g), needs, g.running.len(), g.last))
    });
    list.truncate(PLACES.len());
    list.sort_by_key(|g| std::cmp::Reverse(if g.all > 0 { g.all } else { g.chats }));
    let asks = list.iter().position(|g| g.asks.is_some());
    let other = |i: &usize| Some(*i) != asks;
    let stuck = (0..list.len()).filter(other).find(|&i| carded(list[i]));
    let stuck = stuck.or_else(|| (0..list.len()).filter(other).find(|&i| list[i].stuck));
    let mut left: Vec<usize> = (0..PLACES.len()).collect();
    left.retain(|&p| !(p == FIRST && asks.is_some() || p == MID && stuck.is_some()));
    let mut left = left.into_iter();
    let mut put: Vec<_> = (list.iter().enumerate())
        .filter_map(|(i, g)| {
            let own =
                if Some(i) == asks { Some(FIRST) } else { stuck.filter(|&s| s == i).map(|_| MID) };
            Some((*g, own.or_else(|| left.next())?))
        })
        .collect();
    put.sort_by_key(|p| p.1);
    put
}

/// What to draw, and what can be clicked: where two lie over each other, the later one is meant.
pub fn town(t: &Town, m: &dyn Measure) -> (Vec<Op>, Vec<Spot<Hit>>) {
    let room = t.room;
    let mut ops = vec![Op::Fill { r: room, round: 0.0, color: SEA }];
    let k = (room.w / 1500.0).min(room.h / 1072.0);
    if k.is_nan() || k < 0.1 {
        return (ops, vec![]);
    }
    // Then there is only room for names.
    let small = k < 0.45;
    let o = (room.x + (room.w - 1500.0 * k) / 2.0, room.y + (room.h - 1072.0 * k) / 2.0);
    let at = |x: f32, y: f32| (o.0 + x * k, o.1 + y * k);
    let units = |x: f32, y: f32, w: f32, h: f32| rect(o.0 + x * k, o.1 + y * k, w * k, h * k);
    // The head of the page lies over the sea.
    let head = rect(room.x, room.y, room.w.min(480.0), 52.0);
    let mut words = Words { room, m, solid: vec![head] };
    let over = t.over.as_ref();

    let mut isles: Vec<Isle> = vec![];
    for (g, p) in places(t) {
        let mut isle = Isle::new(g, PLACES[p], o, k);
        if p == MID
            && let Some(top) = isles.first().filter(|i| meet(&i.r, &isle.r))
        {
            // Only the one at the top reaches into this place: this one goes below it.
            let [x, y, w, h] = PLACES[MID];
            let low = (top.r.y + top.r.h - o.1) / k;
            isle = Isle::new(g, [x, low, w, y + h - low], o, k);
        }
        isles.push(isle);
    }
    for i in &isles {
        words.solid.extend((0..i.built).map(|n| i.solid(n)));
        words.solid.extend(i.game.stuck.then(|| i.sky()));
    }
    let pc = Land::new(at(172.0, 872.0), k);
    words.solid.push(pc.around((0.4, 0.5, 0.0), 6.6, 4.4, 1.1));
    words.solid.push(pc.around((7.7, 0.5, 0.0), 3.5, 4.2, 0.3 + 5.4 * share(t.pc.cpu)));
    let raft = units(644.0, 916.0, 158.0, 112.0);
    if t.waiting > 0 {
        words.solid.push(raft);
    }

    // The boats first: the foxes keep out of their way.
    let mut boats = vec![];
    for i in &isles {
        let Some(ask) = &i.game.asks else { continue };
        let what = match ask.what.as_str() {
            "publish" => "Publish?",
            "draft" => "Save it?",
            _ => "Run it?",
        };
        let up = if small { 0.0 } else { 2.0 * k };
        let (x, y) = (i.foot.0 + 214.0 * k, i.foot.1 - 84.0 * k - up);
        let wide = m.wide(what, Type::CapBold).ceil() + 1.0;
        let hull = rect(x - 36.0 * k, y - 46.0 * k, 140.0 * k, 132.0 * k);
        let word = rect(x, y - 60.0 * k - 12.0, wide, 16.0);
        let Some(by) = words.free(&[hull, word]) else { continue };
        let (hull, word) = (moved(&hull, by), moved(&word, by));
        words.solid.extend([hull, word]);
        boats.push((i.game, ask, what, (x + by.0, y + by.1), word, both(&hull, &word)));
    }
    let taken: Vec<Rect> = boats.iter().map(|b| b.5).collect();
    for i in &mut isles {
        i.settle(&room, &taken);
        words.solid.extend(i.foxes.iter().map(|f| f.2));
        words.solid.extend(i.foxes.iter().filter(|f| f.0 >= i.built).map(|f| i.solid(f.0)));
    }

    // The card, and its line to the fox of that very job, else to its island.
    let card = t.card.as_ref().filter(|_| !small).and_then(|c| {
        let tall = if c.picture.is_some() { 120.0 * k } else { 0.0 };
        let y = (at(0.0, 846.0).1).min(at(0.0, 1064.0).1 - tall - 56.0);
        let r = rect(at(790.0, 0.0).0, y, 192.0, tall + 56.0);
        let r = moved(&r, words.free(&[r])?);
        words.solid.push(r);
        let fox = isles.iter().find_map(|i| {
            let f = i.foxes.iter().find(|f| f.1.id == c.job)?;
            let (x, y) = i.at(f.0);
            Some(i.land.p((x + 1.75, y + 1.9, 24.0 / C)))
        });
        let isle = isles.iter().find(|i| i.game.name == c.game);
        let to = fox.or_else(|| isle.map(|i| (i.foot.0, i.foot.1 - 60.0 * i.land.s)));
        let from = (r.x + r.w / 2.0, r.y);
        if let Some(to) = to {
            words.solid.extend((0..=40).map(|n| {
                let (n, by) = (n as f32 / 40.0, |a: f32, b: f32, n: f32| a + (b - a) * n);
                rect(by(from.0, to.0, n) - 4.0, by(from.1, to.1, n) - 4.0, 8.0, 8.0)
            }));
        }
        Some((c, r, tall, from, to))
    });

    for i in 0..60usize {
        let (x, y) = at((i * 911 % 1500) as f32, ((i * 577 + i % 7 * 60) % 1072) as f32);
        let end = x + (16 + i * 13 % 28) as f32 * k;
        // One under an island is not seen.
        let under = |i: &Isle, x: f32| {
            let l = &i.land;
            let (a, b) = ((x - l.o.0) / C / l.s, (y - l.o.1) / C / l.s);
            let (gx, gy) = (b + a / 2.0, b - a / 2.0);
            gx > 0.0 && gy > 0.0 && gx < i.w && gy < i.d
        };
        if !isles.iter().any(|i| under(i, x) && under(i, end)) {
            let points = vec![(x, y), (end, y)];
            ops.push(Op::Line { points, wide: 2.4 * k, dash: 0.0, color: WAVE });
        }
    }

    // Who can be clicked, in layers: a boat may lie in the corner of the next island's box.
    let (mut spots, mut upper, mut names) = (vec![], vec![], vec![]);
    let spot = |r: Rect, does: Hit, name: String| {
        let (x, y) = (r.x.max(room.x), r.y.max(room.y));
        let (w, h) = ((r.x + r.w).min(room.x + room.w) - x, (r.y + r.h).min(room.y + room.h) - y);
        Spot { r: rect(x, y, w, h), does, role: Role::Button, name, on: false, off: false }
    };
    let boxes: Vec<Rect> = isles.iter().map(|i| i.r).collect();
    // Its words belong to it, unless another island lies between.
    let with = |own: Rect, words: Option<Rect>| {
        let all = words.map_or(own, |w| both(&own, &w));
        if boxes.iter().any(|b| *b != own && meet(b, &all)) { own } else { all }
    };
    for i in isles {
        let g = i.game;
        let mut says = if g.all > 0 {
            format!("{} of {} to-dos", g.done, g.all)
        } else {
            format!("{} today", jobs(g.jobs))
        };
        if !g.running.is_empty() {
            says += &format!(" · {} running", g.running.len());
        }
        let hidden = g.running.len() - i.foxes.len();
        let more = format!("and {hidden} more");
        let mut lines = vec![(g.name.as_str(), Type::CapBold, INK)];
        if !small {
            lines.push((&says, Type::Cap, SOFT));
        } else if hidden > 0 {
            lines.push((&more, Type::Cap, SOFT));
        }
        let low = if small { -3.0 } else { -12.0 };
        let r =
            words.say((i.foot.0 + 64.0 * k, i.foot.1 - 2.0 * k + low), false, &lines, &mut names);
        let does = Hit::Game(g.name.clone());
        if let Some(r) = r.filter(|_| over == Some(&does)) {
            let (w, y) = (m.wide(&g.name, Type::CapBold).min(NAME), r.y + 14.0);
            let points = vec![(r.x, y), (r.x + w, y)];
            names.push(Op::Line { points, wide: 1.0, dash: 0.0, color: INK });
        }
        spots.push(spot(with(i.r, r), does, format!("{}, {says}", g.name)));
        for (_, job, r) in &i.foxes {
            let fails = if job.fails { ", keeps failing" } else { "" };
            upper.push(spot(*r, Hit::Job(job.id), format!("{}{fails}", job.title)));
        }
        i.draw(t.open, over, &mut ops);
    }
    spots.append(&mut upper);
    for (g, ask, what, o, word, r) in boats {
        boat(Land::new(o, k), &mut ops);
        let (text, font) = (what.to_string(), Type::CapBold);
        ops.push(Op::Text {
            r: word,
            text,
            font,
            right: false,
            wrap: false,
            color: NEED,
            copy: false,
        });
        spots.push(spot(r, Hit::Publish(ask.job), format!("{what} {}", g.name)));
    }

    let own = pc.around((-0.7, -0.7, -1.1), 13.0, 6.6, 1.1);
    power(&t.pc, pc, &mut ops);
    let mut lines = vec![("This PC", Type::CapBold, INK), (&t.pc.say, Type::Cap, SOFT)];
    lines.truncate(if small || t.pc.say.is_empty() { 1 } else { 2 });
    let (x, y) = at(404.0, 1050.0);
    let r = words.say((x, y - 28.0), false, &lines, &mut names);
    spots.push(spot(with(own, r), Hit::Pc, format!("This PC, {}", t.pc.say)));

    if t.waiting > 0 {
        let mut l = Land::new(at(680.0, 940.0), k);
        l.block(0.0, (0.0, 0.0, -0.5), (6.4, 1.9, 0.35), 0xffa9784c);
        for i in 0..t.waiting.min(3) {
            l.fox(9.0, (1.1 + i as f32 * 2.1, 1.0, 0.0), 1.0);
        }
        l.draw(&mut ops);
        let (says, (x, y)) = (format!("{} waiting", t.waiting), at(712.0, 1050.0));
        let r = words.say((x, y - 12.0), true, &[(&says, Type::Cap, SOFT)], &mut names);
        spots.push(spot(with(raft, r), Hit::Waiting, says));
    }
    if t.games.len() > boxes.len() {
        let (says, (x, y)) =
            (format!("and {} more", t.games.len() - boxes.len()), at(1290.0, 1050.0));
        words.say((x, y - 12.0), false, &[(&says, Type::Cap, SOFT)], &mut names);
    }

    if let Some((c, r, tall, from, to)) = card {
        if let Some(to) = to {
            ops.push(Op::Line { points: vec![from, to], wide: 1.6 * k, dash: 0.0, color: INK });
            ops.push(Op::Circle { at: to, radius: 5.0 * k, color: INK });
        }
        ops.push(Op::Fill { r, round: 8.0, color: BG });
        if let Some((path, at)) = &c.picture {
            // Round only above: the lower corners are cut off.
            ops.push(Op::Clip(rect(r.x, r.y, r.w, tall)));
            let r = rect(r.x, r.y, r.w, tall + 8.0);
            ops.push(Op::Picture { r, round: 8.0, path: path.clone(), at: *at, none: WELL });
            ops.push(Op::Unclip);
        }
        let y = r.y + tall;
        ops.push(Op::Circle { at: (r.x + 16.0, y + 36.0), radius: 4.0, color: NEED });
        for (x, y, text, font, color) in [
            (12.0, y + 12.0, &c.title, Type::CapBold, INK),
            (28.0, y + 28.0, &c.say, Type::Cap, BG_SOFT),
        ] {
            let (r, text) = (rect(r.x + x, y, r.w - 12.0 - x, 16.0), text.clone());
            ops.push(Op::Text { r, text, font, right: false, wrap: false, color, copy: false });
        }
        spots.push(spot(r, Hit::Card(c.job), format!("{}, {}", c.title, c.say)));
    }
    ops.append(&mut names);
    (ops, spots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write;

    /// About as wide as Segoe UI, rather wider.
    struct Wide;
    impl Measure for Wide {
        fn wide(&self, text: &str, font: Type) -> f32 {
            text.chars().count() as f32 * if font == Type::Cap { 6.2 } else { 6.6 }
        }
        fn high(&self, _: &str, _: Type, _: f32) -> f32 {
            16.0
        }
    }
    const SIZES: [(f32, f32); 5] =
        [(1180.0, 620.0), (860.0, 480.0), (1800.0, 1000.0), (1180.0, 656.0), (440.0, 540.0)];

    fn game(name: &str, done: usize, all: usize, first: u64, running: u64) -> Game {
        let job = |id| Job { id, title: format!("Job {id}"), fails: false };
        let running = (first..first + running).map(job).collect();
        Game { name: name.into(), done, all, chats: 4, jobs: 31, running, ..Game::default() }
    }
    /// The day of swarm/shots/merged/busy-town.png.
    fn busy(w: f32, h: f32) -> Town {
        let mut games = vec![
            game("City", 23, 37, 10, 3),
            game("Hat Trade", 9, 17, 20, 4),
            game("Rounds", 10, 26, 30, 1),
            game("Slime Shop", 23, 36, 40, 4),
        ];
        games[1].stuck = true;
        // Not the first one: the line has to find it.
        games[1].running[2].fails = true;
        games[3].asks = Some(Ask { job: 50, what: "publish".into() });
        let (title, say) = ("Two players trade a hat".into(), "Same error 6 times".into());
        let card = Card { job: 22, game: "Hat Trade".into(), title, say, picture: None };
        let say = "22 of 32 GB · 42% busy".into();
        let pc = Pc { other: 0.32, studios: 0.37, cpu: 0.42, say };
        let room = rect(0.0, 48.0, w, h);
        Town { room, games, pc, waiting: 40, card: Some(card), open: None, over: None }
    }
    /// `n` games, each full of houses, jobs and long names.
    fn full(n: usize, w: f32, h: f32) -> Town {
        let mut t = busy(w, h);
        t.games = (0..n)
            .map(|i| {
                let name = format!("{i} A game with a name that never seems to come to its end");
                let mut g = game(&name, [40, 39, 20, 0, 7][i % 5], 40, i as u64 * 100, 12);
                g.stuck = i % 3 == 1;
                g.asks = (i % 4 == 0).then(|| Ask { job: i as u64, what: "draft".into() });
                g
            })
            .collect();
        t.card = t.games.get(1).map(|g| Card {
            job: 105,
            game: g.name.clone(),
            title: g.name.clone(),
            say: "Same error 6 times".into(),
            picture: Some(("shot.png".into(), 1)),
        });
        t
    }
    /// The lowest island that fits at the top, and the highest in the middle: they would touch.
    fn close(w: f32, h: f32) -> Town {
        let mut t = busy(w, h);
        t.games = vec![game("T1", 0, 19, 10, 3), game("T4", 0, 3, 20, 3)];
        t.games.iter_mut().for_each(|g| g.stuck = true);
        t.card.as_mut().unwrap().game = "T4".into();
        t
    }
    fn words(ops: &[Op]) -> Vec<(Rect, &str)> {
        let word = |op| match op {
            &Op::Text { r, ref text, .. } => Some((r, text.as_str())),
            _ => None,
        };
        ops.iter().filter_map(word).collect()
    }
    fn towns() -> Vec<Town> {
        let sizes = SIZES.iter();
        sizes
            .flat_map(|&(w, h)| {
                (0..10).map(move |n| full(n, w, h)).chain([busy(w, h), close(w, h)])
            })
            .collect()
    }

    #[test]
    fn words_lie_free() {
        for t in towns() {
            let (ops, _) = town(&t, &Wide);
            let all = words(&ops);
            for (i, (a, text)) in all.iter().enumerate() {
                assert!(holds(&t.room, a), "{text} leaves {:?}", t.room);
                for (b, other) in &all[i + 1..] {
                    assert!(!meet(a, b), "{text} on {other} in {:?}", t.room);
                }
                // The colours of a house: its walls, its roof, its windows.
                let house = |c: u32| {
                    let sides = |&w: &u32| [w, shade(w, 0.78), shade(w, 0.58)].contains(&c);
                    LOOKS.iter().any(|l| l.wall.iter().chain(l.roof).any(sides))
                };
                for op in &ops {
                    let Op::Shape { points, color } = op else { continue };
                    if house(*color) {
                        let on = |p: &(f32, f32)| a.has(*p);
                        assert!(!points.iter().any(on), "{text} on a house in {:?}", t.room);
                    }
                }
            }
            for g in t.games.iter().filter(|g| all.iter().all(|w| w.1 != g.name)) {
                let shown = places(&t).iter().any(|p| p.0.name == g.name);
                assert!(!shown, "no name for {} in {:?}", g.name, t.room);
            }
        }
    }

    #[test]
    fn spots_can_be_hit() {
        for t in towns() {
            let (_, spots) = town(&t, &Wide);
            let own = |s: &&Spot<Hit>| matches!(s.does, Hit::Job(_) | Hit::Publish(_));
            let small: Vec<_> = spots.iter().filter(own).collect();
            for (i, s) in spots.iter().enumerate() {
                assert!(holds(&t.room, &s.r), "{s:?} leaves {:?}", t.room);
                assert!(s.r.w >= TARGET - 0.01 && s.r.h >= TARGET - 0.01, "{s:?} is too small");
                for b in &spots[i + 1..] {
                    let games = [&s.does, &b.does].iter().all(|d| matches!(d, Hit::Game(_)));
                    assert!(!games || !meet(&s.r, &b.r), "{s:?} on {b:?}");
                }
            }
            for (i, a) in small.iter().enumerate() {
                let face = (a.r.x + a.r.w / 2.0, a.r.y + a.r.h / 2.0);
                assert!(!small[i + 1..].iter().any(|b| b.r.has(face)), "{a:?} is covered");
            }
            for g in places(&t).iter().map(|p| p.0) {
                assert!(spots.iter().any(|s| s.does == Hit::Game(g.name.clone())));
                let ask = g.asks.as_ref().map(|a| Hit::Publish(a.job));
                assert!(ask.is_none_or(|a| spots.iter().any(|s| s.does == a)), "no boat");
            }
        }
    }

    #[test]
    fn the_line_finds_its_fox() {
        let mut t = busy(1180.0, 656.0);
        let end = |t: &Town| {
            let (ops, spots) = town(t, &Wide);
            let ends = |op: &Op| match op {
                Op::Circle { at, color: INK, .. } => Some(*at),
                _ => None,
            };
            let at = ops.iter().find_map(ends).expect("a line");
            let on = |s: &&Spot<Hit>| s.r.has(at) && !matches!(s.does, Hit::Card(_));
            spots.iter().rev().find(on).map(|s| s.does.clone())
        };
        assert_eq!(end(&t), Some(Hit::Job(22)));
        t.games[1].running.retain(|j| j.id != 22);
        t.card.as_mut().unwrap().job = 99;
        assert_eq!(end(&t), Some(Hit::Game("Hat Trade".into())));
    }

    #[test]
    fn counts_what_does_not_fit() {
        for (w, h) in SIZES {
            let says = |n| {
                let (ops, _) = town(&full(n, w, h), &Wide);
                words(&ops).iter().any(|w| w.1 == "and 4 more")
            };
            assert!(says(9), "{w} x {h}");
        }
        let (ops, spots) = town(&full(0, 1180.0, 620.0), &Wide);
        assert_eq!(spots.len(), 2, "This PC and who waits");
        assert_eq!(ops, town(&full(0, 1180.0, 620.0), &Wide).0);
        assert_eq!(jobs(1204), "1,204 jobs");
        // Nothing here may fall over a room or a number that makes no sense.
        for (w, h) in [(0.0, 0.0), (-5.0, 300.0), (f32::NAN, 1.0), (170.0, 130.0)] {
            let mut t = full(9, w, h);
            t.pc.cpu = f32::NAN;
            t.games[0].done = 90;
            t.games[2].all = 0;
            t.games[2].chats = 100_000;
            town(&t, &Wide);
        }
    }

    #[test]
    fn a_full_town_is_cheap() {
        let t = full(9, 1180.0, 620.0);
        let runs = (0..7).map(|_| {
            let began = std::time::Instant::now();
            let made = town(&t, &Wide);
            (began.elapsed(), made)
        });
        let runs: Vec<_> = runs.collect();
        assert!(runs.iter().all(|r| r.1 == runs[0].1), "the same input, the same town");
        let best = runs.iter().map(|r| r.0).min().unwrap_or_default();
        println!("{} shapes in {best:?}", runs[0].1.0.len());
        assert!(best.as_micros() < 5000, "{best:?}");
    }

    /// To look at: target/town-1180x656.svg and so on, beside what app/town.js makes.
    #[test]
    fn draws_an_svg() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target");
        std::fs::create_dir_all(&dir).unwrap();
        for (name, t) in [
            ("1180x656", busy(1180.0, 656.0)),
            ("860x596", busy(860.0, 596.0)),
            ("full", full(9, 1180.0, 656.0)),
            ("small", full(9, 860.0, 480.0)),
        ] {
            std::fs::write(dir.join(format!("town-{name}.svg")), svg(&t)).unwrap();
        }
    }
    fn svg(t: &Town) -> String {
        let r = t.room;
        let mut s = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='{}' height='{}' viewBox='{} {} {} {}' font-family='Segoe UI' font-size='12'>",
            r.w, r.h, r.x, r.y, r.w, r.h
        );
        let ink = |c: u32| format!("#{:06x}{:02x}", c & 0xffffff, c >> 24);
        let place = |r: &Rect| format!("x='{}' y='{}' width='{}' height='{}'", r.x, r.y, r.w, r.h);
        let list =
            |p: &[(f32, f32)]| p.iter().map(|(x, y)| format!("{x:.2},{y:.2} ")).collect::<String>();
        let cut = |text: &str, w: f32, font: Type| {
            let mut t = text.to_string();
            while Wide.wide(&t, font) > w {
                t.truncate(t.trim_end_matches('…').char_indices().next_back().map_or(0, |c| c.0));
                t.push('…');
            }
            t.replace('&', "&amp;").replace('<', "&lt;")
        };
        for op in &town(t, &Wide).0 {
            match op {
                Op::Fill { r, round, color } => {
                    write!(s, "<rect {} rx='{round}' fill='{}'/>", place(r), ink(*color))
                }
                Op::Text { r, text, font, color, .. } => write!(
                    s,
                    "<text x='{}' y='{}' fill='{}' font-weight='{}'>{}</text>",
                    r.x,
                    r.y + 12.0,
                    ink(*color),
                    if *font == Type::Cap { 400 } else { 600 },
                    cut(text, r.w, *font)
                ),
                Op::Line { points, wide, dash, color } => write!(
                    s,
                    "<polyline points='{}' fill='none' stroke='{}' stroke-width='{wide}' stroke-dasharray='{dash}'/>",
                    list(points),
                    ink(*color)
                ),
                Op::Shape { points, color } => {
                    write!(s, "<polygon points='{}' fill='{}'/>", list(points), ink(*color))
                }
                Op::Circle { at, radius, color } => write!(
                    s,
                    "<circle cx='{}' cy='{}' r='{radius}' fill='{}'/>",
                    at.0,
                    at.1,
                    ink(*color)
                ),
                Op::Fox(r) => write!(s, "<image href='fox.png' {}/>", place(r)),
                Op::Picture { r, none, .. } => write!(s, "<rect {} fill='{}'/>", place(r), ink(*none)),
                _ => Ok(()),
            }
            .unwrap();
        }
        s + "</svg>"
    }
}
