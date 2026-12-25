//! What the window shows and where, as a list of things to draw, in points (96 a inch). Everything here is plain Rust.
//! Sizes and colours are those of app/page.html.
use crate::data::*;
use crate::op::*;

pub const BG: u32 = 0xff1a1a1b;
const UP: u32 = 0xff29292b;
const HOVER: u32 = 0xff222224;
const SEL: u32 = 0xff303033;
const CARD: u32 = 0xff212123;
pub const INK: u32 = 0xffededee;
const SOFT: u32 = 0xffa3a4a8;
const RULE: u32 = 0xff2a2a2c;
const NEED: u32 = 0xffff8a2a;
const KIT: u32 = 0xff86b0c2;
const REST: u32 = 0xff47484d;
pub const ON: u32 = 0xff3d3d40;

pub const SIZE: (f32, f32) = (1180.0, 760.0);
const PANE: f32 = 340.0;
const LIST: f32 = 124.0;
const ROW: f32 = 34.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Tab(Page),
    Job(u64),
    Close,
    /// Only read aloud.
    Nothing,
}

/// A part of the window that scrolls. win.rs turns the wheel, draws the bar and lets it be dragged, and says `Ui::scroll`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scroll {
    pub view: Rect,
    /// How high all of it is, how far it is scrolled now, and where it glides to.
    pub whole: f32,
    pub at: f32,
    pub to: f32,
    pub which: usize,
}
impl Scroll {
    pub fn reach(&self) -> f32 {
        (self.whole - self.view.h).max(0.0)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub size: (f32, f32),
    pub ops: Vec<Op>,
    /// The later one lies on top. What is scrolled out of sight stays in the list with a height of 0: Tab gets there, and `Ui::reveal` brings it into view.
    pub spots: Vec<Spot<Hit>>,
    pub scrolls: Vec<Scroll>,
    /// When it looks different by itself, though nothing moves until then.
    pub again: Option<i64>,
}

/// The keys that are the view's: win.rs keeps Tab, Enter, Space, the page keys and Ctrl+A and C.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    First,
    Last,
    Esc,
    NextPage,
    PrevPage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Page {
    #[default]
    Now,
    Pc,
}

/// A number on its way, quick at first and soft at the end.
#[derive(Clone, Copy, Debug, Default)]
pub struct Glide {
    from: f32,
    pub to: f32,
    start: i64,
    ms: i64,
}
impl Glide {
    fn at(v: f32) -> Self {
        Glide { from: v, to: v, start: 0, ms: 0 }
    }
    pub fn go(&mut self, to: f32, now: i64, ms: i64) {
        *self = Glide { from: self.get(now), to, start: now, ms };
    }
    pub fn moves(&self, now: i64) -> bool {
        now < self.start + self.ms
    }
    pub fn get(&self, now: i64) -> f32 {
        if !self.moves(now) {
            return self.to;
        }
        let left = 1.0 - (now - self.start).max(0) as f32 / self.ms as f32;
        self.to + (self.from - self.to) * left.powi(3)
    }
}

struct Row {
    job: Job,
    /// 1: there, 0: gone. Its height and its colours follow.
    here: Glide,
    ended: i64,
}

#[derive(Default)]
pub struct Ui {
    pub data: Data,
    pub page: Page,
    pub open: Option<u64>,
    /// Stays while the pane slides out, and when the job has ended.
    shown: Option<(Job, i64)>,
    pane: Glide,
    rows: Vec<Row>,
    /// What Tab and the arrow keys are on; a click hides its ring (`keys`), not its place.
    pub focus: Option<Hit>,
    pub keys: bool,
    /// What the mouse holds down.
    pub down: Option<Hit>,
    pub mouse: Option<(f32, f32)>,
    pub scroll: Glide,
    pub pane_scroll: Glide,
    /// The owner has turned movement off in Windows.
    pub still: bool,
}

impl Ui {
    fn ms(&self, ms: i64) -> i64 {
        if self.still { 0 } else { ms }
    }

    pub fn take(&mut self, data: Data, now: i64) {
        let (first, ms) = (self.rows.is_empty() && self.data == Data::default(), self.ms(180));
        for row in &mut self.rows {
            if row.ended == 0 && !data.running.iter().any(|j| j.id == row.job.id) {
                row.ended = now;
                row.here.go(0.0, now, ms);
            }
        }
        for j in &data.running {
            match self.rows.iter_mut().find(|r| r.job.id == j.id) {
                Some(r) => {
                    if r.ended != 0 {
                        r.here.go(1.0, now, ms);
                    }
                    (r.job, r.ended) = (j.clone(), 0);
                }
                None => {
                    let mut here = Glide::at(if first { 1.0 } else { 0.0 });
                    if !first {
                        here.go(1.0, now, ms);
                    }
                    self.rows.push(Row { job: j.clone(), here, ended: 0 });
                }
            }
        }
        self.rows.sort_by_cached_key(|r| {
            (r.job.game == OTHER, r.job.game.to_lowercase(), r.job.since, r.job.id)
        });
        if let Some((job, ended)) = &mut self.shown {
            match data.running.iter().find(|j| j.id == job.id) {
                Some(j) => (*job, *ended) = (j.clone(), 0),
                None if *ended == 0 => *ended = now,
                None => {}
            }
        }
        self.data = data;
    }

    /// Forgets what has moved out. True while something still moves.
    pub fn moves(&mut self, now: i64) -> bool {
        self.rows.retain(|r| r.ended == 0 || r.here.moves(now));
        if self.open.is_none() && !self.pane.moves(now) {
            self.shown = None;
        }
        self.pane.moves(now)
            || self.scroll.moves(now)
            || self.pane_scroll.moves(now)
            || self.rows.iter().any(|r| r.here.moves(now))
    }

    pub fn open(&mut self, id: Option<u64>, now: i64) {
        let job = self.data.running.iter().find(|j| Some(j.id) == id).cloned();
        if id.is_some() && job.is_none() {
            return;
        }
        if let Some(job) = job {
            self.shown = Some((job, 0));
            self.pane_scroll = Glide::default();
        }
        self.open = id;
        self.pane.go(if id.is_some() { 1.0 } else { 0.0 }, now, self.ms(170));
    }

    /// What a click, Enter or a screen reader presses.
    pub fn press(&mut self, hit: Hit, now: i64) {
        match hit {
            Hit::Tab(page) => self.page = page,
            Hit::Job(id) => self.open(Some(id), now),
            Hit::Close => self.open(None, now),
            Hit::Nothing => {}
        }
    }

    pub fn key(&mut self, key: Key, size: (f32, f32), now: i64) {
        match key {
            Key::Up => self.step(-1, size, now),
            Key::Down => self.step(1, size, now),
            Key::First => self.step(-9999, size, now),
            Key::Last => self.step(9999, size, now),
            Key::Esc => self.open(None, now),
            Key::NextPage | Key::PrevPage => {
                self.page = if self.page == Page::Now { Page::Pc } else { Page::Now }
            }
            Key::Left | Key::Right => {}
        }
    }

    /// The page that `--page` names.
    pub fn show(&mut self, page: &str, now: i64) {
        match page {
            "pc" => self.page = Page::Pc,
            "job" => self.open(self.data.running.first().map(|j| j.id), now),
            _ => {}
        }
    }

    /// The arrow keys: from where the ring is.
    fn step(&mut self, by: isize, size: (f32, f32), now: i64) {
        let n = self.data.running.len();
        if n == 0 || self.page != Page::Now {
            return;
        }
        let was = self.data.running.iter().position(|j| self.focus == Some(Hit::Job(j.id)));
        let i =
            was.map_or(if by < 0 { n - 1 } else { 0 }, |i| i.saturating_add_signed(by).min(n - 1));
        let hit = Hit::Job(self.data.running[i].id);
        (self.focus, self.keys) = (Some(hit), true);
        self.reveal(&hit, size, now);
    }

    /// Scrolls it into sight, and with the first row the name of its group.
    pub fn reveal(&mut self, hit: &Hit, size: (f32, f32), now: i64) {
        let (tops, whole) = self.places(now);
        if let Some(r) = self.rows.iter().position(|r| *hit == Hit::Job(r.job.id)) {
            let room = size.1 - LIST - self.waits();
            let top = if r == 0 { 0.0 } else { tops[r] };
            let to = self.scroll.to.min(top).max(tops[r] + ROW - room).min((whole - room).max(0.0));
            self.scroll(0, to, 180, now);
        }
    }

    pub fn scroll(&mut self, which: usize, to: f32, ms: i64, now: i64) {
        let ms = self.ms(ms);
        let s = if which == 1 { &mut self.pane_scroll } else { &mut self.scroll };
        if to != s.to {
            s.go(to, now, ms);
        }
    }

    fn waits(&self) -> f32 {
        if self.data.waiting.is_empty() {
            12.0
        } else {
            17.0 + ROW * self.data.waiting.len() as f32
        }
    }

    /// The top of every row inside the list, and the height of all.
    fn places(&self, now: i64) -> (Vec<f32>, f32) {
        let mut y = 0.0;
        let mut tops = Vec::new();
        for (i, row) in self.rows.iter().enumerate() {
            y += self.head(i, now);
            tops.push(y);
            y += ROW * row.here.get(now);
        }
        (tops, y)
    }
    /// The height of the group's name above row `i`: 0 when it is not the first of its group.
    fn head(&self, i: usize, now: i64) -> f32 {
        let game = &self.rows[i].job.game;
        if i > 0 && self.rows[i - 1].job.game == *game
            || (*game == OTHER && self.rows.iter().all(|r| r.job.game == OTHER))
        {
            return 0.0;
        }
        let most = self
            .rows
            .iter()
            .filter(|r| r.job.game == *game)
            .map(|r| r.here.get(now))
            .fold(0.0, f32::max);
        most * if i == 0 { 20.0 } else { 32.0 }
    }

    pub fn scene(&self, size: (f32, f32), now: i64, m: &dyn Measure) -> Scene {
        let mut p = Pen { s: Scene { size, ..Default::default() }, m, fade: 1.0 };
        let mut x = 24.0;
        for (page, name) in [(Page::Now, "Now"), (Page::Pc, "This PC")] {
            let (w, on) = (m.wide(name, Type::Body), self.page == page);
            let r = rect(x - 12.0, 0.0, w + 24.0, 48.0);
            let lit = on || self.mouse.is_some_and(|m| r.has(m));
            p.text(rect(x, 14.0, w + 2.0, 20.0), name, Type::Body, if lit { INK } else { SOFT });
            if on {
                p.fill(rect(x, 42.0, w, 2.0), 1.0, INK);
            }
            p.spot(r, Hit::Tab(page), Role::Tab, name, on);
            x += w + 32.0;
        }
        match self.page {
            Page::Now => self.now(&mut p, now),
            Page::Pc => self.pc(&mut p),
        }
        p.s
    }

    fn now(&self, p: &mut Pen, now: i64) {
        let (d, (w, h)) = (&self.data, p.s.size);
        let pane = PANE * self.pane.get(now);
        let w = w - pane;
        let n = d.running.len();
        let count = |n: usize, what: &str| (n > 0).then(|| format!("{n} {what}"));
        let sub: Vec<_> = [count(d.finished, "finished this hour"), count(d.failed, "failed")]
            .into_iter()
            .flatten()
            .collect();
        let sub = if n == 0 && sub.is_empty() && d.waiting.is_empty() {
            "Jobs your agents send show up here.".into()
        } else {
            sub.join(" · ")
        };
        p.head(&if n > 0 { format!("{n} running") } else { "Nothing is running".into() }, &sub, w);

        let (tops, whole) = self.places(now);
        let room = h - LIST - self.waits();
        let reach = (whole - room).max(0.0);
        let scroll = self.scroll.get(now).min(reach);
        let view = rect(0.0, LIST, w, room);
        p.s.scrolls.push(Scroll { view, whole, at: scroll, to: self.scroll.to, which: 0 });
        p.s.ops.push(Op::Clip(view));
        for (i, row) in self.rows.iter().enumerate() {
            let (y, here) = (LIST + tops[i] - scroll, row.here.get(now));
            let head = self.head(i, now);
            if y > h || y + ROW < LIST - 32.0 {
                self.row_spot(p, row, rect(12.0, y, 0.0, 0.0));
                continue;
            }
            if head > 0.0 {
                p.fade = head / if i == 0 { 20.0 } else { 32.0 };
                p.text(
                    rect(24.0, y - 20.0, w - 48.0, 16.0),
                    &row.job.game,
                    Type::CapBold,
                    0xffc5c6ca,
                );
            }
            p.fade = here;
            self.row(p, row, rect(12.0, y - ROW * (1.0 - here) / 2.0, w - 24.0, ROW), view, now);
            p.fade = 1.0;
        }
        p.s.ops.push(Op::Unclip);

        let mut y = LIST + whole.min(room) + 8.0;
        if !d.waiting.is_empty() {
            p.fill(rect(12.0, y, w - 24.0, 1.0), 0.0, RULE);
            y += 5.0;
        }
        for (on, n) in &d.waiting {
            p.text(
                rect(24.0, y + 7.0, w - 48.0, 20.0),
                format!("{n} waiting {on}").trim(),
                Type::Body,
                SOFT,
            );
            y += ROW;
        }
        if let Some((job, ended)) = self.shown.as_ref().filter(|_| pane > 0.0) {
            self.pane(p, job, *ended, rect(w, 48.0, PANE, h - 48.0), now);
        }
    }

    fn row(&self, p: &mut Pen, row: &Row, r: Rect, view: Rect, now: i64) {
        let j = &row.job;
        let open = self.open == Some(j.id);
        let cell = (r.w - 24.0 - 72.0 - 48.0).max(0.0) / 16.0;
        if open {
            p.fill(r, 6.0, SEL);
        } else if self.mouse.is_some_and(|m| r.has(m) && view.has(m)) {
            p.fill(r, 6.0, HOVER);
        }
        let (x, y) = (r.x + 12.0, r.y + 7.0);
        let (chat, does) = (x + 5.0 * cell + 16.0, x + 9.0 * cell + 32.0);
        p.text(rect(x, y, 5.0 * cell, 20.0), &j.title, Type::Body, INK);
        p.text(rect(chat, y, 4.0 * cell, 20.0), &j.chat, Type::Body, SOFT);
        let (mut left, mut right) = (does, does + 7.0 * cell);
        if j.of > 0 {
            let wide = (7.0 * cell * 0.35).min(140.0);
            right -= wide;
            let n = if j.of > 12 { 1 } else { j.of };
            let (piece, full) = ((wide + 2.0) / n as f32, wide * (j.at as f32 - 0.5) / j.of as f32);
            for i in 0..n {
                let a = piece * i as f32;
                p.fill(
                    rect(right + a, r.y + 15.0, piece - 2.0, 4.0),
                    0.0,
                    if open { 0xff454549 } else { UP },
                );
                if full > a {
                    p.fill(rect(right + a, r.y + 15.0, (full - a).min(piece - 2.0), 4.0), 0.0, KIT);
                }
            }
            right -= 12.0;
        }
        let mut say = j.does.clone();
        if j.again > 0 {
            p.fill(rect(left, r.y + 13.0, 8.0, 8.0), 4.0, NEED);
            left += 16.0;
            say = format!("Same error {} times", j.again);
        }
        p.text(rect(left, y, right - left, 20.0), &say, Type::Body, INK);
        let until = if row.ended > 0 { row.ended } else { now };
        p.put(
            rect(r.x + r.w - 84.0, y, 72.0, 20.0),
            &span(until - j.since),
            Type::Body,
            true,
            SOFT,
            false,
        );
        let top = r.y.max(view.y);
        let hit = rect(r.x, top, r.w, (r.y + r.h).min(view.y + view.h) - top);
        self.row_spot(p, row, rect(hit.x, hit.y, hit.w, hit.h.max(0.0)));
    }
    fn row_spot(&self, p: &mut Pen, row: &Row, r: Rect) {
        let j = &row.job;
        if row.ended == 0 {
            let name = [&j.title, &j.chat, &j.does].map(String::as_str).join(", ");
            p.spot(r, Hit::Job(j.id), Role::Row, &name, self.open == Some(j.id));
        }
    }

    fn pane(&self, p: &mut Pen, j: &Job, ended: i64, r: Rect, now: i64) {
        let (x, w) = (r.x + 20.0, r.w - 40.0);
        p.fill(r, 0.0, CARD);
        p.copy(rect(x, r.y + 22.0, w - 34.0, 20.0), &j.title, Type::Bold, INK);
        let close = rect(x + w - 22.0, r.y + 20.0, 22.0, 24.0);
        let lit = self.mouse.is_some_and(|m| close.has(m));
        if lit {
            p.fill(close, 6.0, ON);
        }
        p.icon(
            &[(1.0, 1.0), (9.0, 9.0)],
            close.x + 6.0,
            close.y + 7.0,
            if lit { INK } else { SOFT },
        );
        p.icon(
            &[(9.0, 1.0), (1.0, 9.0)],
            close.x + 6.0,
            close.y + 7.0,
            if lit { INK } else { SOFT },
        );
        p.spot(close, Hit::Close, Role::Button, "Close", false);
        let game = if j.game == OTHER { "" } else { &j.game };
        let from =
            [game, &j.chat].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        p.copy(
            rect(x, r.y + 44.0, w, 20.0),
            if from.is_empty() { &j.folder } else { &from },
            Type::Body,
            SOFT,
        );

        let view = rect(r.x, r.y + 72.0, r.w, r.h - 84.0);
        p.s.ops.push(Op::Clip(view));
        let scroll = self.pane_scroll.get(now);
        let top = r.y + 80.0 - scroll;
        let mut y = top;
        let label = if ended > 0 {
            "Ended".into()
        } else if j.of > 0 {
            format!("Step {} of {}", j.at, j.of)
        } else {
            "Now".into()
        };
        p.copy(rect(x, y, w, 16.0), &label, Type::Cap, SOFT);
        y += 20.0;
        // Without a number of steps, or with another one than the text has: only what it does, then what is known.
        let known = j.of == j.steps.len();
        if !known {
            p.copy(rect(x, y, w, 20.0), &j.does, Type::Body, INK);
            y += 26.0;
        }
        for (i, step) in j.steps.iter().enumerate().filter(|_| known || j.of == 0) {
            let at = i + 1 == j.at;
            if i + 1 < j.at {
                p.icon(&[(1.0, 5.5), (4.0, 8.0), (9.0, 2.0)], x, y + 8.0, SOFT);
            } else if at {
                p.icon(&[(3.0, 1.0), (7.0, 5.0), (3.0, 9.0)], x, y + 8.0, INK);
            }
            p.copy(
                rect(x + 18.0, y + 3.0, w - 18.0, 20.0),
                step,
                Type::Body,
                if at { INK } else { SOFT },
            );
            y += 26.0;
        }
        if let Some((path, at)) = &j.picture {
            y += 16.0;
            p.s.ops.push(Op::Picture {
                r: rect(x, y, w, w * 9.0 / 16.0),
                round: 6.0,
                path: path.clone(),
                at: at.unwrap_or(0),
                none: 0xff1e1e20,
            });
            y += w * 9.0 / 16.0 + 6.0;
            let when = at
                .map_or("This run".into(), |t| format!("Last run, {}", clock(t + self.data.zone)));
            p.copy(rect(x, y, w, 16.0), &when, Type::Cap, SOFT);
            y += 16.0;
        }
        y += 16.0;
        let until = if ended > 0 { ended } else { now };
        for (name, value) in
            [("Running for", span(until - j.since)), ("Memory", format!("{:.1} GB", j.gb))]
        {
            p.copy(rect(x, y, 104.0, 20.0), name, Type::Body, SOFT);
            p.copy(rect(x + 112.0, y, w - 112.0, 20.0), &value, Type::Body, INK);
            y += 26.0;
        }
        p.s.ops.push(Op::Unclip);
        let to = self.pane_scroll.to;
        p.s.scrolls.push(Scroll { view, whole: y - top, at: scroll, to, which: 1 });
    }

    fn pc(&self, p: &mut Pen) {
        let (l, w) = (&self.data.load, p.s.size.0 - 48.0);
        let waits: Vec<_> = self
            .data
            .waiting
            .iter()
            .map(|(on, n)| format!("{n} waiting {on}").trim().to_string())
            .collect();
        p.head(
            &format!("{:.1} GB free", l.total - l.used),
            &if waits.is_empty() { "No job waits.".into() } else { waits.join(" · ") },
            p.s.size.0,
        );

        // The later one lies on the one before; only the left end is round.
        p.fill(rect(24.0, 132.0, w, 12.0), 4.0, UP);
        for (v, c) in [(l.used, REST), (l.studios, KIT)] {
            let long = w * (v / l.total.max(1.0)).clamp(0.0, 1.0) as f32;
            if long > 8.0 {
                p.fill(rect(24.0, 132.0, 8.0, 12.0), 4.0, c);
                p.fill(rect(28.0, 132.0, long - 4.0, 12.0), 0.0, c);
            }
        }
        let mut x = 24.0;
        for (name, v, c) in [
            ("Studios", l.studios, KIT),
            ("Other programs", l.used - l.studios, REST),
            ("Free", l.total - l.used, UP),
        ] {
            p.fill(rect(x, 160.0, 8.0, 8.0), 2.0, c);
            x += 16.0;
            for (t, c, gap) in [(name, INK, 8.0), (&format!("{v:.1} GB"), SOFT, 24.0)] {
                let wide = p.m.wide(t, Type::Body);
                p.text(rect(x, 154.0, wide + 2.0, 20.0), t, Type::Body, c);
                x += wide + gap;
            }
        }

        p.text(rect(24.0, 202.0, 200.0, 20.0), "Today", Type::Bold, INK);
        let (Some(first), Some(last)) = (l.bins.first(), l.bins.last()) else { return };
        const BIN: i64 = 300_000;
        let (from, to) = (first.0, (last.0 + BIN).max(first.0 + 12 * BIN));
        let (left, right, top, high) = (72.0, 24.0 + w, 234.0, 160.0);
        let at = |t: i64| left + (t - from) as f32 / (to - from) as f32 * (right - left);
        let up = |v: f64| top + high - (v / l.total).clamp(0.0, 1.0) as f32 * high;
        for (v, name) in [
            (0.0, "0".into()),
            (l.total / 2.0, format!("{:.0}", l.total / 2.0)),
            (l.total, format!("{:.0} GB", l.total)),
        ] {
            p.fill(rect(left, up(v), right - left, 1.0), 0.0, RULE);
            p.text(rect(24.0, up(v) - 8.0, 48.0, 16.0), &name, Type::Cap, SOFT);
        }
        let mut say = format!("Above the dashed line: {} GB that stay free", l.stay_free);
        let mut lit = None;
        for &(t, used, studios) in &l.bins {
            let (x, wide) = (at(t), at(t + BIN) - at(t));
            p.fill(rect(x, up(used), wide, up(studios) - up(used)), 0.0, REST);
            p.fill(rect(x, up(studios), wide, top + high - up(studios)), 0.0, KIT);
            let all = rect(x, top, wide, high);
            if self.mouse.is_some_and(|m| all.has(m)) {
                say = format!(
                    "{}: Studios {studios:.1} GB, other programs {:.1} GB",
                    clock(t + self.data.zone),
                    used - studios
                );
                lit = Some(all);
            }
        }
        if l.stay_free > 0.0 {
            let mut x = left;
            while x < right {
                p.fill(rect(x, up(l.total - l.stay_free), (right - x).min(3.0), 1.0), 0.0, INK);
                x += 7.0;
            }
        }
        if let Some(r) = lit {
            p.fill(r, 0.0, 0x1fffffff);
        }
        if lit.is_some() || l.stay_free > 0.0 {
            p.put(rect(right - 500.0, 204.0, 500.0, 16.0), &say, Type::Cap, true, SOFT, false);
        }
        const HOUR: i64 = 3_600_000;
        let hours = (to - from) as f32 / HOUR as f32;
        let every = HOUR * (hours / (w / 80.0).min(8.0)).ceil().max(1.0) as i64;
        let mut t = (from + self.data.zone + HOUR - 1).div_euclid(HOUR) * HOUR - self.data.zone;
        while t < to {
            if at(t) < right - 40.0 {
                p.text(rect(at(t), 402.0, 60.0, 16.0), &hour(t + self.data.zone), Type::Cap, SOFT);
            }
            t += every;
        }
    }
}

struct Pen<'a> {
    s: Scene,
    m: &'a dyn Measure,
    fade: f32,
}
impl Pen<'_> {
    fn tint(&self, color: u32) -> u32 {
        ((color >> 24) as f32 * self.fade).round() as u32 * 0x100_0000 + (color & 0xff_ffff)
    }
    fn fill(&mut self, r: Rect, round: f32, color: u32) {
        self.s.ops.push(Op::Fill { r, round, color: self.tint(color) });
    }
    fn text(&mut self, r: Rect, text: &str, font: Type, color: u32) {
        self.put(r, text, font, false, color, false);
    }
    fn copy(&mut self, r: Rect, text: &str, font: Type, color: u32) {
        self.put(r, text, font, false, color, true);
    }
    fn put(&mut self, r: Rect, text: &str, font: Type, right: bool, color: u32, copy: bool) {
        if !text.is_empty() && r.w > 0.0 {
            self.s.ops.push(Op::Text {
                r,
                text: text.into(),
                font,
                right,
                wrap: false,
                color: self.tint(color),
                copy,
            });
        }
    }
    fn icon(&mut self, points: &[(f32, f32)], x: f32, y: f32, color: u32) {
        let points = points.iter().map(|p| (x + p.0, y + p.1)).collect();
        self.s.ops.push(Op::Line { points, wide: 1.4, dash: 0.0, color });
    }
    fn spot(&mut self, r: Rect, does: Hit, role: Role, name: &str, on: bool) {
        self.s.spots.push(Spot { r, does, role, name: name.into(), on, off: false });
    }
    fn head(&mut self, title: &str, sub: &str, w: f32) {
        self.text(rect(24.0, 61.0, w - 48.0, 30.0), title, Type::Big, INK);
        self.text(rect(24.0, 91.0, w - 48.0, 20.0), sub, Type::Body, SOFT);
        self.spot(
            rect(24.0, 61.0, w - 48.0, 50.0),
            Hit::Nothing,
            Role::Text,
            &[title, sub].join(". "),
            false,
        );
    }
}

/// A text as it is set.
#[derive(Clone, Copy)]
pub struct Piece<'a> {
    pub r: Rect,
    pub text: &'a str,
    pub font: Type,
    pub right: bool,
    pub wrap: bool,
}

/// A place in the text that can be selected: which piece, and how many UTF-16 units into it.
pub type Mark = (usize, usize);

impl Scene {
    /// What the mouse is on.
    pub fn hit(&self, at: (f32, f32)) -> Option<&Spot<Hit>> {
        self.spots.iter().rev().find(|s| s.role != Role::Text && s.r.has(at))
    }
    /// The texts that can be selected.
    pub fn pieces(&self) -> impl Iterator<Item = Piece<'_>> {
        self.ops.iter().filter_map(|o| match o {
            Op::Text { r, text, font, right, wrap, copy: true, .. } => {
                Some(Piece { r: *r, text, font: *font, right: *right, wrap: *wrap })
            }
            _ => None,
        })
    }
    /// The piece that is nearest to the mouse: first by its line, then along it.
    pub fn nearest(&self, (x, y): (f32, f32)) -> Option<usize> {
        let far = |v: f32, a: f32, long: f32| (a - v).max(v - a - long).max(0.0);
        let key = |r: Rect| far(y, r.y, r.h) * 10_000.0 + far(x, r.x, r.w);
        self.pieces().enumerate().min_by(|a, b| key(a.1.r).total_cmp(&key(b.1.r))).map(|(i, _)| i)
    }
    /// The selected text: a new line for each line, a space inside one.
    pub fn copied(&self, a: Mark, b: Mark) -> String {
        let (mut all, mut line) = (String::new(), f32::NAN);
        for (i, Piece { r, text, .. }) in self.pieces().enumerate().skip(a.0).take(b.0 + 1 - a.0) {
            let units: Vec<u16> = text.encode_utf16().collect();
            let to = if i == b.0 { b.1.min(units.len()) } else { units.len() };
            let from = if i == a.0 { a.1.min(to) } else { 0 };
            if i > a.0 {
                all.push_str(if r.y == line { " " } else { "\r\n" });
            }
            all += &String::from_utf16_lossy(&units[from..to]);
            line = r.y;
        }
        all
    }
}

/// The word around a place, for the double click.
pub fn word_at(text: &str, at: usize) -> (usize, usize) {
    let units: Vec<u16> = text.encode_utf16().collect();
    let letter = |i: &usize| char::from_u32(units[*i] as u32).is_none_or(char::is_alphanumeric);
    let at = at.min(units.len());
    let from = (0..at).rev().take_while(letter).last().unwrap_or(at);
    let to = (at..units.len()).take_while(letter).last().map_or(at, |i| i + 1);
    (from, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Seven;
    impl Measure for Seven {
        fn wide(&self, t: &str, _: Type) -> f32 {
            7.0 * t.chars().count() as f32
        }
        fn high(&self, _: &str, _: Type, _: f32) -> f32 {
            20.0
        }
    }
    fn data(n: u64) -> Data {
        let steps = vec!["Starts the game".to_string(), "Clicks “Buy”".into(), "Waits 5 s".into()];
        let job = |id| Job {
            id,
            title: format!("Job {id}"),
            chat: "Chat".into(),
            game: if id % 2 == 0 { "City" } else { "Hats" }.into(),
            at: 2,
            of: 3,
            does: "Clicks “Buy”".into(),
            since: 1000,
            steps: steps.clone(),
            ..Default::default()
        };
        let mut running: Vec<Job> = (1..=n).map(job).collect();
        running.sort_by_key(|j| (j.game.clone(), j.id));
        Data { running, waiting: vec![("for a free Studio".into(), 40)], ..Default::default() }
    }
    fn ui(n: u64) -> Ui {
        let mut ui = Ui::default();
        ui.take(data(n), 5000);
        ui.moves(6000);
        ui
    }
    fn find(s: &Scene, t: &str) -> Rect {
        s.ops
            .iter()
            .find_map(|o| {
                matches!(o, Op::Text { text, .. } if text == t)
                    .then(|| if let Op::Text { r, .. } = o { *r } else { unreachable!() })
            })
            .unwrap_or_else(|| panic!("no {t}"))
    }

    #[test]
    fn stands_where_the_picture_has_it() {
        let s = ui(4).scene(SIZE, 6000, &Seven);
        assert_eq!(
            (find(&s, "4 running").x, find(&s, "City").y, find(&s, "Job 2").y, find(&s, "Hats").y),
            (24.0, 124.0, 151.0, 224.0)
        );
        assert_eq!((find(&s, "Chat").x, find(&s, "Clicks “Buy”").x), (356.25, 625.25));
        assert_eq!(find(&s, "40 waiting for a free Studio").x, 24.0);
    }

    #[test]
    fn rests_when_nothing_changes() {
        let mut u = ui(4);
        let old = Data {
            running: data(4).running.into_iter().map(|j| Job { since: -600_000, ..j }).collect(),
            ..data(4)
        };
        u.take(old.clone(), 6000);
        let a = u.scene(SIZE, 6000, &Seven);
        u.take(old, 7000);
        assert!(!u.moves(7000));
        assert_eq!(a, u.scene(SIZE, 7000, &Seven));
    }

    #[test]
    fn a_row_that_ends_closes_its_gap() {
        let mut u = ui(4);
        let y = |u: &Ui, t| find(&u.scene(SIZE, t, &Seven), "Hats").y;
        let mut d = data(4);
        d.running.remove(0);
        u.take(d, 10_000);
        assert_eq!(y(&u, 10_000), 224.0);
        assert!(u.moves(10_090) && y(&u, 10_090) < 224.0 && y(&u, 10_090) > 190.0);
        assert!(!u.moves(10_180));
        assert_eq!((y(&u, 10_180), u.rows.len()), (190.0, 3));
    }

    #[test]
    fn opens_slides_and_closes() {
        let mut u = ui(4);
        u.open(Some(4), 1000);
        assert_eq!(u.scene(SIZE, 1170, &Seven).pieces().next().unwrap().r.x, 860.0);
        u.open(None, 2000);
        assert!(u.moves(2100) && u.shown.is_some());
        assert!(!u.moves(2170) && u.shown.is_none());
        u.open(Some(99), 3000);
        assert_eq!(u.open, None);
    }

    #[test]
    fn keys_bring_the_row_into_view() {
        let mut u = ui(30);
        for _ in 0..40 {
            u.key(Key::Down, SIZE, 7000);
        }
        let s = u.scene(SIZE, 8000, &Seven);
        assert_eq!(u.focus, Some(Hit::Job(29)));
        assert_eq!(u.scroll.get(8000), s.scrolls[0].reach());
        let high = |id| s.spots.iter().find(|s| s.does == Hit::Job(id)).unwrap().r.h;
        // The rows above are out of sight and still in the list.
        assert_eq!((high(29), high(2)), (ROW, 0.0));
        for _ in 0..40 {
            u.key(Key::Up, SIZE, 9000);
        }
        assert_eq!((u.focus, u.scroll.get(9999)), (Some(Hit::Job(2)), 0.0));
    }

    #[test]
    fn selects_over_lines() {
        let mut u = ui(2);
        u.open(Some(2), 1000);
        let s = u.scene(SIZE, 9000, &Seven);
        let i = s.nearest((1100.0, 176.0)).unwrap();
        assert_eq!(s.pieces().nth(i).unwrap().text, "Clicks “Buy”");
        assert_eq!(s.copied((i, 7), (i + 1, 5)), "“Buy”\r\nWaits");
        let last = s.pieces().count() - 1;
        assert!(s.copied((0, 0), (last, 99)).ends_with("Running for 8 s\r\nMemory 0.0 GB"));
        assert_eq!(
            (word_at("Clicks “Buy”", 9), word_at("", 3), word_at("ab", 2)),
            ((8, 11), (0, 0), (0, 2))
        );
    }

    #[test]
    fn the_graph_names_its_moment() {
        let load = Load {
            total: 32.0,
            stay_free: 2.0,
            bins: (0..12).map(|i| (i * 300_000, 20.0, 5.0)).collect(),
            used: 20.0,
            studios: 5.0,
        };
        let mut u = Ui { page: Page::Pc, ..Default::default() };
        u.take(Data { load, ..Default::default() }, 0);
        find(&u.scene(SIZE, 0, &Seven), "Above the dashed line: 2 GB that stay free");
        u.mouse = Some((73.0 + 1084.0 / 12.0, 300.0));
        find(&u.scene(SIZE, 0, &Seven), "12:05 am: Studios 5.0 GB, other programs 15.0 GB");
        u.take(Data::default(), 0);
        u.scene((300.0, 200.0), 0, &Seven);
    }
}
