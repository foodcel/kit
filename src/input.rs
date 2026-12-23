//! The parts of a job that act like a player: `click`, `hover`, `type`, `key`. `play.rs` asks for their code and plants it among the
//! client parts; `input.luau` holds what it calls, and `onscreen` and `measure`.
//!
//! The one idea: there is no trip. The player's own script finds the button, clicks it and sees what has changed, in about 8 frames;
//! Studio's tools for mouse and keyboard need a trip to look, 0.57 s to act and a trip to see.

use crate::job::{Kind, Part, Target};
use crate::play::quoted;

/// The Luau of such a part. `None`: it is not one of these.
pub fn code(part: &Part) -> Option<String> {
    let call = match &part.kind {
        Kind::Key { key, hold } => format!("key({}, {})", quoted(key), hold.as_secs_f64()),
        Kind::Type { text } => format!("type({})", quoted(text)),
        Kind::Click { target, hover } => {
            let (how, what) = match target {
                Target::Words(w) => ("words", w),
                Target::Path(p) => ("path", p),
            };
            format!("click(\"{how}\", {}, {hover}, {})", quoted(what), part.max.as_secs_f64())
        }
        _ => return None,
    };
    Some(format!("return KIT.INPUT.{call}"))
}
