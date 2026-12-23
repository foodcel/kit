//! `--@ shot`: aims, waits until the picture is drawn, takes it, and says what is on it. `play.rs` calls `take`, on the job's own thread.
//!
//! The one idea: `shot.luau` only looks around and answers where the camera should stand. Studio's own `screen_capture` puts it
//! there for one picture and gives the game's camera back by itself, so nothing of ours can stay behind in the game.

use crate::picture;
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, Instant};

/// One picture into the file `to`; gives the line for the answer. `ask` is one call to Studio's link: tool, arguments, its `result`.
/// `light` and a phone's screen will need a Studio with a window; the same call works there.
pub fn take(
    ask: &dyn Fn(&str, Value) -> Result<Value, String>,
    game: bool,
    of: &[String],
    to: &Path,
) -> Result<String, String> {
    let world = if game { "Client" } else { "Edit" };
    let plan = aim(ask, world, of)?;
    if let Some(wrong) = plan["error"].as_str() {
        // The server knows the whole place, a player only what lies near him (StreamingEnabled).
        let there = game && aim(ask, "Server", of).is_ok_and(|p| p["error"].is_null());
        return Err(match there {
            true => format!(
                "{wrong} On the server it does exist: this player has not loaded it yet. Move him nearer first."
            ),
            false => wrong.into(),
        });
    }
    let mut args = json!({ "datamodel_type": world, "capture_id": "kit" });
    if plan["from"].is_array() {
        args["camera_position"] = plan["from"].clone();
        args["look_at_position"] = plan["to"].clone();
    }
    let end = Instant::now() + Duration::from_secs(3);
    let mut before: Option<Vec<u8>> = None;
    let (full, dots) = loop {
        let answer = ask("screen_capture", args.clone())?;
        let sent = answer["content"]
            .as_array()
            .into_iter()
            .flatten()
            .find_map(|c| c["data"].as_str());
        let full = picture::open(
            sent.ok_or_else(|| format!("Studio sent no picture: {answer}"))?,
            to,
        )?;
        let dots = picture::dots(&full)?;
        let alike = before.is_some_and(|b| picture::apart(&b, &dots) < ALIKE);
        let done = plan["first"] == false || alike && picture::bright(&dots) >= DARK;
        if done || Instant::now() > end {
            break (full, dots);
        }
        before = Some(dots);
    };
    let piece = plan["piece"].as_array().map(|p| {
        let share = |n: usize, of: i32| (p[n].as_f64().unwrap_or(0.0) * of as f64).round() as i32;
        [
            share(0, full.wide),
            share(1, full.high),
            share(2, full.wide).max(1),
            share(3, full.high).max(1),
        ]
    });
    let out = picture::cut(&full, piece)?;
    out.save(to)?;
    let mut said = vec![format!("{} x {}", out.wide, out.high)];
    said.extend(
        plan["say"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| s.as_str().map(String::from)),
    );
    let bright = picture::bright(&dots);
    if bright < DARK {
        said.push(format!("nearly black (brightness {bright} of 255)"));
    }
    Ok(format!("{}: {}", to.display(), said.join("; ")))
}

/// Under this mean brightness a picture is as good as black: not drawn yet, or the game fades in (F109, F231).
const DARK: u32 = 4;
/// Two pictures are alike when their dots differ less than this in the mean.
const ALIKE: f32 = 1.0;

fn aim(
    ask: &dyn Fn(&str, Value) -> Result<Value, String>,
    world: &str,
    of: &[String],
) -> Result<Value, String> {
    let names: Vec<_> = of.iter().map(|o| json!(o).to_string()).collect(); // shortcut: JSON's \uXXXX is not Luau's; serde writes letters as they are, only control signs differ
    let code = format!(
        "local OF = {{{}}}\n{}",
        names.join(","),
        include_str!("shot.luau")
    );
    let answer = ask(
        "execute_luau",
        json!({ "datamodel_type": world, "code": code }),
    )?;
    let text = answer["content"][0]["text"].as_str().unwrap_or_default();
    serde_json::from_str(text).map_err(|_| {
        format!(
            "The camera could not be aimed: {}",
            text.chars().take(300).collect::<String>()
        )
    })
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
