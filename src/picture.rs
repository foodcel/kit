//! Studio's answer to one JPEG, and several JPEGs to one sheet. No Studio here. `shot.rs` and `main.rs` call it.
//!
//! The one idea: a model pays for pixels, not for bytes (F108). So a picture is 1,280 wide at most, and a piece cut out keeps its size.

use crate::paint::Canvas;
use std::path::{Path, PathBuf};

pub const WIDE: i32 = 1280;

/// base64 as Studio sends it: also the URL kind, with or without `=` (F54).
pub fn bytes(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3 + 3);
    let (mut held, mut bits) = (0u32, 0);
    for c in text.bytes() {
        let six = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\r' | b'\n' => continue,
            _ => {
                return Err(format!(
                    "Studio sent no picture but: {}",
                    text.chars().take(200).collect::<String>()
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

/// What Studio sent, as a canvas. Through a file beside `to`, because GDI+ reads files: 2 ms for 3 MB.
pub fn open(sent: &str, to: &Path) -> Result<Canvas, String> {
    let raw = to.with_extension("raw");
    std::fs::write(&raw, bytes(sent)?).map_err(|e| format!("{}: {e}", raw.display()))?;
    let copy = Canvas::open(&raw).and_then(|from| {
        let mut own = Canvas::new(from.wide, from.high)?;
        let all = [0, 0, from.wide, from.high];
        own.draw(&from, all, all).map(|()| own)
    });
    let _ = std::fs::remove_file(&raw);
    copy
}

/// A picture as 64 x 36 dots: enough to tell whether two are alike, and how bright one is.
pub fn dots(of: &Canvas) -> Result<Vec<u8>, String> {
    let mut small = Canvas::new(64, 36)?;
    small.draw(of, [0, 0, of.wide, of.high], [0, 0, 64, 36])?;
    small.pixels()
}

/// The mean, 0 to 255.
pub fn bright(dots: &[u8]) -> u32 {
    dots.iter().map(|&d| d as u32).sum::<u32>() / dots.len().max(1) as u32
}

/// How far two pictures are apart: the mean difference of their dots.
pub fn apart(a: &[u8], b: &[u8]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| x.abs_diff(*y) as f32)
        .sum::<f32>()
        / a.len().max(1) as f32
}

/// The piece `[x, y, wide, high]` in its own size, or all of it, 1,280 wide at most.
pub fn cut(from: &Canvas, piece: Option<[i32; 4]>) -> Result<Canvas, String> {
    let ([x, y, w, h], most) =
        piece.map_or(([0, 0, from.wide, from.high], WIDE), |p| (p, i32::MAX));
    let wide = w.min(most);
    let high = (h as i64 * wide as i64 / w as i64) as i32;
    let mut out = Canvas::new(wide, high)?;
    out.draw(from, [x, y, w, h], [0, 0, wide, high])?;
    Ok(out)
}

/// All pictures of a call on one sheet, each over its job's title and its own name. Gives the words for the answer.
pub fn sheet(pictures: &[(String, PathBuf)], to: &Path) -> Result<String, String> {
    const WORDS: i32 = 24;
    let shown = &pictures[..pictures.len().min(12)];
    let across = if shown.len() <= 4 { 2 } else { 3 };
    let (w, h) = (WIDE / across, WIDE / across * 9 / 16);
    let rows = (shown.len() as i32 + across - 1) / across;
    let mut out = Canvas::new(WIDE, rows * (h + WORDS))?;
    for (n, (title, path)) in shown.iter().enumerate() {
        let (x, y) = (n as i32 % across * w, n as i32 / across * (h + WORDS));
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        out.write(
            &format!("{}. {name}: {title}", n + 1),
            x + 4,
            y + h + 1,
            w - 8,
        )?;
        let one = Canvas::open(path)?;
        // Smaller ones stay as they are: made bigger they show nothing more.
        let by = (w as f32 / one.wide as f32)
            .min(h as f32 / one.high as f32)
            .min(1.0);
        let (tw, th) = (
            ((one.wide as f32 * by) as i32).max(1),
            ((one.high as f32 * by) as i32).max(1),
        );
        out.draw(
            &one,
            [0, 0, one.wide, one.high],
            [x + (w - tw) / 2, y + (h - th) / 2, tw, th],
        )?;
    }
    out.save(to)?;
    Ok(match pictures.len() {
        all if all > 12 => format!("{} shows the first 12 of {all} pictures", to.display()),
        all => format!("{} shows all {all} pictures", to.display()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_of_every_kind() {
        for sent in ["+/+/AA==", "-_-_AA", "-_-_\nAA="] {
            assert_eq!(bytes(sent).unwrap(), [0xfb, 0xff, 0xbf, 0]);
        }
        assert!(bytes("Error: no view").unwrap_err().contains("no view"));
    }

    #[cfg(windows)]
    #[test]
    fn a_piece_keeps_its_size_and_place_and_a_sheet_holds_all() {
        let dir = std::env::temp_dir().join(format!("kit-picture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (mut big, mut patch) = (
            Canvas::new(1920, 1080).unwrap(),
            Canvas::new(200, 100).unwrap(),
        );
        patch.write("Buy", 5, 5, 100).unwrap();
        big.draw(&patch, [0, 0, 200, 100], [700, 300, 200, 100])
            .unwrap();
        let piece = cut(&big, Some([700, 300, 200, 100])).unwrap();
        assert_eq!(piece.pixels().unwrap(), patch.pixels().unwrap());
        let all = cut(&big, None).unwrap();
        assert_eq!((all.wide, all.high), (1280, 720));
        let (one, two) = (dir.join("one.jpg"), dir.join("two.png"));
        all.save(&one).unwrap();
        piece.save(&two).unwrap();
        let on: Vec<_> = (0..14)
            .map(|n| {
                (
                    format!("job {n}"),
                    if n % 2 == 0 { one.clone() } else { two.clone() },
                )
            })
            .collect();
        assert!(
            sheet(&on, &dir.join("sheet.jpg"))
                .unwrap()
                .contains("first 12 of 14")
        );
        let sheet = Canvas::open(&dir.join("sheet.jpg")).unwrap();
        assert_eq!((sheet.wide, sheet.high), (1280, 4 * (239 + 24)));
        drop(sheet);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
