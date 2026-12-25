//! What the parts of the window agree on: what can be drawn, and what can be clicked, focused and read aloud.
//! view.rs and town.rs make a `Scene` of it, win.rs draws it. All in points (96 to an inch), plain Rust.
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn has(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// What something covers that is seen from a corner: from and to along x, along y, and across the two slanting ways of
/// the ground, y - x / 2 and y + x / 2. Two lie over each other only if they do so in all four.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body(pub [f32; 8]);
impl Body {
    pub fn has(&self, (x, y): (f32, f32)) -> bool {
        let at = [x, y, y - x / 2.0, y + x / 2.0];
        (0..4).all(|i| at[i] >= self.0[2 * i] && at[i] < self.0[2 * i + 1])
    }
}

/// Size over line height, as in swarm/design.md.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Type {
    /// 12 / 16
    Cap,
    CapBold,
    /// 14 / 20
    Body,
    Bold,
    /// 24 / 32
    Big,
    /// 12 / 16, Cascadia Mono, else Consolas: errors and printed text.
    Mono,
}

/// Colours are 0xAARRGGBB.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Fill { r: Rect, round: f32, color: u32 },
    /// 2 wide, for the focus.
    Ring { r: Rect, round: f32, color: u32 },
    /// One line cut with "…", or with `wrap` as many as `r` has room for. `copy`: the mouse can select it.
    Text { r: Rect, text: String, font: Type, right: bool, wrap: bool, color: u32, copy: bool },
    /// A line through these points. `dash`: so long and as long a gap, 0 for none.
    Line { points: Vec<(f32, f32)>, wide: f32, dash: f32, color: u32 },
    /// A filled shape.
    Shape { points: Vec<(f32, f32)>, color: u32 },
    Circle { at: (f32, f32), radius: f32, color: u32 },
    /// Fills its place, cut at the edges; `none` while it comes and when it cannot be read. `at`: when it was made, so that a new one with the same name is read again.
    Picture { r: Rect, round: f32, path: PathBuf, at: i64, none: u32 },
    /// app/fox.png
    Fox(Rect),
    Clip(Rect),
    Unclip,
    /// All up to `Unfade` this strong (0 to 1) and moved by so much.
    Fade { alpha: f32, dx: f32, dy: f32 },
    Unfade,
}

/// How long a text is, asked of whoever draws it.
pub trait Measure {
    fn wide(&self, text: &str, font: Type) -> f32;
    /// How high it gets in lines `w` wide.
    fn high(&self, text: &str, font: Type, w: f32) -> f32;
}

/// What a screen reader calls it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Role {
    #[default]
    Button,
    Tab,
    Row,
    /// Only read, never pressed: a heading, a line of facts.
    Text,
}

/// One place of the window: Tab goes through them in this order, except `Role::Text`.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot<H> {
    pub r: Rect,
    /// What a click has to hit when it is not all of `r`.
    pub shape: Vec<Body>,
    pub does: H,
    pub role: Role,
    /// What a screen reader says.
    pub name: String,
    pub on: bool,
    pub off: bool,
}
impl<H> Spot<H> {
    pub fn has(&self, at: (f32, f32)) -> bool {
        self.r.has(at) && (self.shape.is_empty() || self.shape.iter().any(|b| b.has(at)))
    }
}
