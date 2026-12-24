//! The stand-in for src/window.rs: a stand-in Studio that comes with its place. `size=1x1` is a screen that does not exist.
use crate::folder::Home;
use crate::job::{Kind, Part};
use crate::studio::Studio;
use std::path::Path;

pub fn start(home: &Home, from: &Path, parts: &[Part]) -> Result<Studio, String> {
    let mut studio = Studio::start(home)?;
    again(&mut studio, from, parts).inspect_err(|_| studio.end()).map(|()| studio)
}
pub fn again(studio: &mut Studio, from: &Path, parts: &[Part]) -> Result<(), String> {
    studio.open(from)?;
    if game(parts).1 == Some((1, 1)) { Err("no screen of 1x1".into()) } else { Ok(()) }
}
pub fn game(parts: &[Part]) -> (u8, Option<(u32, u32)>) {
    let of = |p: &Part| if let Kind::Game { players, size, .. } = p.kind { Some((players, size)) } else { None };
    parts.iter().find_map(of).unwrap_or((1, None))
}
