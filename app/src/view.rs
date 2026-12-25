//! A stand-in with the types and calls that win.rs is written for, until the real screens are here. It shows the running jobs as plain rows.
use crate::data::*;
use crate::op::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub size: (f32, f32),
    pub ops: Vec<Op>,
    pub spots: Vec<Spot<Hit>>,
    pub scrolls: Vec<Scroll>,
}
/// A part that scrolls: its place, how far it is, how far it can go.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scroll {
    pub r: Rect,
    pub at: f32,
    pub reach: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Job(u64),
    Pause,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    Enter,
    Escape,
    NextPage,
    LastPage,
}
#[allow(dead_code)] // the real screens make all of them
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Open(Option<u64>),
    Respond { ask: Ask, yes: bool },
    Pause(bool),
    Stop(u64),
    Keep,
    Phone(bool),
    Address(String),
    Code,
    Forget(u64),
}
/// The iPhone's way in, as the window fills it in.
#[allow(dead_code)]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Phone {
    pub on: bool,
    pub address: String,
    pub code: Option<(String, i64)>,
    pub phones: Vec<(u64, String, i64)>,
    pub error: String,
}

#[derive(Default)]
pub struct Ui {
    data: Data,
    focus: Option<Hit>,
    down: Option<Hit>,
    mouse: Option<(f32, f32)>,
    open: Option<u64>,
    at: f32,
    reach: f32,
    said: String,
    pub still: bool,
    pub phone: Phone,
}

impl Ui {
    pub fn take(&mut self, data: Data, _: i64) {
        self.data = data;
    }
    pub fn moves(&mut self, _: i64) -> bool {
        false
    }
    pub fn wake(&self, now: i64) -> Option<i64> {
        (!self.data.running.is_empty()).then_some((now / 1000 + 1) * 1000)
    }
    pub fn scene(&mut self, size: (f32, f32), now: i64, m: &dyn Measure) -> Scene {
        let mut s = Scene { size, ..Default::default() };
        let text = |r, text: String, font, color, copy| Op::Text {
            r,
            text,
            font,
            right: false,
            wrap: false,
            color,
            copy,
        };
        let title = format!("{} running", self.data.running.len());
        let r = rect(24.0, 24.0, m.wide(&title, Type::Big), 32.0);
        s.ops.push(text(r, title.clone(), Type::Big, 0xffededed, true));
        let none = Hit::Job(0);
        s.spots.push(Spot { r, does: none, role: Role::Text, name: title, on: false, off: false });
        let say = if self.data.paused { "Resume" } else { "Pause all" };
        let r = rect(size.0 - 120.0, 24.0, 96.0, 32.0);
        s.ops.push(Op::Fill { r, round: 6.0, color: 0xff303030 });
        let label = rect(r.x + 16.0, r.y + 6.0, r.w - 16.0, 20.0);
        s.ops.push(text(label, say.into(), Type::Body, 0xffededed, false));
        let (does, name) = (Hit::Pause, say.into());
        s.spots.push(Spot { r, does, role: Role::Button, name, on: false, off: false });
        s.ops.push(text(
            rect(24.0, 64.0, size.0 - 48.0, 20.0),
            self.said.clone(),
            Type::Body,
            0xffa3a3a3,
            true,
        ));

        let view = rect(0.0, 96.0, size.0, (size.1 - 96.0).max(0.0));
        self.reach = (36.0 * self.data.running.len() as f32 - view.h).max(0.0);
        self.at = self.at.min(self.reach);
        s.scrolls.push(Scroll { r: view, at: self.at, reach: self.reach });
        s.ops.push(Op::Clip(view));
        for (i, j) in self.data.running.iter().enumerate() {
            let r = rect(12.0, view.y + 36.0 * i as f32 - self.at, size.0 - 24.0, 36.0);
            let (does, on) = (Hit::Job(j.id), self.open == Some(j.id));
            let top = r.y.max(view.y);
            let seen = rect(r.x, top, r.w, (r.y + r.h - top).max(0.0));
            let lit = self.down.as_ref() == Some(&does) || self.mouse.is_some_and(|m| seen.has(m));
            if on || lit {
                s.ops.push(Op::Fill { r, round: 8.0, color: 0xff303030 });
            }
            let line = format!("{} · {} · {}", j.title, j.does, span(now - j.since));
            let place = rect(24.0, r.y + 8.0, size.0 - 48.0, 20.0);
            s.ops.push(text(place, line, Type::Body, 0xffededed, false));
            let name = format!("{}, {}", j.title, j.does);
            s.spots.push(Spot { r: seen, does, role: Role::Row, name, on, off: false });
        }
        s.ops.push(Op::Unclip);
        if let Some(spot) = s.spots.iter().find(|s| Some(&s.does) == self.focus.as_ref()) {
            let r = rect(spot.r.x + 1.0, spot.r.y + 1.0, spot.r.w - 2.0, spot.r.h - 2.0);
            s.ops.push(Op::Ring { r, round: 7.0, color: 0xffededed });
        }
        s
    }
    pub fn press(&mut self, hit: &Hit, _: i64) -> Option<Act> {
        match hit {
            Hit::Job(id) => {
                self.open = Some(*id);
                Some(Act::Open(self.open))
            }
            Hit::Pause => Some(Act::Pause(!self.data.paused)),
        }
    }
    pub fn down(&mut self, hit: Option<&Hit>, _: i64) {
        self.down = hit.cloned();
    }
    pub fn key(&mut self, key: Key, _: i64) -> Option<Act> {
        (key == Key::Escape && self.open.take().is_some()).then_some(Act::Open(None))
    }
    pub fn focus(&mut self, hit: Option<Hit>) {
        self.focus = hit;
    }
    pub fn focused(&self) -> Option<&Hit> {
        self.focus.as_ref()
    }
    pub fn mouse(&mut self, at: Option<(f32, f32)>, _: i64) {
        self.mouse = at;
    }
    pub fn wheel(&mut self, _: (f32, f32), by: f32, _: i64) {
        self.at = (self.at + by).clamp(0.0, self.reach);
    }
    pub fn scroll(&mut self, _: usize, to: f32, _: i64) {
        self.at = to;
    }
    pub fn said(&mut self, _: Act, done: Result<(), String>, _: i64) {
        self.said = done.err().unwrap_or_default();
    }
    pub fn kept(&self) -> String {
        String::new()
    }
    pub fn keep(&mut self, _: &str) {}
    pub fn page(&mut self, name: &str, _: i64) {
        if name == "job" {
            self.open = self.data.running.first().map(|j| j.id);
        }
    }
}
