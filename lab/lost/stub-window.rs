//! The stand-in for src/window.rs: a stand-in Studio that comes with its place. `size=1x1` is a screen that does not exist.
use crate::folder::Home;
use crate::job::{Kind, Part};
use crate::studio::Studio;
use std::path::Path;

pub fn start(home: &Home, from: &Path, parts: &[Part], _needs: f64) -> Result<Studio, String> {
    let mut studio = Studio::start(home)?;
    again(&mut studio, from, parts, 0.0).inspect_err(|_| studio.end()).map(|()| studio)
}
pub fn again(studio: &mut Studio, from: &Path, parts: &[Part], _needs: f64) -> Result<(), String> {
    studio.open(from)?;
    if game(parts).1 == Some((1, 1)) { Err("no screen of 1x1".into()) } else { Ok(()) }
}
pub fn game<'a>(parts: impl IntoIterator<Item = &'a Part>) -> (u8, Option<(u32, u32)>) {
    let of = |p: &Part| if let Kind::Game { players, size, .. } = p.kind { Some((players, size)) } else { None };
    parts.into_iter().find_map(of).unwrap_or((1, None))
}
pub fn needed(parts: &[Part]) -> bool {
    matches!(game(parts), (2.., _) | (_, Some(_)))
}
