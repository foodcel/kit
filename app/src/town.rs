//! The Town: an island for each game, a house for each step of its chats' to-do lists, a fox for each job that runs.
//! What comes out is in points.
use crate::op::*;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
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
    /// "Same error 6 times", or "12:34 pm" for a picture that is not of this run, else "".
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
const WOOD: u32 = 0xffa9784c;

/// Units for a step on the ground and for one up, and from house to house.
const C: f32 = 19.0;
const GAP: f32 = 2.3;
/// The smallest place for a finger or a mouse.
const TARGET: f32 = 24.0;
/// How its words are set: larger in a large window.
#[derive(Clone, Copy)]
struct Print {
    cap: Type,
    bold: Type,
    line: f32,
    /// The longest name.
    most: f32,
}
impl Print {
    fn of(k: f32) -> Self {
        if k < 1.4 {
            Print { cap: Type::Cap, bold: Type::CapBold, line: 16.0, most: 180.0 }
        } else {
            Print { cap: Type::Body, bold: Type::Bold, line: 20.0, most: 220.0 }
        }
    }
}
/// The most plots of an island, and those of a game without to-dos.
const MOST: usize = 40;
const FEW: usize = 4;
/// A fox is never smaller.
const FOX: f32 = 20.0;
const SITE: usize = usize::MAX;
/// What a line crosses only when it has no other way.
const CRANE_AT: usize = usize::MAX - 1;
/// How long the pier of a boat is, in units: nothing on board stands before the shore.
const PIER: f32 = 3.2;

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
    /// All that it covers, also with a crane at each house that is not built yet: it stays where it is while they are.
    fn body(&self) -> Body {
        let sand = Body::block((-0.7, -0.7, -1.1), (self.w + 1.4, self.d + 1.4, 1.1));
        let all = (0..self.plots).map(|i| self.house(i)).fold(sand, Body::with);
        if self.game.stuck { all.with(self.sky()) } else { all }
    }
    /// A house with its roof, or its scaffold with the crane, in units.
    fn house(&self, i: usize) -> Body {
        let ((x, y), h) = (self.at(i), self.high(i));
        if i < self.built {
            return Body::block((x - 0.1, y - 0.1, 0.0), (1.8, 1.8, h + 0.28));
        }
        Body::block((x - 0.25, y - 0.25, 0.0), (2.3, 1.85, h + 2.28))
    }
    /// What stands on it, in points: the houses, the scaffold with its crane, the foxes with their plots, the cloud.
    fn stands(&self) -> Vec<(usize, Body)> {
        let put = |b: Body| b.put(self.land.o, self.land.s * C);
        let mut all: Vec<_> = (0..self.built).map(|i| (i, put(self.house(i)))).collect();
        for f in &self.foxes {
            all.push((f.plot, Body::of(&f.r)));
            if f.plot >= self.built {
                all.push((CRANE_AT, put(self.house(f.plot))));
            }
        }
        if self.game.stuck {
            all.push((SITE, put(self.sky())));
        }
        all
    }
    /// The fox of a card, or the cloud over what keeps failing: that one is there also between two tries.
    fn goal(&self, c: &Card) -> Option<Goal> {
        let s = self.land.s;
        if c.fails {
            let (x, y) = self.land.p(self.cloud());
            let at = (x - 4.0 * s, y - 6.0 * s);
            return Some(Goal { at, back: 30.0 * s, plot: SITE });
        }
        let f = self.foxes.iter().find(|f| f.job.id == c.job)?;
        let ((x, y), size) = (self.at(f.plot), FOX.max(26.0 * s));
        let (x, y) = self.land.p((x + 1.75, y + 1.9, 0.0));
        let at = (x, y + 2.0 * s - size / 2.0);
        Some(Goal { at, back: size * 0.62, plot: f.plot })
    }
    /// The lowest corner.
    fn foot(&self) -> (f32, f32) {
        (self.w - self.d, (self.w + self.d + 1.4) / 2.0 + 1.1)
    }
    /// In open water, at the end of a small pier.
    fn boat(&self) -> P3 {
        ((self.w - 5.4) / 2.0, self.d + 0.7 + PIER, -0.2)
    }
    fn pier(&self) -> (P3, P3) {
        ((self.boat().0 + 4.7, self.d + 0.7, -0.8), (0.65, PIER, 0.2))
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

/// Who waits for the PC.
fn raft(foxes: usize, mut l: Land, ops: &mut Vec<Op>) {
    l.block(0.0, (0.0, 0.0, -0.5), (6.4, 1.9, 0.35), WOOD);
    for i in 0..foxes {
        l.fox(9.0, (1.1 + i as f32 * 2.1, 1.0, 0.0), 1.0, 1.0, None);
    }
    l.draw(ops);
}

const MAST: f32 = 2.8;
/// What waits for the owner's yes.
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
    l.line(9.0, HULL, 2.0, 0.0, &[(0.7, 1.0, 1.3), (0.7, 1.0, MAST)]);
    let ((a, b), s) = (l.p((0.7, 1.0, MAST)), l.s);
    // It flies out to sea.
    let flag = [(0.0, 0.0), (-26.0, 0.0), (-19.0, 7.0), (-26.0, 14.0), (0.0, 14.0)];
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
        let by = ways((x, y));
        Body(std::array::from_fn(|i| self.0[i] * k + by[i / 2]))
    }
    fn rect(&self) -> Rect {
        let [x, r, y, b, ..] = self.0;
        rect(x, y, r - x, b - y)
    }
    /// How far `b` lies in this one or nearer than `gap`, and its shortest way out. None: they are apart.
    fn off(&self, b: &Body, gap: f32) -> Option<(f32, (f32, f32))> {
        self.from(b, &[0.0; 4], gap)
    }
    /// The same when `b` lies so much further (`ways`).
    #[inline(always)]
    fn from(&self, b: &Body, by: &[f32; 4], gap: f32) -> Option<(f32, (f32, f32))> {
        let mut best = (f32::MAX, 0, 0.0);
        for i in 0..4 {
            let gap = gap * WAYS[i].2;
            let on = self.0[2 * i + 1] - b.0[2 * i] - by[i] + gap;
            let back = b.0[2 * i + 1] + by[i] - self.0[2 * i] + gap;
            if on <= 0.0 || back <= 0.0 {
                return None;
            }
            let (far, by) = if on < back { (on, on) } else { (back, -back) };
            if far / WAYS[i].2 < best.0 {
                best = (far / WAYS[i].2, i, by);
            }
        }
        let (far, i, by) = best;
        Some((far, (by * WAYS[i].0, by * WAYS[i].1)))
    }
    /// If the line from `a` to `b` goes through it, or nearer by than `gap`.
    fn cut(&self, a: (f32, f32), b: (f32, f32), gap: f32) -> bool {
        let (mut from, mut to) = (0.0f32, 1.0f32);
        for (i, (a, b)) in ways(a).into_iter().zip(ways(b)).enumerate() {
            let gap = gap * WAYS[i].2;
            let (low, high) = (self.0[2 * i] - gap - a, self.0[2 * i + 1] + gap - a);
            if (b - a).abs() < 1e-3 {
                if low >= 0.0 || high <= 0.0 {
                    return false;
                }
                continue;
            }
            let (low, high) = (low / (b - a), high / (b - a));
            (from, to) = (from.max(low.min(high)), to.min(low.max(high)));
        }
        from < to
    }
    fn line(a: (f32, f32), b: (f32, f32)) -> Body {
        let dot = |(x, y)| Body::of(&rect(x, y, 0.0, 0.0));
        dot(a).with(dot(b))
    }
    fn wider(self, by: f32) -> Body {
        let side = |i: usize| self.0[i] + if i % 2 == 0 { -by } else { by } * WAYS[i / 2].2;
        Body(std::array::from_fn(side))
    }
}
/// For each of the four ways of a body: a step across it, and how long the way is that is measured there.
const WAYS: [(f32, f32, f32); 4] =
    [(1.0, 0.0, 1.0), (0.0, 1.0, 1.0), (-0.4, 0.8, 1.118), (0.4, 0.8, 1.118)];
/// Where a point lies on each of them.
fn ways((x, y): (f32, f32)) -> [f32; 4] {
    [x, y, y - x / 2.0, y + x / 2.0]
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
/// Between any two things on the sea at least.
const APART: f32 = 10.0;
/// So much more water around a boat and around the raft.
const CALM: f32 = 14.0;
/// Two that lie less deep in each other than this lie apart.
const FREE: f32 = 0.5;

/// The sea while it is laid out: what finds its place, what has one, and the room.
struct Sea<'a> {
    groups: &'a [Group],
    /// Water for cards.
    slots: &'a [(f32, f32)],
    fixed: &'a [Body],
    room: &'a Rect,
}
type Places = Vec<(f32, f32)>;
/// What it covers around its middle, all together and each for itself.
type Thing = (Body, Vec<Body>);
impl Sea<'_> {
    /// An island with more water around its boat and the words of that.
    fn wide(&self, g: &Group, s: f32) -> Vec<Body> {
        let mut all = g.put((0.0, 0.0), s * C);
        for i in [1, 3].into_iter().filter(|_| g.land.len() > 1) {
            all[i] = all[i].wider(CALM);
        }
        all
    }
    /// Everything at this size. None: something is larger than the room.
    fn things(&self, s: f32) -> Option<Vec<Thing>> {
        let slot = |&(w, h): &(f32, f32)| vec![Body::of(&rect(0.0, 0.0, w, h))];
        let all = self.groups.iter().map(|g| self.wide(g, s)).chain(self.slots.iter().map(slot));
        all.map(|mut all| {
            let r = hull(&all).rect();
            let (x, y) = mid(&r);
            all.iter_mut().for_each(|b| *b = b.put((-x, -y), 1.0));
            let fits = r.w <= self.room.w - 2.0 * EDGE && r.h <= self.room.h - 2.0 * EDGE;
            fits.then(|| (hull(&all), all))
        })
        .collect()
    }
    /// Pushes everything apart by one step, and says how far the worst two lay in each other: under `FREE` nothing moves.
    fn push(&self, things: &[Thing], at: &mut Places, gap: f32) -> f32 {
        let (mut worst, mut by) = (0.0f32, [(0.0, 0.0); ISLES + CARDS]);
        let mut lies = [[0.0; 4]; ISLES + CARDS];
        lies.iter_mut().zip(at.iter()).for_each(|(w, p)| *w = ways(*p));
        for (i, (hull, all)) in things.iter().enumerate() {
            for f in self.fixed.iter().filter(|f| f.from(hull, &lies[i], gap).is_some()) {
                for (far, (x, y)) in all.iter().filter_map(|a| f.from(a, &lies[i], gap)) {
                    worst = worst.max(far);
                    by[i] = (by[i].0 + x, by[i].1 + y);
                }
            }
            for (j, (other, b)) in things.iter().enumerate().skip(i + 1) {
                let way = std::array::from_fn(|k| lies[j][k] - lies[i][k]);
                if hull.from(other, &way, gap).is_none() {
                    continue;
                }
                let all = all.iter().flat_map(|a| b.iter().filter_map(|b| a.from(b, &way, gap)));
                if let Some((far, (x, y))) = all.max_by(|a, b| a.0.total_cmp(&b.0)) {
                    worst = worst.max(far);
                    by[i] = (by[i].0 - x / 2.0, by[i].1 - y / 2.0);
                    by[j] = (by[j].0 + x / 2.0, by[j].1 + y / 2.0);
                }
            }
        }
        if worst < FREE {
            return worst;
        }
        for ((p, by), (hull, _)) in at.iter_mut().zip(by).zip(things) {
            *p = self.inside(hull, (p.0 + by.0 * 1.05, p.1 + by.1 * 1.05));
        }
        worst
    }
    fn inside(&self, hull: &Body, (x, y): (f32, f32)) -> (f32, f32) {
        let (r, [left, right, top, low, ..]) = (self.room, hull.0);
        (
            x.max(r.x + EDGE - left).min(r.x + r.w - EDGE - right),
            y.max(r.y + EDGE - top).min(r.y + r.h - EDGE - low),
        )
    }
    /// Lets the islands grow from these places on, up to `most`, then the water between them up to `wide`. Where there is
    /// still more they come together in the middle. None: they were too large already.
    fn grow(
        &self,
        (mut s, most): (f32, f32),
        (mut gap, wide): (f32, f32),
        mut at: Places,
    ) -> Option<(f32, Places)> {
        let mut things = self.things(s)?;
        at.iter_mut().zip(&things).for_each(|(p, t)| *p = self.inside(&t.0, *p));
        let middle = (self.room.x + self.room.w * 0.54, self.room.y + self.room.h * 0.5);
        let (mut found, mut tries) = (None, 0);
        let mut nearer = if gap < wide { 20 } else { 0 };
        while tries < 30 {
            tries += 1;
            if self.push(&things, &mut at, gap) >= FREE {
                continue;
            }
            found = Some((s, at.clone()));
            tries = 0;
            if s < most {
                s = (s * 1.04).min(most);
                match self.things(s) {
                    Some(t) => things = t,
                    None => break,
                }
            } else if gap < wide {
                gap = (gap * 1.15).min(wide);
            } else if nearer > 0 {
                nearer -= 1;
                for p in at.iter_mut().take(self.groups.len()) {
                    *p = (p.0 + (middle.0 - p.0) * 0.08, p.1 + (middle.1 - p.1) * 0.08);
                }
            } else {
                break;
            }
            at.iter_mut().zip(&things).for_each(|(p, t)| *p = self.inside(&t.0, *p));
        }
        found
    }
}

/// Where everything lies: points for a unit, and for each island its 0, 0 in the room.
#[derive(Clone, Default)]
struct Plan {
    key: u64,
    size: (f32, f32),
    s: f32,
    at: Vec<(u64, (f32, f32))>,
    /// The middles of the islands and of the water for cards, in shares of the room: these mean something for another
    /// size and another room too.
    mids: Places,
    /// How much of the sea is land when all of it is laid out anew.
    full: f32,
}
/// The largest islands that fit, all with houses of one size, and water for cards where that does not make them much
/// smaller. As far as it goes they stay where they were.
fn plan(
    groups: &[Group],
    slots: &[(f32, f32)],
    fixed: &[Body],
    room: &Rect,
    (least, most): (f32, f32),
    // Who wants a card, and if it hangs at the cloud.
    wants: &[(u64, bool)],
    hangs: &dyn Fn(&Plan) -> (usize, usize),
    old: Option<&Plan>,
) -> Option<Plan> {
    let sea = |n: usize| Sea { groups, slots: &slots[..n], fixed, room };
    let land = |s: f32| {
        let one = |r: Rect| r.w * r.h;
        groups.iter().map(|g| one(g.land[0].rect())).sum::<f32>() * (s * C).powi(2)
            / (room.w * room.h)
    };
    let made = |(s, mids): (f32, Places), full: Option<f32>| {
        let at = groups.iter().zip(&mids).map(|(g, p)| {
            let (x, y) = mid(&hull(&sea(0).wide(g, s)).rect());
            (g.id, (p.0 - x, p.1 - y))
        });
        let at = at.collect();
        let mids = mids.iter().map(|p| ((p.0 - room.x) / room.w, (p.1 - room.y) / room.h));
        let (mids, full) = (mids.collect(), full.unwrap_or(land(s)));
        Plan { key: 0, size: (room.w, room.h), s, at, mids, full }
    };
    let there = |p: &(f32, f32)| (room.x + p.0 * room.w, room.y + p.1 * room.h);
    let known = |g: &Group| {
        let old = old?;
        old.mids.get(old.at.iter().position(|a| a.0 == g.id)?).map(there)
    };
    let known_all: Option<Places> = groups.iter().map(known).collect();
    // As they lie, if that still fits, a hair smaller at most, and is not much smaller than it could be.
    if let (Some(old), Some(mut at)) = (old, known_all.clone()) {
        let cards = &old.mids[old.at.len()..];
        let s = most.min(old.s * (room.w / old.size.0).min(room.h / old.size.1));
        at.extend(cards.iter().map(there));
        if land(s) > old.full * 0.8
            && cards.len() <= slots.len()
            && let Some(as_it_was) = sea(cards.len()).grow((s * 0.97, s), (APART, APART), at)
        {
            return Some(made(as_it_was, Some(old.full)));
        }
    }
    // The same numbers every time: the same games, the same town.
    let mut seed = 7u64;
    let mut any = || {
        seed = seed * 48271 % 0x7fffffff;
        seed as f32 / 0x7fffffff_u64 as f32
    };
    // So many more, each of a few places at the one that is furthest from the others.
    let mut more = |mut at: Places, n: usize| {
        for _ in 0..n {
            let far = |p: &(f32, f32)| {
                let all = at.iter().map(|a| (a.0 - p.0).hypot(2.0 * (a.1 - p.1)));
                all.fold(f32::MAX, f32::min)
            };
            let some = [(); 6].map(|_| there(&(any(), any())));
            at.extend(some.into_iter().max_by(|a, b| far(a).total_cmp(&far(b))));
        }
        at
    };
    // Many beginnings, and from there on only the few that come apart best.
    let all = sea(0);
    let guess = (0.55 / land(1.0)).sqrt().clamp(least, most);
    let (guess, things) = (0..20).find_map(|n| {
        let s = guess * 0.9f32.powi(n);
        Some((s, all.things(s)?))
    })?;
    let mut some: Vec<(f32, Places)> = (0..16)
        .map(|_| {
            let mut at = more(vec![], groups.len());
            let far = (0..12).map(|_| all.push(&things, &mut at, APART)).last();
            (far.unwrap_or_default(), at)
        })
        .collect();
    some.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best: Option<(f32, Places)> = None;
    for (i, (_, at)) in some.into_iter().enumerate() {
        let from = best.as_ref().map_or((guess * 0.75).max(least), |b| b.0 * 1.01);
        if from > most || (i > 2 && best.is_some()) {
            break;
        }
        if let Some(found) = all.grow((from, most), (APART, APART), at) {
            best = Some(found);
        }
    }
    let best = best?;
    let was =
        known_all.and_then(|at| all.grow(((best.0 * 0.8).max(least), most), (APART, APART), at));
    let (s, lie) = was.filter(|w| w.0 > best.0 * 0.93).unwrap_or(best);
    // Then water for cards, the first ones beside the islands that want them: of a few ways the one where the most of
    // them find a place, and of these the one with the largest islands.
    let sizes = ((s * ROOMY).max(least).min(s * 0.97), s * 0.97);
    let beside: Vec<((f32, f32), bool)> = wants
        .iter()
        .filter_map(|w| Some((lie[groups.iter().position(|g| g.id == w.0)?], w.1)))
        .take(slots.len())
        .collect();
    let ways = (0..=slots.len()).flat_map(|n| SIDES.map(|side| (n, side))).skip(SIDES.len() - 1);
    let found = ways.filter_map(|(n, (x, y))| {
        let mut at = lie.clone();
        // What keeps failing hangs over its cloud.
        let place = |(p, cloud): &((f32, f32), bool)| {
            (p.0 + x * room.w, p.1 + if *cloud { -0.2 } else { y } * room.h)
        };
        at.extend(beside.iter().take(n).map(place));
        let at = more(at, n.saturating_sub(beside.len()));
        let (s, at) = if n == 0 { (s, at) } else { sea(n).grow(sizes, (APART, APART), at)? };
        // A little smaller, and the water between them gets as even as it can.
        let s = (s * 0.97).max(least);
        let even = sea(n).grow((s, s), (APART, 80.0), at.clone());
        let plan = made(even.unwrap_or((s, at)), None);
        Some((hangs(&plan), plan))
    });
    found.max_by(|(a, p), (b, q)| a.cmp(b).then(p.s.total_cmp(&q.s))).map(|best| best.1)
}
/// Where water for a card is tried, from the middle of its island, in shares of the room: in front of the houses, or beside them.
const SIDES: [(f32, f32); 4] = [(-0.12, 0.2), (0.12, 0.2), (-0.2, 0.0), (0.2, 0.0)];
/// So much smaller the islands may get for a card.
const ROOMY: f32 = 0.84;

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
    hung: Vec<Hung>,
    left: Vec<Hung>,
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
        let t = Print::of(k);
        let (u, wait) = (s * C, m.wide("888 waiting", t.cap).ceil());
        // The raft lies so far before the PC that there is water also behind its foxes.
        let fox = FOX.max(26.0 * s) / u;
        let far = 8.4 + 1.25 * fox;
        // Its words lie under its long side, in the corner.
        let y =
            (low - 14.0 - 10.2 * u).min(low - 10.0 - t.line - wait / 2.0 - (far / 2.0 + 1.45) * u);
        let mut o = (room.x + 20.0 + (far + 1.9) * u, y);
        if alone {
            o = (room.x + room.w / 2.0 - 3.2 * u, room.y + room.h / 2.0 - 3.0 * u);
        }
        let raft = (o.0 - far * u, o.1 + far / 2.0 * u);
        let corner = (raft.0 - 1.9 * u, raft.1 + 1.45 * u);
        let word = rect(corner.0 + 4.0, corner.1 + wait / 2.0 + 6.0, wait, t.line);
        let (foot, high) =
            ((o.0 + 6.4 * u, o.1 + 10.2 * u), if small { t.line } else { 2.0 * t.line });
        let top = (foot.1 + WORDS.1).min(low - 8.0 - high);
        let says = if small { "This PC, 8" } else { "128 of 128 GB · 100% busy" };
        let wide = m.wide(says, t.cap).ceil();
        let words = rect(foot.0 + 2.0 * (foot.1 - top + 4.0), top, wide, high);
        let pcs = [
            Body::block((-0.7, -0.7, -1.1), (13.0, 6.6, 2.2)).put(o, u),
            Body::block((7.7, 0.5, 0.0), (3.5, 4.2, 5.8)).put(o, u),
            Body::of(&words),
        ];
        let block = Body::block((0.0, 0.0, -0.5), (6.4, 1.9, 0.5 + fox));
        let rafts = [block.put(raft, u), Body::of(&word)];
        Port { pc: Land::new(o, s), raft: Land::new(raft, s), pcs, rafts }
    }
}

/// At most so many cards.
const CARDS: usize = 5;
/// At most so many islands, and none with houses smaller than this: the last ones are left out.
const ISLES: usize = 8;
const LEAST: f32 = 0.42;

/// An island with its name and its boat: the bodies are the land, the boat, the name, the words of the boat.
fn group(i: &Isle, small: bool, t: Print, m: &dyn Measure) -> Group {
    let name = m.wide(&i.game.name, t.bold).min(t.most);
    // Wide enough for whatever its second line will say, so that nothing moves when that changes.
    let says = m.wide(&format!("{0} of {0} to-dos · 88 running", i.game.all), t.cap);
    let (wide, high) =
        if small { (name, t.line) } else { (name.max(says).min(t.most), 2.0 * t.line) };
    let mut land = vec![i.body()];
    let mut words = vec![(i.foot(), Body::of(&rect(WORDS.0, WORDS.1, wide.ceil() + 2.0, high)))];
    if let Some(ask) = &i.game.asks {
        let ((x, y, z), r) = (i.boat(), flag(ask, t, m));
        let flag = Body::of(&rect(-1.7, 0.8 - MAST, 1.5, 1.0)).put((x - y, (x + y) / 2.0 - z), 1.0);
        land.push(Body::block((x, y, z - 0.9), (5.4, 1.9, 2.4)).with(flag));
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
fn flag(ask: &Ask, t: Print, m: &dyn Measure) -> Rect {
    let wide = m.wide(asks(ask), t.bold).ceil() + 1.0;
    rect(4.0, wide / 2.0 + 6.0, wide, t.line)
}
fn asks(ask: &Ask) -> &'static str {
    match ask.what.as_str() {
        "publish" => "Publish?",
        "draft" => "Save it?",
        _ => "Run it?",
    }
}

/// How large a card is: the picture with a frame of 4, the job's name in one line or two, and one more line for some.
struct Size<'a> {
    wide: f32,
    shot: f32,
    t: Print,
    m: &'a dyn Measure,
}
impl<'a> Size<'a> {
    fn of(room: &Rect, t: Print, m: &'a dyn Measure) -> Self {
        let wide = (room.w / 7.0).clamp(168.0, 320.0).round();
        Size { wide, shot: ((wide - 8.0) * 9.0 / 16.0).round(), t, m }
    }
    fn title(&self, c: &Card) -> f32 {
        self.m.high(&c.title, self.t.bold, self.wide - 24.0).clamp(self.t.line, 2.0 * self.t.line)
    }
    fn high(&self, c: &Card) -> f32 {
        let above = if c.picture.is_some() { 4.0 + self.shot + 6.0 } else { 10.0 };
        above + self.title(c) + if c.says.is_empty() { 0.0 } else { self.t.line } + 8.0
    }
}
/// The stretches where a card of this size lies free when its left edge is at `x`: from and to for its upper edge.
fn free(room: &Rect, x: f32, (w, h): (f32, f32), solid: &[Body], gap: f32) -> Vec<(f32, f32)> {
    let own = Body::of(&rect(x, 0.0, w, h));
    let mut all: Vec<(f32, f32)> = solid
        .iter()
        .filter_map(|b| {
            let of = |i: usize| {
                let gap = gap * WAYS[i].2;
                (b.0[2 * i] - gap - own.0[2 * i + 1], b.0[2 * i + 1] + gap - own.0[2 * i])
            };
            let (beside, y) = (of(0), [of(1), of(2), of(3)]);
            let low = y.iter().fold(f32::MIN, |a, y| a.max(y.0));
            let high = y.iter().fold(f32::MAX, |a, y| a.min(y.1));
            (beside.0 < 0.0 && beside.1 > 0.0 && low < high).then_some((low, high))
        })
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut from, end) = (room.y + EDGE, room.y + room.h - EDGE - h);
    let mut found = vec![];
    for (low, high) in all.into_iter().chain([(end, end)]) {
        if low.min(end) >= from {
            found.push((from, low.min(end)));
        }
        from = from.max(high);
    }
    found
}
/// Where the line of a card ends: at its fox or its cloud.
struct Goal {
    at: (f32, f32),
    /// So much before it the line stops: beside a fox, at the edge of a cloud.
    back: f32,
    /// Whose house may stand in the way: its own.
    plot: usize,
}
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
impl Goal {
    fn line(&self, r: &Rect) -> [(f32, f32); 2] {
        let from = side(r, self.at);
        [from, short(from, self.at, self.back)]
    }
}

/// The longest line of a card, in shares of the room's width.
const LONG: f32 = 0.25;
/// What the line of one card has to do with.
struct Way<'a> {
    isle: &'a Isle<'a>,
    goal: Goal,
    /// The houses, the foxes and the cloud of its island: it crosses only its own.
    houses: Vec<(usize, Body)>,
    /// What it never crosses and the card never covers: other games, words, boats, cards with their lines.
    never: Vec<Body>,
    room: &'a Rect,
    /// Where water was kept free for a card: its left edge.
    slots: &'a [f32],
    /// It may cover its own land where nothing stands.
    lawn: bool,
}
impl Way<'_> {
    /// How long the line from a card that hangs here is. None: it would cross something, or be as long as `most`.
    fn long(&self, r: &Rect, most: f32) -> Option<f32> {
        let [from, to] = self.goal.line(r);
        let far = (from.0 - to.0).hypot(from.1 - to.1);
        let cut = |h: &(usize, Body)| h.0 != self.goal.plot && h.1.cut(from, to, 0.0);
        let free = far <= self.room.w * LONG
            && far < most
            && !self.houses.iter().any(cut)
            && !self.never.iter().any(|b| b.cut(from, to, 6.0));
        free.then_some(far)
    }
    /// The free place for a card of this size with the best line, so far from everything else.
    fn place(&self, size: (f32, f32), gap: f32) -> Option<Rect> {
        let (room, near) = (self.room, self.isle.bodies[0].rect());
        let reach = room.w * LONG;
        let mut solid = self.never.clone();
        if self.lawn {
            solid.extend(self.isle.stands().iter().map(|s| s.1));
        } else {
            solid.push(self.isle.bodies[0]);
        }
        let mut all: Vec<(f32, Rect)> = vec![];
        let from = (room.x + EDGE).max(near.x - reach - size.0);
        let to = (room.x + room.w - EDGE - size.0).min(near.x + near.w + reach);
        let steps = (0..).map(|i| from + i as f32 * size.0 / 6.0).take_while(|x| *x <= to);
        let slots = self.slots.iter().copied().filter(|x| *x >= from && *x <= to);
        for x in steps.chain(slots) {
            for (from, to) in free(room, x, size, &solid, gap) {
                let beside = (self.goal.at.1 - size.1 / 2.0).clamp(from, to);
                for y in [from, (from + to) / 2.0, to, beside] {
                    let r = rect(x, y, size.0, size.1);
                    let far = (near.x - r.x - r.w).max(r.x - near.x - near.w).max(0.0);
                    let low = (near.y - r.y - r.h).max(r.y - near.y - near.h).max(0.0);
                    all.push((far.hypot(low), r));
                }
            }
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut best: Option<(f32, Rect)> = None;
        for (far, r) in all {
            let least = best.map_or(f32::MAX, |b| b.0);
            if far >= least.min(reach) {
                break;
            }
            if let Some(long) = self.long(&r, least) {
                best = Some((long, r));
            }
        }
        best.map(|b| b.1)
    }
}

/// A card on the sea.
#[derive(Clone)]
struct Hung {
    card: Card,
    r: Rect,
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
        hangs: &dyn Fn(&Plan, &HashMap<u64, usize>) -> (usize, usize),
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
                let mut wants: Vec<_> = t.cards.iter().map(|c| (hash(&c.game), c.fails)).collect();
                let mut seen = HashSet::new();
                wants.retain(|w| seen.insert(*w));
                let made = (0..=games.len()).rev().find_map(|n| {
                    // "and 4 more"
                    let more = (n < t.games.len()).then(|| Body::of(&more(r)));
                    let fixed: Vec<Body> = fixed.iter().copied().chain(more).collect();
                    let all = groups(n);
                    let least = if small || n < 2 { 0.1 } else { LEAST };
                    plan(
                        &all,
                        slots,
                        &fixed,
                        r,
                        (least, most),
                        &wants,
                        &|p| hangs(p, &self.seats),
                        old,
                    )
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
    fn hang(
        &mut self,
        t: &Town,
        plan: &Plan,
        isles: &[Isle],
        fixed: &[Body],
        size: &Size,
        most: usize,
    ) {
        let of = |c: &Card| isles.iter().find(|i| i.game.name == c.game);
        let who = |c: &Card| (c.job, c.fails, size.high(c) as i32, of(c).is_some());
        let foxes = |i: &Isle| i.foxes.iter().map(|f| (f.job.id, f.plot)).collect::<Vec<_>>();
        let lies = isles.iter().map(|i| (i.id, i.built, foxes(i))).collect::<Vec<_>>();
        let state = hash((plan.key, most, t.cards.iter().map(who).collect::<Vec<_>>(), lies));
        if state != self.tried {
            let had = std::mem::take(&mut self.hung);
            let lost = |c: &&Card| had.iter().all(|h| h.card.job != c.job);
            // The open job and what keeps failing go first: then all of them look for a place anew.
            let first = t.cards.first().filter(|c| c.fails || t.open == Some(c.job));
            let new = plan.key != self.plan || first.filter(lost).is_some();
            let mut hung: Vec<Hung> = vec![];
            let slots = plan.mids[plan.at.len()..].iter();
            let slots: Vec<f32> =
                slots.map(|p| t.room.x + p.0 * t.room.w - size.wide / 2.0).collect();
            // Who has one keeps it, then each game gets its first, then whoever comes.
            for turn in 0..3 {
                let stay = turn == 0;
                for c in &t.cards {
                    let high = size.high(c);
                    let was = had.iter().find(|h| h.card.job == c.job && high <= h.r.h);
                    let was = was.filter(|_| stay && !new);
                    if hung.len() >= most
                        || stay != was.is_some()
                        || hung
                            .iter()
                            .any(|h| h.card.job == c.job || turn == 1 && h.card.game == c.game)
                    {
                        continue;
                    }
                    let Some((isle, goal)) = of(c).and_then(|i| Some((i, i.goal(c)?))) else {
                        continue;
                    };
                    let mut never: Vec<Body> = hung.iter().map(|h| Body::of(&h.r)).collect();
                    let lines = hung.iter().filter_map(|h| h.line(isles));
                    never.extend(lines.map(|[a, b]| Body::line(a, b)));
                    never.extend(fixed);
                    never.extend(isles.iter().flat_map(|i| {
                        // Its line may cross its own land.
                        &i.bodies[usize::from(i.id == isle.id)..]
                    }));
                    if isle.game.asks.is_some() {
                        let (at, size) = isle.pier();
                        never.push(Body::block(at, size).put(isle.land.o, isle.land.s * C));
                    }
                    let reach = t.room.w * LONG + size.wide;
                    let near = isle.bodies[0];
                    never.retain(|b| near.off(b, reach).is_some());
                    let (room, houses) = (&t.room, isle.stands());
                    let mut way =
                        Way { isle, goal, houses, never, room, slots: &slots, lawn: false };
                    // With calm water around it if there is any.
                    // Is there none left, it lies over what is empty of its own land.
                    let look = |way: &mut Way| {
                        [(false, 24.0), (false, APART), (true, APART)].into_iter().find_map(
                            |(lawn, gap)| {
                                way.lawn = lawn;
                                way.place((size.wide, high), gap)
                            },
                        )
                    };
                    let mut found = was.is_none().then(|| look(&mut way)).flatten();
                    // If need be its line goes over the roofs, last of all over a crane, never over a fox or the cloud.
                    // A cloud hangs above them.
                    if !c.fails {
                        way.houses.drain(..isle.built);
                        if was.is_none() {
                            found = found.or_else(|| look(&mut way));
                        }
                        way.houses.retain(|h| h.0 != CRANE_AT);
                    }
                    let r = match was {
                        Some(h) => {
                            let r = Rect { h: high, ..h.r };
                            way.long(&r, f32::MAX).map(|_| r)
                        }
                        None => found.or_else(|| look(&mut way)),
                    };
                    hung.extend(r.map(|r| Hung { card: c.clone(), r }));
                }
            }
            // The most wanted first, also when another one kept its place.
            hung.sort_by_key(|h| t.cards.iter().position(|c| c.job == h.card.job));
            self.left.extend(had);
            (self.hung, self.tried, self.plan) = (hung, state, plan.key);
        }
        // Another picture, another time.
        for h in &mut self.hung {
            h.card = t.cards.iter().find(|n| n.job == h.card.job).unwrap_or(&h.card).clone();
        }
        self.left.retain(|l| self.hung.iter().all(|h| h.card.job != l.card.job));
    }
}
impl Hung {
    /// From the card to where its line ends.
    fn line(&self, isles: &[Isle]) -> Option<[(f32, f32); 2]> {
        let isle = isles.iter().find(|i| i.game.name == self.card.game)?;
        Some(isle.goal(&self.card)?.line(&self.r))
    }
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
    let print = Print::of(k);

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
    fixed.extend(port.pcs.iter().copied().chain(port.rafts.map(|r| r.wider(CALM))));
    let cards = if small { 0 } else { CARDS };
    // Water is kept free for them, whoever they belong to.
    let size = Size::of(&room, print, m);
    let slots = vec![(size.wide, size.shot + 18.0 + 3.0 * print.line); cards];
    let groups = |n: usize| {
        // In the same order whoever is at work.
        let mut all: Vec<Isle> = games[..n].iter().map(|g| Isle::new(g, each)).collect();
        all.sort_by_key(|i| i.id);
        all.iter().map(|i| group(i, small, print, m)).collect()
    };
    let settled = |plan: &Plan, seats: &mut HashMap<u64, usize>| {
        let mut isles: Vec<Isle> = vec![];
        for g in &games {
            let mut i = Isle::new(g, each);
            let Some(&(_, at)) = plan.at.iter().find(|a| a.0 == i.id) else { continue };
            i.land = Land::new(at, plan.s);
            i.bodies = group(&i, small, print, m).put(at, plan.s * C);
            i.settle(seats);
            isles.push(i);
        }
        // From the back to the front.
        let low = |i: &Isle| i.land.p((i.w, i.d, 0.0)).1;
        isles.sort_by(|a, b| low(a).total_cmp(&low(b)));
        let left = t.games.len() > plan.at.len();
        let fixed: Vec<Body> =
            fixed.iter().copied().chain(left.then(|| Body::of(&more(&room)))).collect();
        (isles, fixed)
    };
    // So many games would have a card there, and so many cards would hang.
    let hangs = |plan: &Plan, seats: &HashMap<u64, usize>| {
        let mut keep = Keep { seats: seats.clone(), ..Keep::default() };
        let (isles, fixed) = settled(plan, &mut keep.seats);
        keep.hang(t, plan, &isles, &fixed, &size, cards);
        let games = keep.hung.iter().map(|h| &h.card.game).collect::<HashSet<_>>().len();
        (games, keep.hung.len())
    };
    let plan = keep.lay(t, &games, each, &groups, &fixed, &slots, (small, 1.45 * k), &hangs);
    let (mut isles, fixed) = settled(&plan, &mut keep.seats);

    let foxes = isles.iter().flat_map(|i| i.foxes.iter().map(move |f| (i.id, f)));
    let foxes: Vec<Gone> =
        foxes.map(|(isle, f)| Gone { job: f.job.id, isle, plot: f.plot }).collect();
    let here = |job: u64| foxes.iter().any(|f| f.job == job);
    keep.seats.retain(|job, _| here(*job));
    keep.gone.append(&mut keep.foxes);
    keep.gone.retain(|f| !here(f.job));
    keep.foxes = foxes;
    keep.hang(t, &plan, &isles, &fixed, &size, cards);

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
    for Hung { card: c, r } in &keep.hung {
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
            ops.push(line(rect(x, y, print.most, print.line), &g.name, print.bold, INK));
            if over == Some(Hit::Game(g.name.clone())) {
                let wide = m.wide(&g.name, print.bold).min(print.most);
                let points = vec![(x, y + print.line - 1.5), (x + wide, y + print.line - 1.5)];
                ops.push(Op::Line { points, wide: 1.0, dash: 0.0, color: INK });
            }
            if !small {
                ops.push(line(
                    rect(x, y + print.line, print.most, print.line),
                    say,
                    print.cap,
                    SOFT,
                ));
            }
        });
        if let Some(ask) = &i.game.asks {
            // It comes in from the left.
            let come = go(("boat", ask.job, 0), 0.0, 1.0);
            let (x, y, z) = i.boat();
            let at = (x - 4.0 * (1.0 - come), y, z);
            let (corner, word) = (i.land.flat(stern(at)), flag(ask, print, m));
            faded(alpha.min(come), &mut ops, |ops| {
                let mut pier = Land::new(i.land.o, i.land.s);
                pier.block(0.0, i.pier().0, i.pier().1, WOOD);
                pier.draw(ops);
                boat(Land::new(i.land.p(at), i.land.s), ops);
                let r = rect(corner.0 + word.x, corner.1 + word.y, word.w, word.h);
                ops.push(line(r, asks(ask), print.bold, NEED));
            });
        }
    }

    let cpu = go(("cpu", 0, 0), t.pc.cpu, t.pc.cpu);
    let words = port.pcs[2].rect();
    // The words are where they belong from the start: only what is drawn glides.
    power(&t.pc, cpu, port.pc, &mut ops);
    names.push(line(rect(words.x, words.y, words.w, print.line), "This PC", print.bold, INK));
    if !small {
        let r = rect(words.x, words.y + print.line, words.w, print.line);
        names.push(line(r, &t.pc.say, print.cap, SOFT));
    }
    if t.waiting > 0 {
        faded(go(("raft", 0, 0), 0.0, 1.0), &mut ops, |ops| {
            raft(t.waiting.min(3), port.raft, ops);
            ops.push(line(port.rafts[1].rect(), &waits, print.cap, SOFT));
        });
    }
    if t.games.len() > plan.at.len() {
        let says = format!("and {} more", t.games.len() - plan.at.len());
        names.push(line(more(&room), &says, Type::Cap, SOFT));
    }
    ops.append(&mut names);

    keep.left.retain(|Hung { card: c, r }| {
        let alpha = go(("left", c.job, 0), 1.0, 0.0);
        if alpha > 0.0 {
            faded(alpha, &mut ops, |ops| card(c, r, &size, false, ops));
        }
        alpha > 0.0
    });
    for h in &keep.hung {
        let (c, r) = (&h.card, h.r);
        let here = go(("card", c.job, 0), 0.0, 1.0);
        let (x, y) = (go(("card", c.job, 1), r.x, r.x), go(("card", c.job, 2), r.y, r.y));
        let r = rect(x, y + 8.0 * (1.0 - here), r.w, r.h);
        faded(here, &mut ops, |ops| {
            if let Some([from, to]) = (Hung { r, ..h.clone() }).line(&isles) {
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
    let title = rect(r.x + 12.0, y, r.w - 24.0, size.title(c));
    let mut says = line(title, &c.title, size.t.bold, INK);
    if let Op::Text { wrap, .. } = &mut says {
        *wrap = true;
    }
    ops.push(says);
    let high = size.t.line;
    y += title.h;
    if c.fails {
        ops.push(Op::Circle { at: (r.x + 16.0, y + high / 2.0), radius: 4.0, color: NEED });
    }
    let x = if c.fails { 28.0 } else { 12.0 };
    ops.push(line(rect(r.x + x, y, r.w - 12.0 - x, high), &c.says, size.t.cap, BG_SOFT));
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
        fn high(&self, text: &str, font: Type, w: f32) -> f32 {
            (self.wide(text, font) / w).ceil().max(1.0) * 16.0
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

    /// `b` is a card of the island `a`.
    fn on_its_land(t: &Town, a: &Spot<Hit>, b: &Spot<Hit>) -> bool {
        let of = |job| t.cards.iter().find(|c| c.job == job).map(|c| Hit::Game(c.game.clone()));
        matches!(b.does, Hit::Card(job) if of(job).as_ref() == Some(&a.does))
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
                    // A card may lie over its own lawn.
                    let lawn = usize::from(on_its_land(&t, a, b));
                    let on = bodies(a)[lawn..]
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

    /// If these two are nearer to each other than `gap`, worked out without the layout's own arithmetic.
    fn touch(a: &Body, b: &Body, gap: f32) -> bool {
        (0..4).all(|i| a.0[2 * i] - gap < b.0[2 * i + 1] && b.0[2 * i] - gap < a.0[2 * i + 1])
    }
    /// All points that something is drawn with.
    fn points(ops: &[Op]) -> Vec<(f32, f32)> {
        let ends =
            |r: &Rect| vec![(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)];
        let of = |op: &Op| match op {
            Op::Shape { points, .. } | Op::Line { points, .. } => points.clone(),
            Op::Circle { at, radius, .. } => {
                let round = |i: i32| (i as f32 / 16.0 * std::f32::consts::TAU).sin_cos();
                (0..16).map(round).map(|(x, y)| (at.0 + radius * x, at.1 + radius * y)).collect()
            }
            Op::Fill { r, .. } | Op::Fox(r) => ends(r),
            _ => vec![],
        };
        ops.iter().flat_map(of).collect()
    }
    /// A town that nobody has thought of: 1 to 8 games, windows from 860 x 700 to 2560 x 1400, some with a job beside.
    fn some(seed: u64) -> Town {
        let mut seed = seed;
        let mut any = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let (w, h) = ((860 + any(1700)) as f32, (596 + any(700)) as f32);
        let mut t = busy(if any(3) == 0 { (w * 0.72).max(500.0) } else { w }, h);
        let long = "Camera follows the winner after the round and never seems to come to its end";
        t.games = (0..1 + any(8))
            .map(|i| {
                let all = [0, 3, 8, 17, 26, 36, 40, 90][any(8)];
                let name = format!("{i} {}", &long[..any(long.len())]);
                let mut g = game(&name, any(all + 1), all, 100 * i as u64, any(7) as u64);
                (g.stuck, g.last) = (any(4) == 0, any(9) as i64);
                g.asks = (any(4) == 0)
                    .then(|| Ask { job: g.running.len() as u64, what: "publish".into() });
                g
            })
            .collect();
        t.cards = vec![];
        for g in &t.games {
            let n = any(4);
            for j in g.running.iter().take(n) {
                let mut c = card(j.id, &g.name, ["", "5:47 am"][any(2)]);
                (c.title, c.fails) = (long[..1 + any(60)].into(), g.stuck && any(2) == 0);
                c.picture = c.picture.filter(|_| any(4) > 0);
                t.cards.push(c);
            }
        }
        t.open = t.cards.first().map(|c| c.job).filter(|_| any(2) == 0);
        t.waiting = any(3) * 20;
        t
    }
    /// Everything on the sea lies apart from everything else, and a card's line crosses nothing but its own island.
    fn lies_apart(t: &Town, (ops, spots): &Seen, what: &str) {
        let head =
            Spot { r: rect(t.room.x, t.room.y, 480.0, 52.0), shape: vec![], ..spots[0].clone() };
        let more = words(ops).into_iter().find(|w| w.1.starts_with("and ")).map(|w| w.0);
        let mut all = vec![("the head", vec![Body::of(&head.r)])];
        all.extend(more.map(|r| ("the rest", vec![Body::of(&r)])));
        let things = spots.iter().filter(|s| !matches!(s.does, Hit::Job(_)));
        all.extend(things.map(|s| (s.name.as_str(), s.shape.clone())));
        for (i, (name, a)) in all.iter().enumerate() {
            for b in a {
                let r = b.rect();
                let ends = [(r.x + 1.0, r.y + 1.0), (r.x + r.w - 1.0, r.y + r.h - 1.0)];
                assert!(ends.iter().all(|e| t.room.has(*e)), "{name} leaves the sea, {what}");
            }
            for (other, b) in &all[i + 1..] {
                let of = |shape: &Vec<Body>| spots.iter().find(|s| s.shape == *shape);
                let lawn = of(a).zip(of(b)).is_some_and(|(a, b)| on_its_land(t, a, b));
                let a = &a[usize::from(lawn)..];
                // The flag of a boat stands before its own shore, see `a_boat_lies_in_open_water`.
                let own = other.strip_prefix("Publish? ").is_some_and(|g| name.starts_with(g));
                let near =
                    a.iter().any(|a| b.iter().any(|b| touch(a, b, if own { 0.0 } else { 8.0 })));
                assert!(!near || own, "{name} and {other} touch, {what}");
            }
        }
        let hangs = |s: &&Spot<Hit>| matches!(s.does, Hit::Card(_));
        for card in spots.iter().filter(hangs) {
            let on = |f: &&Spot<Hit>| {
                matches!(f.does, Hit::Job(_)) && touch(&f.shape[0], &card.shape[0], 0.0)
            };
            let fox = spots.iter().find(on);
            assert!(fox.is_none(), "{} lies on {}, {what}", card.name, fox.unwrap().name);
        }
        let mut lines = 0;
        for (i, op) in ops.iter().enumerate() {
            let Op::Line { points, wide: 1.2, color: INK, .. } = op else { continue };
            let [(x, y), to] = points[..] else { panic!("{op:?}") };
            // The line, its dot, the card.
            let Op::Fill { r, .. } = &ops[i + 2] else { panic!("{:?}", ops[i + 2]) };
            let here = |s: &&Spot<Hit>| (s.r.x - r.x).hypot(s.r.y - r.y) < 0.1;
            let card = spots.iter().filter(|s| matches!(s.does, Hit::Card(_))).find(here).unwrap();
            let c = t.cards.iter().find(|c| card.does == Hit::Card(c.job)).unwrap();
            let steps = ((to.0 - x).hypot(to.1 - y)) as i32 + 1;
            for n in 0..=steps {
                let k = n as f32 / steps as f32;
                let at = (x + (to.0 - x) * k, y + (to.1 - y) * k);
                let on = all.iter().find(|(name, shape)| {
                    let own = |i: usize| i == 0 && name.starts_with(&c.game);
                    *shape != card.shape
                        && shape.iter().enumerate().any(|(i, b)| !own(i) && b.has(at))
                });
                assert!(on.is_none(), "the line of {} crosses {}, {what}", c.title, on.unwrap().0);
            }
            lines += 1;
        }
        let cards = spots.iter().filter(|s| matches!(s.does, Hit::Card(_))).count();
        assert_eq!(lines, cards, "each card has a line, {what}");
    }

    #[test]
    fn nothing_touches_anything_else() {
        let mut cards = [0; CARDS + 1];
        for seed in 0..150 {
            let (mut t, mut keep) = (some(seed), Keep::default());
            for step in ["as it opens", "a job ends", "another job is opened", "a job beside it"] {
                match step {
                    "a job ends" => t.games.iter_mut().for_each(|g| drop(g.running.pop())),
                    "another job is opened" => t.open = t.cards.last().map(|c| c.job),
                    "a job beside it" => t.room.w = (t.room.w * 0.72).max(500.0),
                    _ => {}
                }
                t.cards.sort_by_key(|c| Some(c.job) != t.open);
                let seen = scene(&t, &mut keep);
                let what = format!("town {seed}, {step}, {} x {}", t.room.w, t.room.h);
                lies_apart(&t, &seen, &what);
                cards[seen.1.iter().filter(|s| matches!(s.does, Hit::Card(_))).count()] += 1;
            }
        }
        println!("towns with 0, 1, 2 and more cards: {cards:?}");
    }

    #[test]
    fn what_is_drawn_lies_in_what_it_covers() {
        let within = |ops: &[Op], all: &[Body], what: &str| {
            for (x, y) in points(ops) {
                let near = Body::of(&rect(x - 1.5, y - 1.5, 3.0, 3.0));
                assert!(all.iter().any(|b| touch(b, &near, 0.0)), "{what} at {x} {y}");
            }
        };
        for s in [LEAST, 0.8, 1.6] {
            for (all, built) in (0..=40).flat_map(|n| [(40, n), (n, n / 2), (3, n % 4), (0, 0)]) {
                let mut g = game("City", built, all, 0, 9);
                (g.stuck, g.asks) = (true, Some(Ask { job: 1, what: "publish".into() }));
                let mut i = Isle::new(&g, 1);
                (i.land, i.bodies) = (
                    Land::new((500.0, 300.0), s),
                    group(&i, false, Print::of(s), &Wide).put((500.0, 300.0), s * C),
                );
                i.settle(&mut HashMap::new());
                let mut ops = vec![];
                i.draw(None, None, &mut vec![], &mut |_, _, to| to, &mut ops);
                within(&ops, &i.bodies[..1], "an island");
                let mut ops = vec![];
                boat(Land::new(i.land.p(i.boat()), s), &mut ops);
                within(&ops, &i.bodies[1..2], "a boat");
                // In open water: behind it lies its own shore, whose lower edge is a line in this direction.
                let shore = i.land.p((0.0, i.d + 0.7, -1.1));
                let far = |p: (f32, f32)| ways(p)[2] - ways(shore)[2];
                assert!(points(&ops).into_iter().map(far).fold(f32::MAX, f32::min) > 5.0 * s);
            }
        }
        for (w, h) in SIZES {
            let port =
                Port::new(&rect(0.0, 0.0, w, h), (w / 1180.0).min(h / 656.0), false, false, &Wide);
            let [mut pc, mut raft] = [vec![], vec![]];
            power(
                &Pc { other: 0.5, studios: 0.5, cpu: 1.0, ..Pc::default() },
                1.0,
                port.pc,
                &mut pc,
            );
            within(&pc, &port.pcs, "the PC");
            self::raft(3, port.raft, &mut raft);
            within(&raft, &port.rafts, "the raft");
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
        // Each line ends at the fox of its card, or beside it on its island.
        let ends = |s: &Seen, t: &Town| {
            let end = |op: &Op| match op {
                Op::Circle { at, radius: 3.0, color: INK } => Some(*at),
                _ => None,
            };
            let ends: Vec<_> = s.0.iter().filter_map(end).collect();
            assert_eq!(ends.len(), cards(s).len());
            for (at, id) in ends.into_iter().zip(cards(s)) {
                let game = &t.cards.iter().find(|c| c.job == id).unwrap().game;
                let own = [Hit::Job(id), Hit::Game(game.clone())];
                assert!(own.contains(hit(&s.1, at).unwrap()), "{id} at {at:?}");
            }
        };
        let s = scene(&t, &mut keep);
        assert_eq!(cards(&s)[0], 22, "what keeps failing goes first");
        assert!(cards(&s).len() > 1, "open water for two at least");
        ends(&s, &t);
        // Its fox is away for a moment: the others stay where they are.
        t.games[1].running.retain(|j| j.id != 22);
        let after = scene(&t, &mut keep);
        assert_eq!(cards(&after), cards(&s));
        ends(&after, &t);
        // The open job goes first, also before one of its own game that has a card.
        let mut open = t.cards[1].clone();
        (open.job, t.open) = (12, Some(12));
        t.cards.insert(0, open);
        let s = scene(&t, &mut keep);
        assert_eq!(cards(&s)[0], 12);
        ends(&s, &t);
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
