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
        // The player's frames, not the server's
        Kind::Wait { time } if part.measure => {
            return Some(format!("task.wait({})", time.as_secs_f64()));
        }
        _ => return None,
    };
    Some(format!("return KIT.INPUT.{call}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when words could end the text they stand in, and when a part that needs no player is taken for one of these.
    #[test]
    fn each_part_calls_its_own() {
        let job = r#"--@ click Say "hi" \n now
--@ hover PlayerGui.Shop.Buy max=9s
--@ type a "b"
--@ key W 2s
--@ wait 3s measure
--@ wait 3s
--@ client
return 1"#;
        let parts = &crate::job::read(job).unwrap()[0].parts;
        let calls: Vec<_> = parts.iter().map(|p| code(p).unwrap_or_default()).collect();
        let right = [
            r#"return KIT.INPUT.click("words", "Say \"hi\" \\n now", false, 30)"#,
            r#"return KIT.INPUT.click("path", "PlayerGui.Shop.Buy", true, 9)"#,
            r#"return KIT.INPUT.type("a \"b\"")"#,
            r#"return KIT.INPUT.key("W", 2)"#,
            "task.wait(3)",
            "",
            "",
        ];
        assert_eq!(calls, right);
    }
}
