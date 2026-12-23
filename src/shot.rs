//! `--@ shot`: aims, waits until the picture is drawn, takes it, and says what is on it. `play.rs` calls `take`, on the job's own thread.
//!
//! The one idea: `shot.luau` only looks around and answers where the camera should stand. Studio's own `screen_capture` puts it
//! there for one picture and gives the game's camera back by itself, so nothing of ours can stay behind in the game.

use crate::paint::Canvas;
use crate::picture;
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, Instant};

/// One call to Studio's link: tool, arguments, its `result`.
type Ask<'a> = &'a dyn Fn(&str, Value) -> Result<Value, String>;

/// Under this mean brightness a picture is as good as black: not drawn yet, or the game fades in (F109, F231).
const DARK: u32 = 4;
/// Two pictures are alike when their dots differ less than this in the mean.
const ALIKE: f32 = 1.0;

/// One picture into the file `to`; gives the line for the answer.
/// `light` and a phone's screen will need a Studio with a window; the same call works there.
pub fn take(ask: Ask, game: bool, of: &[String], to: &Path) -> Result<String, String> {
    let end = Instant::now() + Duration::from_secs(3);
    let (plan, mut full) = look(ask, game, of, to)?;
    let mut dots = picture::dots(&full)?;
    // The first one of a place or a game can be black or half drawn. Later ones are right at once.
    while plan["first"] == true && Instant::now() < end {
        full = look(ask, game, of, to)?.1;
        let before = std::mem::replace(&mut dots, picture::dots(&full)?);
        if picture::apart(&before, &dots) < ALIKE && picture::bright(&dots) >= DARK {
            break;
        }
    }
    let piece = plan["piece"].as_array().map(|p| {
        let share = |n: usize, of: i32| (p[n].as_f64().unwrap_or(0.0) * of as f64).round() as i32;
        let (w, h) = (full.wide, full.high);
        [
            share(0, w),
            share(1, h),
            share(2, w).max(1),
            share(3, h).max(1),
        ]
    });
    let out = picture::cut(&full, piece)?;
    out.save(to)?;
    let mut said = format!("{}: {} x {}", to.display(), out.wide, out.high);
    for more in plan["say"].as_array().into_iter().flatten() {
        said += &format!("; {}", more.as_str().unwrap_or_default());
    }
    let bright = picture::bright(&picture::dots(&out)?);
    if bright < DARK {
        said += &format!("; nearly black (brightness {bright} of 255)");
    }
    Ok(said)
}

/// Aims and takes one, whether it is drawn or not. Aims anew each time, because things in a game move.
fn look(ask: Ask, game: bool, of: &[String], to: &Path) -> Result<(Value, Canvas), String> {
    let world = if game { "Client" } else { "Edit" };
    let plan = aim(ask, world, of)?;
    if let Some(wrong) = plan["error"].as_str() {
        // The server knows the whole place, a player only what lies near him (StreamingEnabled).
        let there = game && aim(ask, "Server", of).is_ok_and(|p| p["error"].is_null());
        let more = " The server has it: this player has not loaded it yet. Move him nearer first.";
        return Err(format!("{wrong}{}", if there { more } else { "" }));
    }
    let mut args = json!({ "datamodel_type": world, "capture_id": "kit" });
    if plan["from"].is_array() {
        args["camera_position"] = plan["from"].clone();
        args["look_at_position"] = plan["to"].clone();
    }
    let answer = ask("screen_capture", args)?;
    let parts = answer["content"].as_array().into_iter().flatten();
    let sent = parts.filter_map(|c| c["data"].as_str()).next();
    let sent = sent.ok_or_else(|| format!("Studio sent no picture: {answer}"))?;
    Ok((plan, picture::open(sent, to)?))
}

fn aim(ask: Ask, world: &str, of: &[String]) -> Result<Value, String> {
    // JSON writes a text the way Luau reads it, but for control signs, and no name holds those.
    let code = format!(
        "local OF = {{{}}}\n{}",
        json!(of).to_string().trim_matches(['[', ']']),
        include_str!("shot.luau")
    );
    let answer = ask(
        "execute_luau",
        json!({ "datamodel_type": world, "code": code }),
    )?;
    let text = answer["content"][0]["text"].as_str().unwrap_or_default();
    let why = || {
        format!(
            "The camera could not be aimed: {}",
            text.chars().take(300).collect::<String>()
        )
    };
    serde_json::from_str(text).map_err(|_| why())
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
            lines
                .borrow_mut()
                .next()
                .map(|l| serde_json::from_str::<Value>(&l.unwrap()).unwrap())
        };
        let say = |v: Value| {
            println!("\n@{v}");
            std::io::stdout().flush().unwrap();
        };
        let ask = |tool: &str, args: Value| {
            say(json!({ "tool": tool, "args": args }));
            let answer = next().unwrap();
            match answer["isError"] == true || answer["content"].is_null() {
                true => Err(answer.to_string()),
                false => Ok(answer),
            }
        };
        while let Some(wish) = next() {
            let of: Vec<String> = serde_json::from_value(wish["of"].clone()).unwrap();
            let start = Instant::now();
            let got = take(
                &ask,
                wish["game"] == true,
                &of,
                Path::new(wish["to"].as_str().unwrap()),
            );
            say(json!({ "ms": start.elapsed().as_millis() as u64, "said": format!("{got:?}") }));
        }
    }
}
