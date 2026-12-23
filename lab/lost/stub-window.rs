//! The stand-in for src/window.rs: a stand-in Studio that comes with its place. `size=1x1` is a screen that does not exist.
use crate::folder::Home;
use crate::job::{Kind, Part};
use crate::studio::Studio;
use std::path::Path;

pub fn start(home: &Home, from: &Path, parts: &[Part]) -> Result<Studio, String> {
    let small = |p: &Part| matches!(p.kind, Kind::Game { size: Some((1, 1)), .. });
    if parts.iter().any(small) {
        return Err("no screen of 1x1".into());
    }
    let mut studio = Studio::start(home)?;
    studio.open(from).map(|()| studio)
}
pub fn game(parts: &[Part]) -> (u8, Option<(u32, u32)>) {
    let of = |p: &Part| if let Kind::Game { players, size, .. } = p.kind { Some((players, size)) } else { None };
    parts.iter().find_map(of).unwrap_or((1, None))
}
