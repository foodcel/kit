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
