//! The Town: an island for each game, a house for each step of its chats' to-do lists, a fox for each job that runs.
//! What comes out is in points.
use crate::op::*;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

#[derive(Clone, Debug, Default)]
pub struct Town {
    /// Between the header and the footer, without the open job.
    pub room: Rect,
    pub games: Vec<Game>,
    pub pc: Pc,
    pub waiting: usize,
    /// Whose picture may hang at his fox, the most wanted first: what keeps failing, with or without one.
    pub cards: Vec<Card>,
    /// The job that is open: its fox gets a ring.
    pub open: Option<u64>,
    pub mouse: Option<(f32, f32)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game {
    pub name: String,
    /// To-dos of its chats.
    pub done: usize,
    pub all: usize,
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
    /// Step `at` of `of`; 0 of 0: it does not say.
    pub at: usize,
    pub of: usize,
    /// It has just ended: whether it passed.
    pub ended: Option<bool>,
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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub job: u64,
    pub game: String,
    pub title: String,
    pub picture: Option<(PathBuf, i64)>,
    /// "Same error 6 times", or "Last run, 12:34 pm" for a picture that is not of this run, else "".
    pub says: String,
    pub fails: bool,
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
const CARD: u32 = 0xff222222;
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
/// The most plots of an island, and those of a game without to-dos.
const MOST: usize = 40;
const FEW: usize = 4;
/// A fox is never smaller.
const FOX: f32 = 20.0;
const SITE: usize = usize::MAX;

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
    /// Where its 0, 0 is.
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
    /// The same for a place that is already flat.
    fn flat(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (self.o.0 + x * C * self.s, self.o.1 + y * C * self.s)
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
    /// A fox that stands here, `big` times as large. It comes from above and goes there: `here` from 0 to 1. `did`: the
    /// tick or the cross of who has just ended, and how large it is by now.
    fn fox(&mut self, key: f32, at: P3, big: f32, here: f32, did: Option<(bool, f32)>) {
        let ((x, y), size) = (self.p(at), FOX.max(26.0 * self.s) * big);
        // It grows from its feet.
        let low = y + 2.0 * self.s - 8.0 * (1.0 - here);
        let mut ops = vec![];
        faded(here, &mut ops, |ops| {
            ops.push(Op::Fox(rect(x - size / 2.0, low - size, size, size)));
            let Some((ok, k)) = did else { return };
            let (x, y, k) = (x + size * 0.42, low - size * 0.95, k * size / 26.0);
            ops.push(Op::Circle { at: (x, y), radius: 9.0 * k, color: BG });
            let tick = [(-4.0, 0.5), (-1.0, 3.0), (4.0, -3.0)];
            let cross = [[(-3.0, -3.0), (3.0, 3.0)], [(3.0, -3.0), (-3.0, 3.0)]];
            let lines: &[&[(f32, f32)]] = if ok { &[&tick] } else { &[&cross[0], &cross[1]] };
            ops.extend(lines.iter().map(|l| {
                let points = l.iter().map(|p| (x + p.0 * k, y + p.1 * k)).collect();
                Op::Line { points, wide: 1.6 * k, dash: 0.0, color: INK }
            }));
        });
        self.items.extend(ops.into_iter().map(|op| (key, op)));
    }
    fn draw(mut self, ops: &mut Vec<Op>) {
        self.items.sort_by(|a, b| a.0.total_cmp(&b.0));
        ops.extend(self.items.into_iter().map(|i| i.1));
    }
}

/// One game. Its places for houses fill up from the back; above the most of them a house stands for several to-dos,
/// for as many on every island of the picture.
struct Isle<'a> {
    game: &'a Game,
    look: &'static Look,
    id: u64,
    cols: usize,
    plots: usize,
    built: usize,
    w: f32,
    d: f32,
    land: Land,
    /// What it covers, see `group`.
    bodies: Vec<Body>,
    foxes: Vec<Fox<'a>>,
}
/// Who has which place, and where a click means it.
struct Fox<'a> {
    job: &'a Job,
    plot: usize,
    r: Rect,
}
impl<'a> Isle<'a> {
    fn new(game: &'a Game, each: usize) -> Self {
        let (look, id) = (look_of(&game.name), hash(&game.name));
        // Without to-dos it is as small as they get.
        let plots = if game.all > 0 { game.all.div_ceil(each) } else { FEW };
        let built = if game.done < game.all { game.done / each } else { plots };
        let cols = (plots as f32 * 1.7).sqrt().ceil() as usize;
        let (w, d) = (cols as f32 * GAP + 0.9, plots.div_ceil(cols) as f32 * GAP + 0.9);
        let land = Land::new((0.0, 0.0), 1.0);
        Isle { game, look, id, cols, plots, built, w, d, land, bodies: vec![], foxes: vec![] }
    }
    fn at(&self, i: usize) -> (f32, f32) {
        (0.7 + (i % self.cols) as f32 * GAP, 0.7 + (i / self.cols) as f32 * GAP)
    }
    fn high(&self, i: usize) -> f32 {
        self.look.h[i * 5 % self.look.h.len()]
    }
    /// All that it covers when every house stands, in units: it stays where it is while they are built.
    fn body(&self) -> Body {
        let sand = Body::block((-0.7, -0.7, -1.1), (self.w + 1.4, self.d + 1.4, 1.1));
        let house = |i| {
            let (x, y) = self.at(i);
            Body::block((x - 0.1, y - 0.1, 0.0), (1.8, 1.8, self.high(i) + 0.28))
        };
        let all = (0..self.plots).map(house).fold(sand, Body::with);
        if self.game.stuck { all.with(self.sky()) } else { all }
    }
    /// The lowest corner.
    fn foot(&self) -> (f32, f32) {
        (self.w - self.d, (self.w + self.d + 1.4) / 2.0 + 1.1)
    }
    fn boat(&self) -> P3 {
        ((self.w - 5.4) / 2.0, self.d + 1.4, -0.2)
    }
    fn cloud(&self) -> P3 {
        (self.w / 2.0 - 0.6, self.d / 2.0 - 0.6, 6.2)
    }
    fn sky(&self) -> Body {
        let (x, y, z) = self.cloud();
        let (x, y) = (x - y, (x + y) / 2.0 - z);
        Body::of(&rect(x - 51.0 / C, y - 34.0 / C, 94.0 / C, 51.0 / C))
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
    /// The first fox builds the next house, the others are in the last ones, and each stays there while its job runs.
    fn settle(&mut self, seats: &mut HashMap<u64, usize>) {
        let (land, s) = (&self.land, self.land.s);
        let cloud = self.sky().put(land.o, s * C);
        let mut jobs: Vec<&Job> = self.game.running.iter().collect();
        jobs.sort_by_key(|j| !seats.contains_key(&j.id));
        let new: Vec<usize> = std::iter::once(SITE)
            .chain((0..self.built).rev())
            .chain(self.built + 1..self.plots)
            .collect();
        for job in jobs {
            let old = seats.remove(&job.id);
            let fits = |seat: &usize| {
                let plot = if *seat == SITE { self.built } else { *seat };
                let (x, y) = self.at(plot);
                let (at, size) =
                    (land.p((x + 1.75, y + 1.9, 11.0 / C)), TARGET.max(FOX.max(26.0 * s)));
                let r = rect(at.0 - size / 2.0, at.1 - size / 2.0, size, size);
                let free = plot < self.plots
                    && !(self.game.stuck && cloud.has(at))
                    && self
                        .foxes
                        .iter()
                        .all(|f| f.plot != plot && !f.r.has(at) && !r.has(mid(&f.r)));
                free.then_some((*seat, Fox { job, plot, r }))
            };
            if let Some((seat, fox)) = old.iter().chain(&new).find_map(fits) {
                seats.insert(job.id, seat);
                self.foxes.push(fox);
            }
        }
        // From the back to the front.
        self.foxes.sort_by_key(|f| f.plot % self.cols + f.plot / self.cols);
    }
    /// Scaffold and crane of the next house: `up` from the ground, the job so far through its steps.
    fn site(&self, l: &mut Land, plot: usize, up: f32, far: f32) {
        let ((x, y), k) = (self.at(plot), self.key(plot));
        let t = (self.high(plot) + 0.5) * up;
        l.block(k, (x, y, 0.0), (1.6, 1.6, t * (0.12 + 0.6 * far)), 0xffb9b4a8);
        for (a, b) in [(0.0, 1.6), (1.6, 1.6), (1.6, 0.0), (0.0, 0.0)] {
            l.line(k + 0.2, POLE, 1.6, 0.0, &[(x + a, y + b, 0.0), (x + a, y + b, t)]);
        }
        for z in [t * 0.6, t] {
            l.square(k + 0.2, POLE, 1.6, 0.0, (x, y, z), 1.6, 1.6);
        }
        let top = t + 1.6 * up;
        l.block(k - 1.5, (x - 0.25, y - 0.25, 0.0), (0.18, 0.18, top), CRANE);
        l.block(k - 1.4, (x - 0.25, y - 0.25, top), (0.3 + 2.0 * up, 0.18, 0.18), CRANE);
        let hook = x + 0.3 + 1.3 * far;
        l.line(k + 0.3, POLE, 1.2, 0.0, &[(hook, y - 0.07, top), (hook, y - 0.07, top - 0.9 * up)]);
    }
    /// Out of whole numbers: houses side by side get the very same.
    fn key(&self, i: usize) -> f32 {
        (i % self.cols + i / self.cols) as f32 * GAP + 3.0
    }
    fn draw(
        &self,
        open: Option<u64>,
        over: Option<&Hit>,
        gone: &mut Vec<Gone>,
        go: &mut Go,
        ops: &mut Vec<Op>,
    ) {
        let (look, w, d, own) = (self.look, self.w, self.d, self.id);
        let mut l = Land::new(self.land.o, self.land.s);
        l.block(-99.0, (-0.7, -0.7, -1.1), (w + 1.4, d + 1.4, 0.55), SAND);
        l.block(-98.0, (-0.2, -0.2, -0.55), (w + 0.4, d + 0.4, 0.55), look.ground);
        // A new house grows out of the ground.
        let stands = go(("built", own, 0), self.built as f32, self.built as f32);
        for i in 0..self.plots {
            let ((x, y), front) = (self.at(i), self.front(i));
            let (k, lit) = (self.key(i), self.foxes.iter().any(|f| f.plot == i));
            if i < self.built {
                let h = self.high(i) * (0.4 + 0.6 * share(stands - i as f32));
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
            } else if !lit {
                l.square(k - 1.0, 0x70ffffff, 1.3, 4.0, (x, y, 0.0), 1.6, 1.6);
            }
        }
        for f in &self.foxes {
            let (id, (x, y)) = (f.job.id, self.at(f.plot));
            // The step it is at moves on: the fox hops, the house and the hook go up.
            let step = go(("step", id, 0), f.job.at as f32, f.job.at as f32);
            let left = share((f.job.at as f32 - step).abs());
            let far = if f.job.of > 0 { share((step - 0.5) / f.job.of as f32) } else { 0.5 };
            let here = go(("fox", id, 0), 0.0, 1.0);
            let at = (go(("fox", id, 1), x, x), go(("fox", id, 2), y, y));
            if f.plot >= self.built {
                let up = go(("site", id << 8 | f.plot as u64, 0), 0.0, 1.0);
                self.site(&mut l, f.plot, up, far);
            }
            if open == Some(id) {
                let ((a, b), s) = (l.p((at.0 + 1.75, at.1 + 1.9, 0.0)), l.s);
                let turn = |i: i32| (i as f32 / 24.0 * std::f32::consts::TAU).sin_cos();
                let points = (0..=24).map(turn).map(|(y, x)| (a + 17.0 * s * x, b + 8.0 * s * y));
                let ring =
                    Op::Line { points: points.collect(), wide: 2.5 * s, dash: 0.0, color: !0 };
                l.items.push((500.0 + at.0 + at.1, ring));
            }
            let big = if over == Some(&Hit::Job(id)) { 1.25 } else { 1.0 };
            let badge = f.job.ended.map(|ok| (ok, go(("did", id, 0), 0.3, 1.0)));
            let hop = 2.0 * left * (1.0 - left);
            l.fox(500.0 + at.0 + at.1, (at.0 + 1.75, at.1 + 1.9, hop), big, here, badge);
        }
        // Who is no longer there goes, and what it was building with it.
        gone.retain(|g| {
            let here = if g.isle == own { go(("gone", g.job, 0), 1.0, 0.0) } else { 1.0 };
            if g.isle == own && here > 0.0 && g.plot < self.plots {
                if g.plot >= self.built && self.foxes.iter().all(|f| f.plot != g.plot) {
                    self.site(&mut l, g.plot, here, 0.5);
                }
                let (x, y) = self.at(g.plot);
                l.fox(500.0 + x + y, (x + 1.75, y + 1.9, 0.0), 1.0, here, None);
            }
            here > 0.0
        });
        let ((x, y), s) = (l.p(self.cloud()), l.s);
        l.draw(ops);
        if self.game.stuck {
            faded(go(("cloud", own, 0), 0.0, 1.0), ops, |ops| cloud((x, y), s, ops));
        }
    }
}

/// What these add is so strong.
fn faded(alpha: f32, ops: &mut Vec<Op>, body: impl FnOnce(&mut Vec<Op>)) {
    if alpha < 1.0 {
        ops.push(Op::Fade { alpha, dx: 0.0, dy: 0.0 });
    }
    body(ops);
    if alpha < 1.0 {
        ops.push(Op::Unfade);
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
fn power(pc: &Pc, cpu: f32, mut l: Land, ops: &mut Vec<Op>) {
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
        let h = 0.3 + 6.0 * share(cpu) * tall;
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

fn mid(r: &Rect) -> (f32, f32) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

impl Body {
    fn of(r: &Rect) -> Body {
        let (x, y) = (r.x + r.w, r.y + r.h);
        Body([r.x, x, r.y, y, r.y - x / 2.0, y - r.x / 2.0, r.y + r.x / 2.0, y + x / 2.0])
    }
    /// A block, in units of the ground.
    fn block((x, y, z): P3, (w, d, h): P3) -> Body {
        let (r, l, t) = (x + w, y + d, z + h);
        Body([x - l, r - y, (x + y) / 2.0 - t, (r + l) / 2.0 - z, y - t, l - z, x - t, r - z])
    }
    fn with(self, b: Body) -> Body {
        let side =
            |i: usize| if i % 2 == 0 { self.0[i].min(b.0[i]) } else { self.0[i].max(b.0[i]) };
        Body(std::array::from_fn(side))
    }
    /// `k` times as large, and what was at 0, 0 is there.
    fn put(self, (x, y): (f32, f32), k: f32) -> Body {
        let by = [x, y, y - x / 2.0, y + x / 2.0];
        Body(std::array::from_fn(|i| self.0[i] * k + by[i / 2]))
    }
    fn rect(&self) -> Rect {
        let [x, r, y, b, ..] = self.0;
        rect(x, y, r - x, b - y)
    }
    /// How far `b` lies in this one or nearer than `gap`, and its shortest way out. None: they are apart.
    fn off(&self, b: &Body, gap: f32) -> Option<(f32, (f32, f32))> {
        // For each of the four ways: a step across it, and how long the way is that is measured there.
        const WAYS: [(f32, f32, f32); 4] =
            [(1.0, 0.0, 1.0), (0.0, 1.0, 1.0), (-0.4, 0.8, 1.118), (0.4, 0.8, 1.118)];
        let mut best = (f32::MAX, (0.0, 0.0));
        for (i, (x, y, long)) in WAYS.into_iter().enumerate() {
            let on = self.0[2 * i + 1] - b.0[2 * i] + gap * long;
            let back = b.0[2 * i + 1] - self.0[2 * i] + gap * long;
            if on <= 0.0 || back <= 0.0 {
                return None;
            }
            let by = if on < back { on } else { -back };
            if by.abs() / long < best.0 {
                best = (by.abs() / long, (by * x, by * y));
            }
        }
        Some(best)
    }
}

/// What lies together on the sea, around its own 0, 0: an island with its name and its boat. The first body is in
/// units of the ground, words have the same size on every sea.
struct Group {
    id: u64,
    land: Vec<Body>,
    /// From this corner of the land, in units.
    words: Vec<((f32, f32), Body)>,
}
impl Group {
    fn put(&self, at: (f32, f32), k: f32) -> Vec<Body> {
        let words = self.words.iter().map(|((x, y), b)| b.put((at.0 + x * k, at.1 + y * k), 1.0));
        self.land.iter().map(|b| b.put(at, k)).chain(words).collect()
    }
}
fn hull(all: &[Body]) -> Body {
    all.iter().copied().reduce(Body::with).unwrap_or(Body([0.0; 8]))
}

const EDGE: f32 = 12.0;
/// Pushes the groups apart until each lies free in the room, also of what is `fixed`. None: they do not fit.
/// The first `pull` of them come together in the middle as long as nothing is in their way.
fn apart(
    groups: &[Vec<Body>],
    fixed: &[Body],
    room: &Rect,
    mut at: Vec<(f32, f32)>,
    gap: f32,
    pull: usize,
) -> Option<Vec<(f32, f32)>> {
    let hulls: Vec<Rect> = groups.iter().map(|g| hull(g).rect()).collect();
    let (w, h) = (room.w - 2.0 * EDGE, room.h - 2.0 * EDGE);
    if hulls.iter().any(|r| r.w > w || r.h > h) {
        return None;
    }
    let inside = |r: &Rect, (x, y): (f32, f32)| {
        (
            x.max(room.x + EDGE - r.x).min(room.x + EDGE + w - r.x - r.w),
            y.max(room.y + EDGE - r.y).min(room.y + EDGE + h - r.y - r.h),
        )
    };
    let middle = (room.x + room.w * 0.54, room.y + room.h * 0.5);
    at.iter_mut().zip(&hulls).for_each(|(p, r)| *p = inside(r, *p));
    for turn in 0..160 {
        let (mut worst, mut by) = (0.0f32, vec![(0.0, 0.0); at.len()]);
        let there: Vec<Vec<Body>> = groups
            .iter()
            .zip(&at)
            .map(|(g, p)| g.iter().map(|b| b.put(*p, 1.0)).collect())
            .collect();
        for (i, a) in there.iter().enumerate() {
            for (_, (x, y)) in fixed.iter().flat_map(|f| a.iter().filter_map(|a| f.off(a, gap))) {
                worst = worst.max(x.abs().max(y.abs()));
                by[i] = (by[i].0 + x, by[i].1 + y);
            }
            for (j, b) in there.iter().enumerate().skip(i + 1) {
                let all = a.iter().flat_map(|a| b.iter().filter_map(|b| a.off(b, gap)));
                if let Some((far, (x, y))) = all.max_by(|a, b| a.0.total_cmp(&b.0)) {
                    worst = worst.max(far);
                    by[i] = (by[i].0 - x / 2.0, by[i].1 - y / 2.0);
                    by[j] = (by[j].0 + x / 2.0, by[j].1 + y / 2.0);
                }
            }
        }
        // This will not come right any more.
        if turn == 60 && worst > 25.0 {
            return None;
        }
        let drawn = if turn < 100 { pull } else { 0 };
        if worst < 0.5 && drawn == 0 {
            return Some(at);
        }
        for (i, p) in at.iter_mut().enumerate() {
            let (mut x, mut y) = by[i];
            if i < drawn {
                let (a, b) = mid(&hulls[i]);
                (x, y) = (x + (middle.0 - a - p.0) * 0.02, y + (middle.1 - b - p.1) * 0.02);
            }
            *p = inside(&hulls[i], (p.0 + x * 1.05, p.1 + y * 1.05));
        }
    }
    None
}

/// Where everything lies: points for a unit, and for each island its 0, 0 in the room.
#[derive(Clone, Default)]
struct Plan {
    key: u64,
    size: (f32, f32),
    s: f32,
    at: Vec<(u64, (f32, f32))>,
    /// Their middles, in shares of the room: these mean something for another size and another room too.
    mids: Vec<(f32, f32)>,
    /// How much of the sea is land when all of it is laid out anew.
    full: f32,
}
/// The largest islands that fit, all with houses of one size. As far as it goes they stay where they were.
fn plan(
    groups: &[Group],
    slots: &[(f32, f32)],
    fixed: &[Body],
    room: &Rect,
    most: f32,
    old: Option<&Plan>,
) -> Option<Plan> {
    let slot = |&(w, h): &(f32, f32)| vec![Body::of(&rect(-w / 2.0, -h / 2.0, w, h))];
    let shares = |all: &[Vec<Body>], at: &[(f32, f32)]| -> Vec<(f32, f32)> {
        let one = |(g, p): (&Vec<Body>, &(f32, f32))| {
            let (x, y) = mid(&hull(g).rect());
            ((p.0 + x - room.x) / room.w, (p.1 + y - room.y) / room.h)
        };
        all.iter().zip(at).map(one).collect()
    };
    let fits = |s: f32, at: &[(f32, f32)], gap: f32, pull: usize| {
        let all = groups.iter().map(|g| g.put((0.0, 0.0), s * C)).chain(slots.iter().map(slot));
        let all: Vec<Vec<Body>> = all.collect();
        let one = |(g, p): (&Vec<Body>, &(f32, f32))| {
            let (x, y) = mid(&hull(g).rect());
            (room.x + p.0 * room.w - x, room.y + p.1 * room.h - y)
        };
        let begin = all.iter().zip(at).map(one).collect();
        let at = apart(&all, fixed, room, begin, gap, pull)?;
        Some((s, shares(&all, &at), at))
    };
    let land = |s: f32| {
        let one = |r: Rect| r.w * r.h;
        groups.iter().map(|g| one(g.land[0].rect())).sum::<f32>() * (s * C).powi(2)
            / (room.w * room.h)
    };
    // The same numbers every time: the same games, the same town.
    let mut seed = 7u64;
    let mut any = || {
        seed = seed * 48271 % 0x7fffffff;
        seed as f32 / 0x7fffffff_u64 as f32
    };
    let known = |i: usize| match groups.get(i) {
        Some(g) => {
            let old = old?;
            old.at.iter().zip(&old.mids).find(|(a, _)| a.0 == g.id).map(|(_, mid)| *mid)
        }
        None => old.and_then(|o| o.mids.get(o.at.len() + i - groups.len()).copied()),
    };
    let count = groups.len() + slots.len();
    // As they lie, if that still fits and is not much smaller than it could be.
    if let (Some(old), Some(mids)) = (old, (0..count).map(known).collect::<Option<Vec<_>>>()) {
        let s = most.min(old.s * (room.w / old.size.0).min(room.h / old.size.1));
        if land(s) > old.full * 0.88
            && let Some((s, mids, at)) = fits(s, &mids, 10.0, 0)
        {
            let at = groups.iter().map(|g| g.id).zip(at).collect();
            return Some(Plan { key: 0, size: (room.w, room.h), s, at, mids, full: old.full });
        }
    }
    let warm = if old.is_some() { 10 } else { 0 };
    let mut best: Option<(f32, Vec<(f32, f32)>, Vec<(f32, f32)>)> = None;
    let mut full = 0.0;
    for turn in 0..70 {
        if turn <= warm
            && let (Some(b), Some(old)) = (&best, old)
        {
            let enough = if turn < warm { 0.96 } else { 0.88 };
            if land(b.0) > old.full * enough || b.0 > most * 0.95 {
                full = old.full;
                break;
            }
            // Too much was lost: everything finds a new place.
            if turn == warm {
                best = None;
            }
        }
        let near = best.as_ref().filter(|_| turn % 2 == 1).map(|b| &b.1);
        let begin: Vec<(f32, f32)> = (0..count)
            .map(|i| {
                let (x, y) = (any(), any());
                let was = if turn < warm { known(i) } else { None };
                let from = was.or_else(|| near.map(|n| n[i]));
                let wide = if was.is_some() { 0.02 * turn as f32 } else { 0.3 };
                from.map_or((x, y), |p| (p.0 + (x - 0.5) * wide, p.1 + (y - 0.5) * wide))
            })
            .collect();
        let least = best.as_ref().map_or(0.12, |b| b.0 * 1.005);
        let Some(found) = fits(least, &begin, 10.0, 0) else { continue };
        let (mut low, mut high) =
            (least, if best.is_some() { most.min(least * 1.5) } else { most });
        let mut top = found;
        for _ in 0..7 {
            let s = (low * high).sqrt();
            match fits(s, &top.1, 10.0, 0) {
                Some(more) => (low, top) = (s, more),
                None => high = s,
            }
        }
        best = Some(top);
    }
    let best = best?;
    // A little smaller, and the water between them gets as even as it can.
    let s = best.0 * 0.97;
    let (s, mids, at) = [80.0, 64.0, 52.0, 42.0, 34.0, 27.0, 21.0, 16.0, 12.0]
        .into_iter()
        .find_map(|gap| fits(s, &best.1, gap, groups.len()).or_else(|| fits(s, &best.1, gap, 0)))
        .unwrap_or(best);
    let full = if full > 0.0 { full } else { land(s) };
    let at = groups.iter().map(|g| g.id).zip(at).collect();
    Some(Plan { key: 0, size: (room.w, room.h), s, at, mids, full })
}

/// What stays from one scene to the next.
#[derive(Default)]
pub struct Keep {
    /// One for each size of the room that was there lately, the newest last.
    plans: Vec<Plan>,
    /// Which house a job has; `SITE`: the one that is built next, wherever that is.
    seats: HashMap<u64, usize>,
    /// The foxes of the scene before, and those that are just going.
    foxes: Vec<Gone>,
    gone: Vec<Gone>,
    /// The cards, and those that are just going; for which plan, and what they were looked for.
    hung: Vec<(Card, Rect)>,
    left: Vec<(Card, Rect)>,
    plan: u64,
    tried: u64,
}
struct Gone {
    job: u64,
    isle: u64,
    plot: usize,
}
/// A number on its way (view.rs, `Moves::go`): what moves, where it begins when it is new, and where it goes.
pub type Go<'a> = dyn FnMut((&'static str, u64, u8), f32, f32) -> f32 + 'a;

fn hash(of: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    of.hash(&mut h);
    h.finish()
}

/// The PC and the raft of those who wait for it: in the lower left corner, or without any island in the middle.
struct Port {
    pc: Land,
    raft: Land,
    /// The PC, its chimneys, its words; the raft, its words.
    pcs: [Body; 3],
    rafts: [Body; 2],
}
impl Port {
    fn new(room: &Rect, k: f32, small: bool, alone: bool, m: &dyn Measure) -> Port {
        let (s, low) = (if alone { 1.3 * k } else { 0.62 * k }, room.y + room.h);
        let (u, wait) = (s * C, m.wide("888 waiting", Type::Cap).ceil());
        // The words of the raft lie under its long side, in the corner.
        let y = (low - 14.0 - 10.2 * u).min(low - 26.0 - wait / 2.0 - 5.7 * u);
        let mut o = (room.x + 20.0 + 10.4 * u, y);
        if alone {
            o = (room.x + room.w / 2.0 - 3.2 * u, room.y + room.h / 2.0 - 3.0 * u);
        }
        let raft = (o.0 - 8.5 * u, o.1 + 4.25 * u);
        let corner = (raft.0 - 1.9 * u, raft.1 + 1.45 * u);
        let word = rect(corner.0 + 4.0, corner.1 + wait / 2.0 + 6.0, wait, 16.0);
        let (foot, high) = ((o.0 + 6.4 * u, o.1 + 10.2 * u), if small { 16.0 } else { 32.0 });
        let top = (foot.1 + WORDS.1).min(low - 8.0 - high);
        let says = if small { "This PC, 8" } else { "128 of 128 GB · 100% busy" };
        let wide = m.wide(says, Type::Cap).ceil();
        let words = rect(foot.0 + 2.0 * (foot.1 - top + 4.0), top, wide, high);
        let pcs = [
            Body::block((-0.7, -0.7, -1.1), (13.0, 6.6, 2.2)).put(o, u),
            Body::block((7.7, 0.5, 0.0), (3.5, 4.2, 5.8)).put(o, u),
            Body::of(&words),
        ];
        let block = Body::block((0.0, 0.0, -0.5), (6.4, 1.9, 2.0));
        let rafts = [block.put(raft, u), Body::of(&word)];
        Port { pc: Land::new(o, s), raft: Land::new(raft, s), pcs, rafts }
    }
}

/// At most so many islands, and none with houses smaller than this: the last ones are left out.
const ISLES: usize = 8;
const LEAST: f32 = 0.42;

/// An island with its name and its boat: the bodies are the land, the boat, the name, the words of the boat.
fn group(i: &Isle, small: bool, m: &dyn Measure) -> Group {
    let name = m.wide(&i.game.name, Type::CapBold).min(NAME);
    // Wide enough for whatever its second line will say, so that nothing moves when that changes.
    let says = m.wide(&format!("{0} of {0} to-dos · 88 running", i.game.all), Type::Cap);
    let (wide, high) = if small { (name, 16.0) } else { (name.max(says).min(NAME), 32.0) };
    let mut land = vec![i.body()];
    let mut words = vec![(i.foot(), Body::of(&rect(WORDS.0, WORDS.1, wide.ceil() + 2.0, high)))];
    if let Some(ask) = &i.game.asks {
        let ((x, y, z), r) = (i.boat(), flag(ask, m));
        land.push(Body::block((x, y, z - 0.9), (5.4, 1.9, 3.4)));
        words.push((stern(i.boat()), Body::of(&r)));
    }
    Group { id: i.id, land, words }
}
/// The name of an island begins here, seen from its lowest corner.
const WORDS: (f32, f32) = (36.0, -14.0);
/// The left corner of a boat on the water, in units, and its words under its long side.
fn stern((x, y, z): P3) -> (f32, f32) {
    (x - y - 1.9, (x + y + 1.9) / 2.0 - z + 0.9)
}
fn flag(ask: &Ask, m: &dyn Measure) -> Rect {
    let wide = m.wide(asks(ask), Type::CapBold).ceil() + 1.0;
    rect(4.0, wide / 2.0 + 6.0, wide, 16.0)
}
fn asks(ask: &Ask) -> &'static str {
    match ask.what.as_str() {
        "publish" => "Publish?",
        "draft" => "Save it?",
        _ => "Run it?",
    }
}

/// How large a card is: the picture with a frame of 4, the job's name, and one more line for some.
struct Size {
    wide: f32,
    shot: f32,
}
impl Size {
    fn of(room: &Rect) -> Size {
        let wide = (room.w / 7.0).clamp(168.0, 248.0).round();
        Size { wide, shot: ((wide - 8.0) * 9.0 / 16.0).round() }
    }
    fn high(&self, c: &Card) -> f32 {
        let above = if c.picture.is_some() { 4.0 + self.shot + 6.0 } else { 10.0 };
        above + 16.0 + if c.says.is_empty() { 0.0 } else { 16.0 } + 8.0
    }
}
/// The free place for a card of this size that is nearest to its fox, with nothing on the way; past the `faces` of
/// the others if it can.
fn hang(
    room: &Rect,
    (w, h): (f32, f32),
    (to, back): End,
    solid: &[Body],
    way: &[Body],
    faces: &[Body],
) -> Option<Rect> {
    let mut best: Option<(f32, Rect)> = None;
    let count = |long: f32| (long / 12.0).floor() as i32;
    for i in 0..=count(room.w - w - 2.0 * EDGE) {
        for j in 0..=count(room.h - h - 2.0 * EDGE) {
            let r = rect(room.x + EDGE + 12.0 * i as f32, room.y + EDGE + 12.0 * j as f32, w, h);
            let from = side(&r, to);
            let to = short(from, to, back);
            let far = (from.0 - to.0).hypot(from.1 - to.1);
            let own = Body::of(&r);
            if far > room.w * 0.25
                || best.is_some_and(|b| b.0 <= far)
                || solid.iter().any(|s| s.off(&own, 8.0).is_some())
            {
                continue;
            }
            let steps = (far / 6.0).ceil();
            let on = |n: i32| {
                let n = n as f32 / steps;
                let at = (from.0 + (to.0 - from.0) * n, from.1 + (to.1 - from.1) * n);
                Body::of(&rect(at.0, at.1, 0.0, 0.0))
            };
            let near = |all: &[Body], at: Body| all.iter().any(|b| b.off(&at, 4.0).is_some());
            let cuts = |all: &[Body]| (0..steps as i32).any(|n| near(all, on(n)));
            let far = if cuts(faces) { far + 300.0 } else { far };
            if best.is_none_or(|b| far < b.0) && !cuts(way) {
                best = Some((far, r));
            }
        }
    }
    best.map(|b| b.1)
}
/// Where the line of a card ends, and how much before that it stops: at the head of a fox, at the edge of a cloud.
type End = ((f32, f32), f32);
fn short(from: (f32, f32), to: (f32, f32), back: f32) -> (f32, f32) {
    let k = back / (from.0 - to.0).hypot(from.1 - to.1).max(back + 1.0);
    (to.0 + (from.0 - to.0) * k, to.1 + (from.1 - to.1) * k)
}
/// Where the line to there leaves a card: straight if it can, and never along its edge.
fn side(r: &Rect, (x, y): (f32, f32)) -> (f32, f32) {
    let (low, right) = (r.y + r.h, r.x + r.w);
    if (r.x - x).max(x - right) > (r.y - y).max(y - low) {
        return (if x < r.x { r.x } else { right }, y.clamp(r.y + 16.0, low - 16.0));
    }
    (x.clamp(r.x + 16.0, right - 16.0), if y < r.y { r.y } else { low })
}

impl Keep {
    /// Where everything lies: as before, unless another game, another size or another room has come.
    fn lay(
        &mut self,
        t: &Town,
        games: &[&Game],
        each: usize,
        groups: &dyn Fn(usize) -> Vec<Group>,
        fixed: &[Body],
        slots: &[(f32, f32)],
        (small, most): (bool, f32),
    ) -> Plan {
        let r = &t.room;
        let mut all: Vec<_> = games
            .iter()
            .map(|g| (&g.name, g.all.div_ceil(each), g.asks.is_some(), g.stuck))
            .collect();
        all.sort();
        let many = t.games.len() > games.len();
        let key = hash((all, many, [r.x, r.y, r.w, r.h].map(f32::to_bits)));
        let plan = match self.plans.iter().position(|p| p.key == key) {
            Some(i) => self.plans.remove(i),
            None => {
                let size = (r.w, r.h);
                let old = self.plans.iter().find(|p| p.size == size).or(self.plans.last());
                let made = (0..=games.len()).rev().find_map(|n| {
                    // "and 4 more"
                    let more = (n < t.games.len()).then(|| Body::of(&more(r)));
                    let fixed: Vec<Body> = fixed.iter().copied().chain(more).collect();
                    let all = groups(n);
                    let made = plan(&all, slots, &fixed, r, most, old)
                        .or_else(|| plan(&all, &[], &fixed, r, most, old))?;
                    (small || n < 2 || made.s >= LEAST).then_some(made)
                });
                Plan { key, size, ..made.unwrap_or_default() }
            }
        };
        self.plans.retain(|p| p.size != plan.size);
        if self.plans.len() > 3 {
            self.plans.remove(0);
        }
        self.plans.push(plan.clone());
        plan
    }

    /// The cards. Who has one keeps it; a place that gets free goes to the next one.
    fn hang(&mut self, t: &Town, plan: u64, isles: &[Isle], fixed: &[Body], most: usize) {
        let size = Size::of(&t.room);
        let ends: Vec<_> = t.cards.iter().map(|c| anchor(isles, c)).collect();
        let who = |(c, end): (&Card, &Option<(u64, End)>)| {
            (c.job, size.high(c) as i32, end.map(|(_, (at, _))| [at.0, at.1].map(f32::to_bits)))
        };
        let state = hash((plan, most, t.cards.iter().zip(&ends).map(who).collect::<Vec<_>>()));
        if state != self.tried {
            let first = t.cards.first().filter(|c| c.fails).map(|c| c.job);
            let had = std::mem::take(&mut self.hung);
            // The one that keeps failing goes first: then all of them look for a place anew.
            let new = plan != self.plan || first.is_some_and(|f| had.iter().all(|h| h.0.job != f));
            let stays = |(c, r): &(Card, Rect)| {
                let now = t.cards.iter().zip(&ends).find(|n| n.0.job == c.job);
                !new && now.is_some_and(|(c, end)| end.is_some() && size.high(c) <= r.h)
            };
            let (mut hung, left): (Vec<_>, Vec<_>) = had.into_iter().partition(stays);
            let lands = || isles.iter().flat_map(|i| i.bodies.iter()).chain(fixed).copied();
            for (c, end) in t.cards.iter().zip(&ends) {
                let Some((own, to)) = *end else { continue };
                if hung.len() >= most || hung.iter().any(|h| h.0.job == c.job) {
                    continue;
                }
                let others = || hung.iter().map(|h: &(Card, Rect)| Body::of(&h.1));
                let solid: Vec<Body> = lands().chain(others()).collect();
                // The line may cross its own island, but no words.
                let land = isles.iter().flat_map(|i| &i.bodies[usize::from(i.id == own)..]);
                let foxes = isles.iter().flat_map(|i| &i.foxes).filter(|f| f.job.id != c.job);
                let face = |r: &Rect| rect(r.x + r.w / 8.0, r.y, r.w * 0.75, r.h);
                let faces: Vec<Body> = foxes.map(|f| Body::of(&face(&f.r))).collect();
                let way: Vec<Body> = land.chain(fixed).copied().chain(others()).collect();
                let wants = (size.wide, size.high(c));
                if let Some(r) = hang(&t.room, wants, to, &solid, &way, &faces) {
                    hung.push((c.clone(), r));
                }
            }
            self.left.extend(left);
            (self.hung, self.tried, self.plan) = (hung, state, plan);
        }
        // Another picture, another time.
        for (c, r) in &mut self.hung {
            if let Some(now) = t.cards.iter().find(|n| n.job == c.job) {
                (*c, r.h) = (now.clone(), size.high(now));
            }
        }
        self.left.retain(|l| self.hung.iter().all(|h| h.0.job != l.0.job));
    }
}
/// What the line of a card ends at, and on which island: its fox, else the cloud over what keeps failing.
fn anchor(isles: &[Isle], c: &Card) -> Option<(u64, End)> {
    let i = isles.iter().find(|i| i.game.name == c.game)?;
    let (l, s) = (&i.land, i.land.s);
    let end = match i.foxes.iter().find(|f| f.job.id == c.job) {
        Some(f) => {
            let (x, y) = i.at(f.plot);
            let (x, y) = l.p((x + 1.75, y + 1.9, 0.0));
            ((x, y + 1.0 - FOX.max(26.0 * s)), 0.0)
        }
        // The cloud is there as long as it fails.
        None if c.fails => {
            let (x, y) = l.p(i.cloud());
            ((x - 4.0 * s, y - 6.0 * s), 30.0 * s)
        }
        None => return None,
    };
    Some((i.id, end))
}
/// "and 4 more"
fn more(room: &Rect) -> Rect {
    rect(room.x + room.w - 92.0, room.y + room.h - 28.0, 80.0, 16.0)
}
fn line(r: Rect, text: &str, font: Type, color: u32) -> Op {
    Op::Text { r, text: text.into(), font, right: false, wrap: false, color, copy: false }
}

/// What to draw, and what can be clicked: where two lie over each other, the later one is meant.
pub fn town(t: &Town, keep: &mut Keep, m: &dyn Measure, go: &mut Go) -> (Vec<Op>, Vec<Spot<Hit>>) {
    let room = t.room;
    let mut ops = vec![Op::Fill { r: room, round: 0.0, color: SEA }];
    // 1 in a window as it opens.
    let k = (room.w / 1180.0).min(room.h / 656.0);
    if k.is_nan() || k < 0.3 {
        return (ops, vec![]);
    }
    // Then there is only room for names.
    let small = room.w < 675.0 || room.h < 482.0;

    // First those that need him, then those at work, then those that were there already.
    let was =
        |g: &Game| keep.plans.last().is_some_and(|p| p.at.iter().any(|a| a.0 == hash(&g.name)));
    let mut games: Vec<&Game> = t.games.iter().collect();
    games.sort_by_cached_key(|g| {
        let needs = g.asks.is_some() || g.stuck;
        std::cmp::Reverse((needs, !g.running.is_empty(), was(g), g.last))
    });
    games.truncate(ISLES);
    let each = games.iter().map(|g| g.all).max().unwrap_or(0).div_ceil(MOST).max(1);

    let port = Port::new(&room, k, small, games.is_empty(), m);
    // The head of the page lies over the sea.
    let mut fixed = vec![Body::of(&rect(room.x, room.y, room.w.min(480.0), 52.0))];
    fixed.extend(port.pcs.iter().chain(&port.rafts));
    let area = room.w * room.h;
    let cards = if small { 0 } else { 1 + usize::from(area > 6e5) + usize::from(area > 1.5e6) };
    // Water is kept free for them, whoever they belong to.
    let size = Size::of(&room);
    let slots = vec![(size.wide, size.shot + 50.0); if cards > 1 { cards } else { 0 }];
    let groups = |n: usize| {
        // In the same order whoever is at work.
        let mut all: Vec<Isle> = games[..n].iter().map(|g| Isle::new(g, each)).collect();
        all.sort_by_key(|i| i.id);
        all.iter().map(|i| group(i, small, m)).collect()
    };
    let plan = keep.lay(t, &games, each, &groups, &fixed, &slots, (small, 1.45 * k));

    let mut isles: Vec<Isle> = vec![];
    for g in &games {
        let mut i = Isle::new(g, each);
        let Some(&(_, at)) = plan.at.iter().find(|a| a.0 == i.id) else { continue };
        i.land = Land::new(at, plan.s);
        i.bodies = group(&i, small, m).put(at, plan.s * C);
        i.settle(&mut keep.seats);
        isles.push(i);
    }
    // From the back to the front.
    let low = |i: &Isle| i.land.p((i.w, i.d, 0.0)).1;
    isles.sort_by(|a, b| low(a).total_cmp(&low(b)));

    let foxes = isles.iter().flat_map(|i| i.foxes.iter().map(move |f| (i.id, f)));
    let foxes: Vec<Gone> =
        foxes.map(|(isle, f)| Gone { job: f.job.id, isle, plot: f.plot }).collect();
    let here = |job: u64| foxes.iter().any(|f| f.job == job);
    keep.seats.retain(|job, _| here(*job));
    keep.gone.append(&mut keep.foxes);
    keep.gone.retain(|f| !here(f.job));
    keep.foxes = foxes;
    if t.games.len() > plan.at.len() {
        fixed.push(Body::of(&more(&room)));
    }
    keep.hang(t, plan.key, &isles, &fixed, cards);

    // What can be clicked: the foxes above the boats, the boats above their islands.
    let spot = |shape: &[Body], does: Hit, name: String| {
        let r = hull(shape).rect();
        let (x, y) = (r.x.max(room.x), r.y.max(room.y));
        let (w, h) = ((r.x + r.w).min(room.x + room.w) - x, (r.y + r.h).min(room.y + room.h) - y);
        let shape = shape.to_vec();
        Spot { r: rect(x, y, w, h), shape, does, role: Role::Button, name, on: false, off: false }
    };
    let (mut spots, mut boats, mut upper, mut says) = (vec![], vec![], vec![], vec![]);
    for i in &isles {
        let g = i.game;
        let mut say = if g.all > 0 {
            format!("{} of {} to-dos", g.done, g.all)
        } else {
            format!("{} today", jobs(g.jobs))
        };
        let n = g.running.iter().filter(|j| j.ended.is_none()).count();
        if n > 0 {
            say += &format!(" · {n} running");
        }
        let own = if g.asks.is_some() { &[i.bodies[0], i.bodies[2]][..] } else { &i.bodies };
        spots.push(spot(own, Hit::Game(g.name.clone()), format!("{}, {say}", g.name)));
        if let Some(ask) = &g.asks {
            let own = [i.bodies[1], i.bodies[3]];
            boats.push(spot(&own, Hit::Publish(ask.job), format!("{} {}", asks(ask), g.name)));
        }
        for f in &i.foxes {
            let how = match f.job.ended {
                Some(true) => ", passed",
                Some(false) => ", failed",
                None if f.job.fails => ", keeps failing",
                None => "",
            };
            let name = format!("{}{how}", f.job.title);
            upper.push(spot(&[Body::of(&f.r)], Hit::Job(f.job.id), name));
        }
        says.push(say);
    }
    spots.append(&mut boats);
    spots.append(&mut upper);
    spots.push(spot(&port.pcs, Hit::Pc, format!("This PC, {}", t.pc.say)));
    let waits = format!("{} waiting", t.waiting);
    if t.waiting > 0 {
        spots.push(spot(&port.rafts, Hit::Waiting, waits.clone()));
    }
    for (c, r) in &keep.hung {
        let name = [c.title.as_str(), &c.says].join(", ").trim_end_matches(", ").into();
        spots.push(spot(&[Body::of(r)], Hit::Card(c.job), name));
    }
    let over = t.mouse.and_then(|at| spots.iter().rev().find(|s| s.has(at)));
    let over = over.map(|s| s.does.clone());

    for i in 0..60usize {
        let x = room.x + (i * 911 % 1500) as f32 / 1500.0 * room.w;
        let y = room.y + ((i * 577 + i % 7 * 60) % 1072) as f32 / 1072.0 * room.h;
        let points = vec![(x, y), (x + (10 + i * 13 % 18) as f32 * k, y)];
        ops.push(Op::Line { points, wide: 1.5 * k, dash: 0.0, color: WAVE });
    }
    // What gets another place glides there, and its words with it.
    let mut there = |id: u64, l: &Land| {
        let mut to = |n, v| go(("land", id, n), v, v);
        Land::new((to(0, l.o.0), to(1, l.o.1)), to(2, l.s))
    };
    let port = Port { pc: there(0, &port.pc), raft: there(1, &port.raft), ..port };
    for i in &mut isles {
        i.land = there(i.id, &i.land);
    }

    let mut names = vec![];
    for (i, say) in isles.iter().zip(&says) {
        let alpha = go(("isle", i.id, 0), 0.0, 1.0);
        faded(alpha, &mut ops, |ops| i.draw(t.open, over.as_ref(), &mut keep.gone, go, ops));
        faded(alpha, &mut names, |ops| {
            let (g, foot) = (i.game, i.land.flat(i.foot()));
            let (x, y) = (foot.0 + WORDS.0, foot.1 + WORDS.1);
            ops.push(line(rect(x, y, NAME, 16.0), &g.name, Type::CapBold, INK));
            if over == Some(Hit::Game(g.name.clone())) {
                let wide = m.wide(&g.name, Type::CapBold).min(NAME);
                let points = vec![(x, y + 14.5), (x + wide, y + 14.5)];
                ops.push(Op::Line { points, wide: 1.0, dash: 0.0, color: INK });
            }
            if !small {
                ops.push(line(rect(x, y + 16.0, NAME, 16.0), say, Type::Cap, SOFT));
            }
        });
        if let Some(ask) = &i.game.asks {
            // It comes in from the left.
            let come = go(("boat", ask.job, 0), 0.0, 1.0);
            let (x, y, z) = i.boat();
            let at = (x - 4.0 * (1.0 - come), y, z);
            let (corner, word) = (i.land.flat(stern(at)), flag(ask, m));
            faded(alpha.min(come), &mut ops, |ops| {
                boat(Land::new(i.land.p(at), i.land.s), ops);
                let r = rect(corner.0 + word.x, corner.1 + word.y, word.w, word.h);
                ops.push(line(r, asks(ask), Type::CapBold, NEED));
            });
        }
    }

    let cpu = go(("cpu", 0, 0), t.pc.cpu, t.pc.cpu);
    let words = port.pcs[2].rect();
    // The words are where they belong from the start: only what is drawn glides.
    power(&t.pc, cpu, port.pc, &mut ops);
    names.push(line(rect(words.x, words.y, words.w, 16.0), "This PC", Type::CapBold, INK));
    if !small {
        let r = rect(words.x, words.y + 16.0, words.w, 16.0);
        names.push(line(r, &t.pc.say, Type::Cap, SOFT));
    }
    if t.waiting > 0 {
        faded(go(("raft", 0, 0), 0.0, 1.0), &mut ops, |ops| {
            let mut l = port.raft;
            l.block(0.0, (0.0, 0.0, -0.5), (6.4, 1.9, 0.35), 0xffa9784c);
            for i in 0..t.waiting.min(3) {
                l.fox(9.0, (1.1 + i as f32 * 2.1, 1.0, 0.0), 1.0, 1.0, None);
            }
            l.draw(ops);
            ops.push(line(port.rafts[1].rect(), &waits, Type::Cap, SOFT));
        });
    }
    if t.games.len() > plan.at.len() {
        let says = format!("and {} more", t.games.len() - plan.at.len());
        names.push(line(more(&room), &says, Type::Cap, SOFT));
    }
    ops.append(&mut names);

    keep.left.retain(|(c, r)| {
        let alpha = go(("left", c.job, 0), 1.0, 0.0);
        if alpha > 0.0 {
            faded(alpha, &mut ops, |ops| card(c, r, &size, false, ops));
        }
        alpha > 0.0
    });
    for (c, r) in &keep.hung {
        let here = go(("card", c.job, 0), 0.0, 1.0);
        let (x, y) = (go(("card", c.job, 1), r.x, r.x), go(("card", c.job, 2), r.y, r.y));
        let r = rect(x, y + 8.0 * (1.0 - here), r.w, r.h);
        faded(here, &mut ops, |ops| {
            if let Some((_, (to, back))) = anchor(&isles, c) {
                let from = side(&r, to);
                let to = short(from, to, back);
                ops.push(Op::Line { points: vec![from, to], wide: 1.2, dash: 0.0, color: INK });
                ops.push(Op::Circle { at: to, radius: 3.0, color: INK });
            }
            card(c, &r, &size, over == Some(Hit::Card(c.job)), ops);
        });
    }
    (ops, spots)
}

/// A small picture of a job in a dark frame, its name below, and what keeps failing.
fn card(c: &Card, r: &Rect, size: &Size, over: bool, ops: &mut Vec<Op>) {
    ops.push(Op::Fill { r: *r, round: 8.0, color: if over { CARD } else { BG } });
    let mut y = r.y + 10.0;
    if let Some((path, at)) = &c.picture {
        let r = rect(r.x + 4.0, r.y + 4.0, r.w - 8.0, size.shot);
        ops.push(Op::Picture { r, round: 5.0, path: path.clone(), at: *at, none: WELL });
        y = r.y + r.h + 6.0;
    }
    ops.push(line(rect(r.x + 12.0, y, r.w - 24.0, 16.0), &c.title, Type::CapBold, INK));
    if c.fails {
        ops.push(Op::Circle { at: (r.x + 16.0, y + 24.0), radius: 4.0, color: NEED });
    }
    let x = if c.fails { 28.0 } else { 12.0 };
    ops.push(line(rect(r.x + x, y + 16.0, r.w - 12.0 - x, 16.0), &c.says, Type::Cap, BG_SOFT));
}

#[cfg(test)]
mod tests {
    use super::*;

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
        [(1180.0, 656.0), (860.0, 596.0), (2560.0, 1296.0), (820.0, 656.0), (440.0, 540.0)];

    type Seen = (Vec<Op>, Vec<Spot<Hit>>);
    /// As it stands when nothing moves any more.
    fn scene(t: &Town, keep: &mut Keep) -> Seen {
        town(t, keep, &Wide, &mut |_, _, to| to)
    }
    fn first(t: &Town) -> Seen {
        scene(t, &mut Keep::default())
    }
    fn game(name: &str, done: usize, all: usize, first: u64, running: u64) -> Game {
        let job = |id| Job { id, title: format!("Job {id}"), at: 2, of: 5, ..Default::default() };
        let running = (first..first + running).map(job).collect();
        Game { name: name.into(), done, all, jobs: 31, running, ..Game::default() }
    }
    fn card(job: u64, game: &str, says: &str) -> Card {
        let (title, picture) = ("Two players trade a hat".into(), Some(("a.png".into(), 1)));
        Card { job, game: game.into(), title, picture, says: says.into(), fails: !says.is_empty() }
    }
    fn busy(w: f32, h: f32) -> Town {
        let mut games = vec![
            game("City", 23, 36, 10, 3),
            game("Hat Trade", 9, 17, 20, 4),
            game("Rounds", 10, 26, 30, 1),
            game("Slime Shop", 23, 36, 40, 4),
        ];
        games[1].stuck = true;
        games[1].running[2].fails = true;
        games[3].asks = Some(Ask { job: 50, what: "publish".into() });
        let cards = vec![
            card(22, "Hat Trade", "Same error 6 times"),
            card(10, "City", ""),
            card(30, "Rounds", ""),
            card(41, "Slime Shop", ""),
        ];
        let say = "22 of 32 GB · 42% busy".into();
        let pc = Pc { other: 0.32, studios: 0.37, cpu: 0.42, say };
        let room = rect(0.0, 48.0, w, h);
        Town { room, games, pc, waiting: 40, cards, open: None, mouse: None }
    }
    /// `n` games, each with jobs and a long name, and what needs him here and there.
    fn full(n: usize, w: f32, h: f32) -> Town {
        let mut t = busy(w, h);
        t.games = (0..n)
            .map(|i| {
                let name = format!("{i} A game with a name that never seems to come to its end");
                let all = [36, 90, 26, 0, 4, 40, 12, 17][i % 8];
                let mut g = game(&name, all * (i % 4) / 3, all, i as u64 * 100, 12);
                g.stuck = i % 3 == 1;
                g.asks = (i % 4 == 0).then(|| Ask { job: i as u64 + 90, what: "draft".into() });
                g
            })
            .collect();
        t.cards = t.games.iter().map(|g| card(g.running[0].id, &g.name, "")).collect();
        t
    }
    fn towns() -> Vec<Town> {
        let all = |&(w, h): &(f32, f32)| {
            [0, 1, 2, 4, 9].map(|n| full(n, w, h)).into_iter().chain([busy(w, h)])
        };
        SIZES.iter().flat_map(all).collect()
    }
    fn words(ops: &[Op]) -> Vec<(Rect, &str)> {
        let word = |op| match op {
            &Op::Text { r, ref text, .. } => Some((r, text.as_str())),
            _ => None,
        };
        ops.iter().filter_map(word).collect()
    }
    fn hit(spots: &[Spot<Hit>], at: (f32, f32)) -> Option<&Hit> {
        spots.iter().rev().find(|s| s.has(at)).map(|s| &s.does)
    }

    #[test]
    fn everything_lies_free() {
        for t in towns() {
            let (ops, spots) = first(&t);
            let (w, h) = (t.room.w, t.room.h);
            for (r, text) in words(&ops) {
                let r = rect(r.x, r.y, Wide.wide(text, Type::Cap).min(r.w), r.h);
                let ends = [(r.x, r.y), (r.x + r.w - 0.1, r.y + r.h - 0.1)];
                assert!(ends.iter().all(|e| t.room.has(*e)), "{text} leaves {w} x {h}");
            }
            let bodies = |s: &Spot<Hit>| s.shape.clone();
            for (i, a) in spots.iter().enumerate() {
                assert!(a.r.w >= TARGET - 0.01 && a.r.h >= TARGET - 0.01, "{a:?} is too small");
                // A fox stands on its island, a boat's flag is up before it.
                let own = |s: &Spot<Hit>| matches!(s.does, Hit::Job(_));
                // Its boat lies at its own shore.
                let boat = |g: &Game| {
                    let ask = g.asks.as_ref().map(|a| Hit::Publish(a.job));
                    move |b: &Spot<Hit>| Some(&b.does) == ask.as_ref()
                };
                let boat = t.games.iter().find(|g| a.does == Hit::Game(g.name.clone())).map(boat);
                let lies = |b: &&Spot<Hit>| !own(b) && !boat.as_ref().is_some_and(|f| f(b));
                for b in spots[i + 1..].iter().filter(|_| !own(a)).filter(lies) {
                    let on = bodies(a)
                        .iter()
                        .any(|a| bodies(b).iter().any(|b| a.off(b, -0.6).is_some()));
                    assert!(!on, "{} on {} in {w} x {h}", b.name, a.name);
                }
                if own(a) {
                    assert_eq!(hit(&spots, mid(&a.r)), Some(&a.does), "its face, {w} x {h}");
                }
                if let Hit::Game(name) = &a.does {
                    let at = mid(&a.shape[1].rect());
                    assert_eq!(hit(&spots, at), Some(&a.does), "the words of {name}");
                    assert!(words(&ops).iter().any(|w| w.1 == name));
                }
            }
            let shown = spots.iter().filter(|s| matches!(s.does, Hit::Game(_))).count();
            let more = format!("and {} more", t.games.len() - shown);
            let said = words(&ops).iter().any(|w| w.1 == more);
            assert_eq!(said, shown < t.games.len(), "{more} in {w} x {h}");
            assert!(w < 700.0 || shown == t.games.len().min(ISLES), "{shown} in {w} x {h}");
        }
    }

    #[test]
    fn an_island_is_larger_only_with_more_to_dos() {
        let size = |spots: &[Spot<Hit>], name: &str| {
            let own = |s: &&Spot<Hit>| s.does == Hit::Game(name.into());
            let r = spots.iter().find(own).unwrap().shape[0].rect();
            // Tall houses are no more land.
            r.w.round()
        };
        for (w, h) in SIZES {
            let (_, spots) = first(&busy(w, h));
            assert_eq!(size(&spots, "City"), size(&spots, "Slime Shop"));
            assert!(size(&spots, "City") > size(&spots, "Rounds"));
            assert!(size(&spots, "Rounds") > size(&spots, "Hat Trade"));
        }
        // More of them than houses fit: also then nobody with less gets more.
        let plots = |all| Isle::new(&game("City", 0, all, 0, 0), 3).plots;
        assert!((1..120).all(|n| plots(n) <= plots(n + 1)));
    }

    #[test]
    fn who_is_there_stays_there() {
        let (mut t, mut keep) = (busy(1180.0, 656.0), Keep::default());
        let place = |s: &Seen, does: Hit| s.1.iter().find(|s| s.does == does).map(|s| s.r);
        let land = |s: &Seen| {
            let games = s.1.iter().filter(|s| matches!(s.does, Hit::Game(_)));
            games.map(|s| s.shape[0]).collect::<Vec<_>>()
        };
        let before = scene(&t, &mut keep);
        // One goes, one comes, a to-do is done: the others do not move.
        t.games[0].running.remove(1);
        t.games[3].running.push(Job { id: 49, ..Default::default() });
        t.games[2].done += 1;
        let after = scene(&t, &mut keep);
        assert_eq!(land(&before), land(&after));
        for id in [12, 40, 41, 42, 43, 20, 21] {
            assert_eq!(place(&before, Hit::Job(id)), place(&after, Hit::Job(id)), "{id}");
        }
        // The job at the side makes the room narrow, and gives it back.
        t.room.w = 820.0;
        let narrow = scene(&t, &mut keep);
        t.room.w = 1180.0;
        assert_ne!(land(&narrow), land(&after));
        let again = scene(&t, &mut keep);
        assert_eq!(land(&again), land(&after));
        assert!((10..50).all(|id| place(&again, Hit::Job(id)) == place(&after, Hit::Job(id))));
        // While he makes the window larger they glide along with it.
        for _ in 0..12 {
            let before = land(&scene(&t, &mut keep));
            t.room.w += 7.0;
            for (a, b) in before.iter().zip(land(&scene(&t, &mut keep))) {
                let ((x, y), (z, w)) = (mid(&a.rect()), mid(&b.rect()));
                assert!((z - x).abs() < 9.0 && (w - y).abs() < 9.0, "{x} {y} to {z} {w}");
            }
        }
    }

    #[test]
    fn cards_hang_at_their_foxes() {
        let (mut t, mut keep) = (busy(1180.0, 656.0), Keep::default());
        let cards = |s: &Seen| {
            let id = |s: &Spot<Hit>| if let Hit::Card(id) = s.does { Some(id) } else { None };
            s.1.iter().filter_map(id).collect::<Vec<_>>()
        };
        // Where the lines end.
        let ends = |s: &Seen| {
            let end = |op: &Op| match op {
                Op::Circle { at, radius: 3.0, color: INK } => hit(&s.1, *at).cloned(),
                _ => None,
            };
            s.0.iter().filter_map(end).collect::<Vec<_>>()
        };
        let s = scene(&t, &mut keep);
        assert_eq!(cards(&s)[0], 22, "what keeps failing goes first");
        assert_eq!(cards(&s).len(), 2);
        assert_eq!(ends(&s), cards(&s).into_iter().map(Hit::Job).collect::<Vec<_>>());
        // Its fox is away for a moment: then the line goes to the island.
        let other = cards(&s)[1];
        t.games[1].running.retain(|j| j.id != 22);
        let s = scene(&t, &mut keep);
        assert_eq!(cards(&s), [22, other]);
        assert_eq!(ends(&s).len(), 2);
        // No room, no card.
        assert!(cards(&first(&busy(440.0, 540.0))).is_empty());
    }

    #[test]
    fn what_the_pointer_is_on_shows_it() {
        let (mut t, mut keep) = (busy(1180.0, 656.0), Keep::default());
        let (ops, spots) = scene(&t, &mut keep);
        let under = |ops: &[Op]| {
            ops.iter().filter(|op| matches!(op, Op::Line { wide: 1.0, color: INK, .. })).count()
        };
        assert_eq!(under(&ops), 0);
        for s in &spots {
            t.mouse = Some(match &s.does {
                // Its middle may lie under a house or a fox: its name never does.
                Hit::Game(name) => {
                    let is = |op: &&Op| matches!(op, Op::Text { text, .. } if *text == **name);
                    let Some(Op::Text { r, .. }) = ops.iter().find(is) else { panic!("{name}") };
                    (r.x + 4.0, r.y + 8.0)
                }
                Hit::Job(_) | Hit::Card(_) => mid(&s.r),
                _ => continue,
            });
            let now = scene(&t, &mut keep).0;
            assert!(now != ops, "{}", s.name);
            assert_eq!(under(&now), usize::from(matches!(s.does, Hit::Game(_))), "{}", s.name);
        }
    }

    #[test]
    fn nothing_here_can_fall_over() {
        let (_, spots) = first(&full(0, 1180.0, 656.0));
        assert_eq!(spots.len(), 2, "This PC and who waits");
        assert_eq!(jobs(1204), "1,204 jobs");
        for (w, h) in [(0.0, 0.0), (-5.0, 300.0), (f32::NAN, 1.0), (170.0, 130.0), (330.0, 200.0)] {
            let mut t = full(9, w, h);
            t.pc.cpu = f32::NAN;
            t.games[0].done = 90;
            t.games[2].all = 100_000;
            first(&t);
        }
    }

    #[test]
    fn a_full_town_is_cheap() {
        let (t, mut keep) = (full(8, 1180.0, 656.0), Keep::default());
        let began = std::time::Instant::now();
        let made = scene(&t, &mut keep);
        println!("{} shapes, laid out in {:?}", made.0.len(), began.elapsed());
        let runs = (0..7).map(|_| {
            let began = std::time::Instant::now();
            assert!(scene(&t, &mut keep) == made, "the same input, the same town");
            began.elapsed()
        });
        let best = runs.min().unwrap_or_default();
        println!("again in {best:?}");
        // Twenty times what it takes, unoptimised and on a busy PC.
        assert!(best.as_millis() < 60, "{best:?}");
    }
}
