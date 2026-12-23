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
    let ask = |tool: &str, args, wait| match wait {
        true => studio.tool(tool, args),
        false => studio.send(tool, args).map(|_| Value::Null),
    };
    shoot(&ask, game, of, raw, to)
}

fn shoot(ask: Ask, game: bool, of: &[String], raw: &Path, to: &Path) -> Result<String, String> {
    let (mut plan, mut sent) = look(ask, game, of)?;
    let drawn = Instant::now(); // the first one alone takes 1.0 to 1.8 s in Edit, 1.4 to 2.8 in a small game: the renderer starts (F230)
    let file = |plan: &Value, sent: &[u8]| {
        std::fs::write(raw, sent).map_err(|e| format!("{}: {e}", raw.display()))?;
        let made = win::picture(raw, serde_json::from_value(plan["piece"].clone()).ok(), WIDE, to);
        let _ = std::fs::remove_file(raw);
        made
    };
    let (mut wide, mut high, mut bright) = file(&plan, &sent)?;
    // The first one of a place or a game can be black or half drawn; later ones are right at once. Two are alike when their files are
    // nearly as long: a clock or a menu that moves may differ. 1 s once there is something to see, 3 while there is nothing.
    let mut done = plan["first"] != true;
    while !done && drawn.elapsed() < Duration::from_secs(if bright < DARK { 3 } else { 1 }) {
        let long = sent.len();
        (plan, sent) = look(ask, game, of)?;
        (wide, high, bright) = file(&plan, &sent)?;
        done = bright >= DARK && sent.len().abs_diff(long) < long / 50;
    }
    let mut said = format!("{wide} x {high}");
    for more in plan["say"].as_array().into_iter().flatten() {
        said += &format!("; {}", more.as_str().unwrap_or_default());
    }
    if bright < DARK {
        said += &format!("; nearly black (brightness {bright} of 255)");
    }
    Ok(said)
}

/// Aims and takes one, whether it is drawn or not. Aims anew each time, because things in a game move.
fn look(ask: Ask, game: bool, of: &[String]) -> Result<(Value, Vec<u8>), String> {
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
    ask("execute_luau", json!({ "datamodel_type": world, "code": BACK }), false)?;
    let answer = answer?;
    let parts = answer["content"].as_array().into_iter().flatten();
    let sent = parts.filter_map(|c| c["data"].as_str()).next();
    let sent = sent.ok_or_else(|| format!("Studio sent no picture: {answer}"))?;
    Ok((plan, bytes(sent)?))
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
    let why =
        || format!("The camera could not be aimed: {}", text.chars().take(300).collect::<String>());
    serde_json::from_str(text).map_err(|_| why())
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
            _ => {
                return Err(format!(
                    "Studio's picture is not base64 at the letter {:?}",
                    c as char
                ));
            }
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
    use std::io::{BufRead, Write};

    /// Not a test but the way to try all this on a real Studio: `lab/shot/shots.py` runs it, sends wishes and passes each call on to its Studio.
    #[test]
    #[ignore = "needs lab/shot/shots.py"]
    fn lab() {
        let lines = std::cell::RefCell::new(std::io::stdin().lock().lines());
        let next = || {
            lines.borrow_mut().next().map(|l| serde_json::from_str::<Value>(&l.unwrap()).unwrap())
        };
        let say = |v: Value| {
            println!("\n@{v}");
            std::io::stdout().flush().unwrap();
        };
        let ask = |tool: &str, args: Value, wait: bool| {
            say(json!({ "tool": tool, "args": args, "wait": wait }));
            if !wait {
                return Ok(Value::Null);
            }
            let answer = next().unwrap();
            match answer["isError"] == true || answer["content"].is_null() {
                true => Err(answer.to_string()),
                false => Ok(answer),
            }
        };
        while let Some(wish) = next() {
            let of: Vec<String> = serde_json::from_value(wish["of"].clone()).unwrap();
            let start = Instant::now();
            let to = Path::new(wish["to"].as_str().unwrap());
            let got = shoot(&ask, wish["game"] == true, &of, &to.with_extension("raw"), to);
            say(json!({ "ms": start.elapsed().as_millis() as u64, "said": format!("{got:?}") }));
        }
    }

    #[test]
    fn base64_of_every_kind() {
        for sent in ["+/+/AA==", "-_-_AA", "-_-_\nAA="] {
            assert_eq!(bytes(sent).unwrap(), [0xfb, 0xff, 0xbf, 0]);
        }
        assert!(bytes("Error: no view").is_err());
    }

    /// Turns red when a piece is cut from the wrong place or shrunk, or when the whole is not. The picture is a BMP made by hand: black,
    /// one white field of 200 x 100 at 700, 300.
    #[cfg(windows)]
    #[test]
    fn a_piece_keeps_its_size_and_the_whole_is_shrunk() {
        let dir = std::env::temp_dir().join(format!("kit-shot-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (w, h) = (1920usize, 1080usize);
        let mut bmp = vec![0u8; 54 + w * h * 3];
        bmp[..2].copy_from_slice(b"BM");
        for (at, n) in [(2, bmp.len()), (10, 54), (14, 40), (18, w), (22, h), (26, 24 << 16 | 1)] {
            bmp[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
        }
        for y in 300..400 {
            let row = 54 + (h - 1 - y) * w * 3; // a BMP begins with its last row
            bmp[row + 700 * 3..row + 900 * 3].fill(255);
        }
        let (all, piece, white) =
            (dir.join("all.bmp"), dir.join("piece.jpg"), dir.join("white.png"));
        std::fs::write(&all, bmp).unwrap();
        let of = |x: f64, y: f64| Some([x / 1920.0, y / 1080.0, 200.0 / 1920.0, 100.0 / 1080.0]);
        assert_eq!(win::picture(&all, of(700.0, 300.0), WIDE, &white), Ok((200, 100, 255)));
        assert_eq!(
            win::picture(&all, None, WIDE, &piece).map(|p| (p.0, p.1, p.2 < DARK)),
            Ok((1280, 720, true))
        );
        assert!(std::fs::read(&piece).unwrap().starts_with(&[0xff, 0xd8]));
        // One colour all over packs to almost nothing; one row or column of black in it would not.
        let one = std::fs::read(&white).unwrap();
        assert!(one.starts_with(b"\x89PNG"));
        assert_eq!(
            win::picture(&all, of(701.0, 300.0), WIDE, &white).map(|p| (p.0, p.1)),
            Ok((200, 100))
        );
        assert!(std::fs::read(&white).unwrap().len() > one.len());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Studio's picture is 8 x 2, black on the left and white on the right; the menu stands left at the first try and right at the second.
    /// Turns red when the second picture is cut where the menu was before, or when a file of the agent beside the picture is lost.
    #[cfg(windows)]
    #[test]
    fn a_menu_that_moves_and_a_file_of_the_agent() {
        const SENT: &str = "Qk1mAAAAAAAAADYAAAAoAAAACAAAAAIAAAABABgAAAAAADAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA////////////////AAAAAAAAAAAAAAAA////////////////";
        let dir = std::env::temp_dir().join(format!("kit-shot-moves-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Town.raw"), "mine").unwrap();
        let tries = std::cell::Cell::new(0);
        let ask = |tool: &str, _: Value, wait: bool| {
            let plan = json!({ "first": tries.get() == 0, "piece": [tries.get() as f64 / 2.0, 0.0, 0.5, 1.0], "say": [] });
            Ok(match tool {
                "screen_capture" => {
                    tries.set(1);
                    json!({ "content": [{ "data": SENT }] })
                }
                _ if wait => json!({ "content": [{ "text": plan.to_string() }] }),
                _ => Value::Null,
            })
        };
        let said = shoot(&ask, true, &[], &dir.join("sent"), &dir.join("Town.png"));
        let raw = std::fs::read_to_string(dir.join("Town.raw"));
        assert_eq!((said.as_deref(), raw.ok().as_deref()), (Ok("4 x 2"), Some("mine")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
