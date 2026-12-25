//! `--@ shot`: aims, waits until the picture is drawn, takes it, and says what is on it. `play.rs` calls `take`, on the job's own thread.
//!
//! The one idea: `shot.luau` looks around, aims, and holds the camera; Studio takes its picture; one more trip gives the
//! game's camera and menus back, before the next part of the job or its saved file could meet them so.

use crate::link::SILENT;
use crate::win;
use rbx_dom_weak::types::BinaryString;
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, Instant};

/// One call to Studio's link: tool and arguments; its `result`.
type Ask<'a> = &'a dyn Fn(&str, Value) -> Result<Value, String>;

/// It takes 0.08 s.
const BACK: &str = "if _G.kit_back then _G.kit_back() end";

/// A model pays for pixels, not for bytes, and at this width text of 12 points can still be read (F108). A piece cut out keeps its size, and
/// so does a picture with a file name of its own: that one is for others, a thumbnail say. Studio's are 1920 x 1080 (F230).
pub const WIDE: f64 = 1280.0;

/// Studio waits up to 10 s for what is still loading, then it draws what is there (F337). One more would wait as long again.
const LOADING: Duration = Duration::from_millis(if cfg!(test) { 500 } else { 9000 });

/// Under this mean brightness there is nothing to see: not drawn yet, or the game fades in (F109, F231).
const DARK: u32 = 4;
/// Said once, by the first of them.
const FILM: &str =
    "; out of a film, Studio's own picture was not ready in time: Roblox's own menu is not on it";

/// How the folder with our twins of meshes is called: only an error over one of them says this word.
pub const LENT: &str = "kit_lent";

/// One picture into the file `to`, not wider than `most`; gives the line for the answer. `raw`: a file of the job's own, where Studio's
/// picture lies until it is cut. `lent`: gets the images that surfaces in view have lent, what Studio says of those is ours.
pub fn take(
    ask: Ask,
    game: bool,
    of: &[String],
    raw: &Path,
    most: f64,
    to: &Path,
    lent: &mut Vec<String>,
) -> Result<String, String> {
    let (mut began, mut long, mut lost) = (None, 0, 0);
    loop {
        let (plan, sent, still, took) = look(ask, game, of)?;
        let film = plan["film"].as_u64(); // so many files were still on their way
        let urls = plan["lent"].as_array().into_iter().flatten();
        lent.extend(urls.filter_map(|u| u.as_str()).map(String::from));
        lost += plan["lost"].as_u64().unwrap_or(0); // each is asked for once in a place or a game
        let loading = film.is_none() && took > LOADING;
        // The first one of a place or a game takes 1.0 to 2.8 s, the renderer starts (F230), and can be black or half drawn; later ones are
        // right at once. So the first is taken anew until two files are nearly as long, because a clock or a menu that moves may differ:
        // for 1 s once there is something to see, 3 while there is nothing. The same when a menu moved while Studio took it.
        let (first, since) = *began.get_or_insert_with(|| (plan["first"] == true, Instant::now()));
        std::fs::write(raw, &sent).map_err(|e| format!("{}: {e}", raw.display()))?;
        let piece = serde_json::from_value(plan["piece"].clone()).ok();
        let made = win::picture(raw, piece, most, 0.0, to);
        let _ = std::fs::remove_file(raw);
        let (wide, high, bright) = made?;
        let dark = bright < DARK;
        let alike = film.is_some() || sent.len().abs_diff(long) < long / 50;
        let drawn = !first || !dark && alike;
        let patience = Duration::from_secs(if first && dark { 3 } else { 1 });
        if still && drawn || loading || since.elapsed() > patience {
            let mut said = format!("{wide} x {high}{}", plan["say"].as_str().unwrap_or_default());
            if dark {
                said += &format!("; nearly black (brightness {bright} of 255)");
            }
            if !still {
                said += "; it moves, so this may be cut beside it";
            }
            if lost > 0 {
                said += &format!("; colour images of surfaces that did not load: {lost}");
            }
            if loading {
                said += "; Studio waited 10 s and was still loading, so things may be missing";
            }
            if plan["new"] == true {
                said += FILM;
            }
            if let Some(left @ 1..) = film {
                said += &format!("; things may be missing, files still on their way: {left}");
            }
            return Ok(said);
        }
        long = sent.len();
    }
}

/// Aims and takes one, whether it is drawn or not. Aims anew each time, because things in a game move. `true`: a piece of the screen still
/// stands where it was cut (the first picture alone takes a second or two). And how long Studio took for the picture.
fn look(ask: Ask, game: bool, of: &[String]) -> Result<(Value, Vec<u8>, bool, Duration), String> {
    let world = if game { "Client" } else { "Edit" };
    let mut plan = aim(ask, world, of, true)?;
    if let Some(wrong) = plan["error"].as_str() {
        // The server knows the whole place, a player only what lies near him (StreamingEnabled).
        let there = game && aim(ask, "Server", of, false).is_ok_and(|p| p["error"].is_null());
        let more = " The server has it: this player has not loaded it yet. Move him nearer first.";
        return Err(format!("{wrong}{}", if there { more } else { "" }));
    }
    let asked = Instant::now();
    let answer = ask("screen_capture", json!({ "datamodel_type": world, "capture_id": "kit" }));
    let took = asked.elapsed();
    let back = json!({ "datamodel_type": world, "code": BACK });
    let back = if plan["held"] == true { ask("execute_luau", back) } else { Ok(Value::Null) };
    // Nobody knows then how the place stands: so begins an error after which `play.rs` ends this try, and nothing is saved.
    back.map_err(|e| format!("{SILENT} that the camera is back: {e}"))?;
    let answer = answer?;
    let sent = if let Some(film) = answer["film"].as_str() {
        (plan["film"], plan["new"]) = (answer["left"].clone(), answer["new"].clone()); // `Studio::snap`
        let sent = std::fs::read(film).map_err(|e| format!("{film}: {e}"));
        let _ = std::fs::remove_file(film);
        sent?
    } else {
        let parts = answer["content"].as_array().into_iter().flatten();
        let sent = parts.filter_map(|c| c["data"].as_str()).next();
        bytes(sent.ok_or_else(|| format!("Studio sent no picture: {answer}"))?)?
    };
    let still = plan["piece"].is_null() || aim(ask, world, of, false)?["piece"] == plan["piece"];
    Ok((plan, sent, still, took))
}

/// `lend`: a picture follows, so surfaces that kit has emptied lend their colour image until `BACK`.
fn aim(ask: Ask, world: &str, of: &[String], lend: bool) -> Result<Value, String> {
    // JSON writes a text the way Luau reads it, but for control signs, and no name holds those.
    let code = format!(
        "local OF, NOTE, LENT = {{{}}}, {}, \"{LENT}\"\n{}",
        json!(of).to_string().trim_matches(['[', ']']),
        if lend { json!(crate::surfaces::NOTE).to_string() } else { "nil".into() },
        concat!(include_str!("input.luau"), include_str!("shot.luau"))
    );
    let answer = ask("execute_luau", json!({ "datamodel_type": world, "code": code }))?;
    let text = answer["content"][0]["text"].as_str().unwrap_or_default();
    serde_json::from_str(text).map_err(|_| format!("The camera could not be aimed: {text:.300}"))
}

/// base64 as Studio sends it: also the URL kind, with or without `=` (F54).
fn bytes(text: &str) -> Result<Vec<u8>, String> {
    let plain = text.replace(['=', '\r', '\n'], "").replace('-', "+").replace('_', "/");
    let bytes = serde_json::from_value::<BinaryString>(plain.into());
    bytes.map(BinaryString::into_vec).map_err(|e| format!("Studio's picture is not base64: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn base64_of_every_kind() {
        for sent in ["+/+/AA==", "-_-_AA", "-_-_\nAA="] {
            assert_eq!(bytes(sent).unwrap(), [0xfb, 0xff, 0xbf, 0]);
        }
        assert!(bytes("Error: no view").is_err());
    }

    /// 8 x 2 dots: white and black, under it black and white.
    const SENT: &str = "Qk1mAAAAAAAAADYAAAAoAAAACAAAAAIAAAABABgAAAAAADAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA////////////////////////////////AAAAAAAAAAAAAAAA";

    /// A Studio with a piece of the screen that fills the picture and stands in its right half after `moves` pictures. Counts looks and pictures.
    fn studio<'a>(
        count: &'a Cell<(usize, usize)>,
        first: bool,
        moves: usize,
        sent: impl Fn(usize) -> Result<String, String> + 'a,
    ) -> impl Fn(&str, Value) -> Result<Value, String> + 'a {
        move |tool, _| {
            let (looks, shots) = count.get();
            if tool == "screen_capture" {
                count.set((looks, shots + 1));
                return Ok(json!({ "content": [{ "data": sent(shots)? }] }));
            }
            count.set((looks + 1, shots));
            let left = if shots < moves { 0.0 } else { 0.5 };
            let plan = json!({ "first": first && shots == 0, "piece": [left, 0.0, 1.0 - left, 1.0], "say": "; so" });
            Ok(json!({ "content": [{ "text": plan.to_string() }] }))
        }
    }

    /// Red when a piece is cut from the wrong place in width or height, or shrunk; when the whole is not; when the name does not choose the
    /// kind of file; when a file of the agent beside the picture is lost.
    #[test]
    fn cut_shrunk_and_beside_a_file_of_the_agent() {
        let dir = std::env::temp_dir().join(format!("kit-shot-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let [mine, sent, png, jpg] =
            ["Town.raw", "sent", "Town.png", "Town.jpg"].map(|f| dir.join(f));
        std::fs::write(&mine, "mine").unwrap();
        let count = Cell::new((0, 0));
        // The first one is taken twice; the piece moves during the second, so there is a third.
        let first = studio(&count, true, 2, |_| Ok(SENT.into()));
        assert_eq!(
            take(&first, true, &[], &sent, WIDE, &png, &mut vec![]).as_deref(),
            Ok("4 x 2; so")
        );
        assert_eq!((count.get().1, std::fs::read(&mine).unwrap()), (3, b"mine".to_vec()));
        assert!(std::fs::read(&png).unwrap().starts_with(b"\x89PNG"));

        // Later ones: one that stands still goes out at once, however long its file is.
        count.set((0, 0));
        let later = studio(&count, false, 1, |n| Ok(SENT.to_string() + &"AAAA".repeat(9 * n)));
        assert_eq!(
            take(&later, true, &[], &sent, 2.0, &png, &mut vec![]).as_deref(),
            Ok("4 x 2; so")
        );
        assert_eq!(count.get().1, 2);

        // One for which Studio has waited as long as it ever does is the answer: the town of 53.5 MB paid 10 s more for the second.
        for (waits, pictures) in [(0, 2), (600, 1)] {
            count.set((0, 0));
            let slow = studio(&count, true, 0, |_| {
                std::thread::sleep(Duration::from_millis(waits));
                Ok(SENT.into())
            });
            let said = take(&slow, true, &[], &sent, WIDE, &png, &mut vec![]).unwrap();
            assert_eq!(
                (count.get().1, said.contains("still loading")),
                (pictures, waits > 0),
                "{waits} ms"
            );
        }

        std::fs::write(&sent, bytes(SENT).unwrap()).unwrap();
        assert_eq!(
            win::picture(&sent, Some([0.5, 0.5, 0.5, 0.5]), 2.0, 0.0, &png),
            Ok((4, 1, 255))
        );
        assert_eq!(win::picture(&sent, Some([0.5, 0.0, 0.5, 0.5]), 2.0, 0.0, &png), Ok((4, 1, 0)));
        assert_eq!(win::picture(&sent, None, 4.0, 0.0, &jpg).map(|p| (p.0, p.1)), Ok((4, 1)));
        assert!(std::fs::read(&jpg).unwrap().starts_with(&[0xff, 0xd8]));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Red when a picture out of a film (`Studio::snap`) is taken twice, is called cut though it is whole, or stays behind; and when nobody
    /// hears that files were missing, or that it shows less than the screen.
    #[test]
    fn a_film_is_right_at_once() {
        let film = std::env::temp_dir().join(format!("kit-film-{}.bmp", std::process::id()));
        let (raw, png) = (film.with_extension("raw"), film.with_extension("png"));
        let missing = "; things may be missing, files still on their way: 3";
        for (left, new, says) in [(0, false, ""), (0, true, FILM), (3, false, missing)] {
            std::fs::write(&film, bytes(SENT).unwrap()).unwrap();
            let count = Cell::new(0);
            let studio = |tool: &str, _: Value| {
                if tool == "screen_capture" {
                    count.set(count.get() + 1);
                    return Ok(json!({ "film": film, "left": left, "new": new }));
                }
                Ok(json!({ "content": [{ "text": "{\"first\":true}" }] }))
            };
            let said = take(&studio, true, &[], &raw, WIDE, &png, &mut vec![]);
            assert_eq!((said, count.get()), (Ok(format!("8 x 2{says}")), 1));
            assert!(!film.exists() && !raw.exists());
        }
        std::fs::remove_file(png).unwrap();
    }

    /// Red when a Studio that is gone is asked once more, which costs a second wait and hides the true error.
    #[test]
    fn a_picture_that_failed_is_the_answer() {
        let count = Cell::new((0, 0));
        let gone = studio(&count, false, 9, |_| Err("Studio is gone".into()));
        let said = take(&gone, true, &[], Path::new("no"), WIDE, Path::new("no"), &mut vec![]);
        assert_eq!((said, count.get()), (Err("Studio is gone".into()), (1, 1)));
    }

    /// Red when the job goes on, to a save perhaps, although the picture's own changes may still stand in the place.
    #[test]
    fn a_camera_that_is_not_back_ends_the_try() {
        let studio = |_: &str, args: Value| match args["code"] == BACK {
            true => Err("Twin is locked".into()),
            false => Ok(json!({ "content": [{ "text": "{\"held\":true}", "data": SENT }] })),
        };
        let said = take(&studio, false, &[], Path::new("no"), WIDE, Path::new("no"), &mut vec![]);
        assert!(said.unwrap_err().starts_with(SILENT));
    }
}
