//! `--@ shot`: aims, waits until the picture is drawn, takes it, and says what is on it. `play.rs` calls `take`, on the job's own thread.
//!
//! The one idea: `shot.luau` looks around, aims, and holds the camera; Studio takes its picture; one more trip, for which nobody
//! waits, gives the game's camera and menus back.

use crate::studio::Studio;
use crate::win;
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, Instant};

/// One call to Studio's link: tool, arguments, whether we wait for it; its `result`.
type Ask<'a> = &'a dyn Fn(&str, Value, bool) -> Result<Value, String>;

/// Nobody waits for it (0.08 s): what comes next to this Studio comes after it.
const BACK: &str = "if _G.kit_back then _G.kit_back() end";

/// A model pays for pixels, not for bytes, and at this width text of 12 points can still be read (F108). A piece cut out keeps its size.
const WIDE: f64 = 1280.0;

/// Under this mean brightness there is nothing to see: not drawn yet, or the game fades in (F109, F231).
const DARK: u32 = 4;

/// One picture into the file `to`; gives the line for the answer. `raw`: a file of the job's own, where Studio's picture lies until it is cut.
/// `light` and a phone's screen will need a Studio with a window; the same call works there.
pub fn take(
    studio: &Studio,
    game: bool,
    of: &[String],
    raw: &Path,
    to: &Path,
) -> Result<String, String> {
    let ask = |tool: &str, args, wait| {
        if wait { studio.tool(tool, args) } else { studio.send(tool, args).map(|_| Value::Null) }
    };
    shoot(&ask, game, of, raw, to)
}

fn shoot(ask: Ask, game: bool, of: &[String], raw: &Path, to: &Path) -> Result<String, String> {
    let (mut began, mut long) = (None, 0);
    loop {
        let (plan, sent, still) = look(ask, game, of)?;
        // The first one of a place or a game takes 1.0 to 2.8 s, the renderer starts (F230), and can be black or half drawn; later ones are
        // right at once. So the first is taken anew until two files are nearly as long, because a clock or a menu that moves may differ:
        // for 1 s once there is something to see, 3 while there is nothing. The same when a menu moved while Studio took it.
        let again = began.is_some() || plan["first"] == true || !still;
        let since = began.get_or_insert_with(Instant::now).elapsed();
        std::fs::write(raw, &sent).map_err(|e| format!("{}: {e}", raw.display()))?;
        let made = win::picture(raw, serde_json::from_value(plan["piece"].clone()).ok(), WIDE, to);
        let _ = std::fs::remove_file(raw);
        let (wide, high, bright) = made?;
        let dark = bright < DARK;
        let alike = still && !dark && sent.len().abs_diff(long) < long / 50;
        if !again || alike || since > Duration::from_secs(if dark { 3 } else { 1 }) {
            let mut said = format!("{wide} x {high}{}", plan["say"].as_str().unwrap_or_default());
            if dark {
                said += &format!("; nearly black (brightness {bright} of 255)");
            }
            if !still {
                said += "; it moves, so this may be cut beside it";
            }
            return Ok(said);
        }
        long = sent.len();
    }
}

/// Aims and takes one, whether it is drawn or not. Aims anew each time, because things in a game move. `true`: a piece of the screen still
/// stands where it was cut (the first picture alone takes a second or two).
fn look(ask: Ask, game: bool, of: &[String]) -> Result<(Value, Vec<u8>, bool), String> {
    let world = if game { "Client" } else { "Edit" };
    let plan = aim(ask, world, of)?;
    if let Some(wrong) = plan["error"].as_str() {
        // The server knows the whole place, a player only what lies near him (StreamingEnabled).
        let there = game && aim(ask, "Server", of).is_ok_and(|p| p["error"].is_null());
        let more = " The server has it: this player has not loaded it yet. Move him nearer first.";
        return Err(format!("{wrong}{}", if there { more } else { "" }));
    }
    let answer =
        ask("screen_capture", json!({ "datamodel_type": world, "capture_id": "kit" }), true);
    let mut still = true;
    if plan["piece"].is_null() {
        ask("execute_luau", json!({ "datamodel_type": world, "code": BACK }), false)?;
    } else {
        still = aim(ask, world, of)?["piece"] == plan["piece"];
    }
    let answer = answer?;
    let parts = answer["content"].as_array().into_iter().flatten();
    let sent = parts.filter_map(|c| c["data"].as_str()).next();
    let sent = sent.ok_or_else(|| format!("Studio sent no picture: {answer}"))?;
    Ok((plan, bytes(sent)?, still))
}

fn aim(ask: Ask, world: &str, of: &[String]) -> Result<Value, String> {
    // JSON writes a text the way Luau reads it, but for control signs, and no name holds those.
    let code = format!(
        "local OF = {{{}}}\n{}",
        json!(of).to_string().trim_matches(['[', ']']),
        include_str!("shot.luau")
    );
    let answer = ask("execute_luau", json!({ "datamodel_type": world, "code": code }), true)?;
    let text = answer["content"][0]["text"].as_str().unwrap_or_default();
    serde_json::from_str(text).map_err(|_| format!("The camera could not be aimed: {text:.300}"))
}

/// base64 as Studio sends it: also the URL kind, with or without `=` (F54).
fn bytes(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3 + 3);
    let (mut held, mut bits) = (0u32, 0);
    for c in text.bytes().filter(|c| !b"=\r\n".contains(c)) {
        let six = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return Err(format!("Studio's picture is not base64 at {:?}", c as char)),
        };
        held = held << 6 | six as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_of_every_kind() {
        for sent in ["+/+/AA==", "-_-_AA", "-_-_\nAA="] {
            assert_eq!(bytes(sent).unwrap(), [0xfb, 0xff, 0xbf, 0]);
        }
        assert!(bytes("Error: no view").is_err());
    }

    /// Studio's picture is 8 x 2, black on the left and white on the right; the menu fills it, and shrinks to the right half
    /// while the second one is taken. Red when the first or the second is kept, when a file is cut by an older rectangle, when a piece is shrunk or the whole is not, when a name in .png does not
    /// give a PNG, or when a file of the agent beside the picture is lost.
    #[cfg(windows)]
    #[test]
    fn a_menu_that_moves_the_whole_and_a_file_of_the_agent() {
        const SENT: &str = "Qk1mAAAAAAAAADYAAAAoAAAACAAAAAIAAAABABgAAAAAADAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA////////////////AAAAAAAAAAAAAAAA////////////////";
        let dir = std::env::temp_dir().join(format!("kit-shot-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let [mine, sent, png, jpg] =
            ["Town.raw", "sent", "Town.png", "Town.jpg"].map(|f| dir.join(f));
        std::fs::write(&mine, "mine").unwrap();
        let tries = std::cell::Cell::new(0);
        let ask = |tool: &str, _: Value, wait: bool| {
            let left = if tries.get() < 2 { 0.0 } else { 0.5 };
            let plan = json!({ "first": tries.get() == 0, "piece": [left, 0.0, 1.0 - left, 1.0], "say": "; so" });
            Ok(match tool {
                "screen_capture" => {
                    tries.set(tries.get() + 1);
                    json!({ "content": [{ "data": SENT }] })
                }
                _ if wait => json!({ "content": [{ "text": plan.to_string() }] }),
                _ => Value::Null,
            })
        };
        assert_eq!(shoot(&ask, true, &[], &sent, &png).as_deref(), Ok("4 x 2; so"));
        assert_eq!(std::fs::read(&mine).unwrap(), b"mine");
        assert!(std::fs::read(&png).unwrap().starts_with(b"\x89PNG"));

        std::fs::write(&sent, bytes(SENT).unwrap()).unwrap();
        assert_eq!(win::picture(&sent, Some([0.5, 0.0, 0.5, 1.0]), 2.0, &png), Ok((4, 2, 255)));
        assert_eq!(win::picture(&sent, None, 4.0, &jpg).map(|p| (p.0, p.1)), Ok((4, 1)));
        assert!(std::fs::read(&jpg).unwrap().starts_with(&[0xff, 0xd8]));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
