//! What a job has to say in the end: the types, `answer.json`, and the text an agent reads.
//! `play.rs` fills it, `save.rs` puts it on the disk, `main.rs` prints it.
//!
//! The one idea of the text: agents cut answers with `head` and `tail` (F195), so line 1 holds every verdict and the last
//! line says it again. Long things are cut here, by us, with the name of the file that holds them whole.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Verdict {
    /// Every part passed, and what was to be saved is saved.
    #[default]
    Ok,
    /// The agent's code or test did not hold, or somebody else changed the file. Nothing was saved, but for one case: a `pull` with edits
    /// that have no file to go to has written all others, and says so.
    Fail,
    /// The call itself is wrong; nothing ran.
    Bad,
    /// Not over yet, or it needs the owner's yes.
    Wait,
    /// Studio failed three times. Nothing was saved.
    Broken,
}

/// A caller may be older or newer than the hub that wrote it: only the verdict must be there, all else may be missing.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Answer {
    pub verdict: Verdict,
    /// One sentence. Empty only for a plain OK.
    #[serde(default)]
    pub why: String,
    #[serde(default)]
    pub ms: u64,
    #[serde(default)]
    pub parts: Vec<Ended>,
    /// What the game logged as errors, each kind once.
    #[serde(default)]
    pub errors: Vec<String>,
    #[serde(default)]
    pub warnings: u32,
    /// What Studio could not show, said once.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub grey: String,
}

/// One part that came to its end.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ended {
    /// `R[n]`, from 1.
    pub n: usize,
    /// The line of its `--@` in the agent's text.
    pub line: usize,
    /// What it was, in the agent's words: `server`, `click "Buy"`.
    pub what: String,
    pub ms: u64,
    pub value: Option<String>,
    pub error: Option<String>,
    pub files: Vec<PathBuf>,
}

/// Each verdict with its word, in the order of the enum.
const VERDICTS: [(Verdict, &str); 5] = [
    (Verdict::Ok, "OK"),
    (Verdict::Fail, "FAIL"),
    (Verdict::Bad, "BAD"),
    (Verdict::Wait, "WAIT"),
    (Verdict::Broken, "BROKEN"),
];

impl Verdict {
    pub fn word(self) -> &'static str {
        VERDICTS[self as usize].1
    }
}

impl Answer {
    /// An answer without parts.
    pub fn short(verdict: Verdict, why: impl Into<String>) -> Answer {
        Answer { verdict, why: why.into(), ..Answer::default() }
    }

    /// Says it once, at the first picture: else an agent "repairs" a map that is right. `bare` of `all` surfaces are empty in Studio.
    pub fn bare(&mut self, bare: usize, all: usize) {
        let picture = self.parts.iter_mut().find(|p| !p.files.is_empty());
        if let Some(p) = picture.filter(|_| bare > 0) {
            let said = format!(
                "{bare} of {all} surfaces show their colour image at most, without gloss and relief, and the place is not at fault: \
                kit hides every image of which Studio would upload a texture pack"
            );
            p.value = Some(p.value.take().into_iter().chain([said]).collect::<Vec<_>>().join("; "));
        }
    }
}

/// One job as the text shows it.
pub struct Shown {
    pub n: u32,
    pub title: String,
    pub answer: Answer,
    /// `jobs/812/answer.json`, for what is cut here.
    pub file: PathBuf,
}

/// Letters for a whole call, its jobs share them: more than that an agent cuts away itself, and not where we would (F195). Two of four
/// fresh agents had to ask again when a job alone got no more than 2,000.
pub const ALL: usize = 8000;

/// The whole answer to a call. `note` stands under line 1: "your same call from 10:31", for instance.
pub fn text(jobs: &[Shown], note: &str) -> String {
    let count = |v: Verdict| jobs.iter().filter(|j| j.answer.verdict == v).count();
    let counts = VERDICTS.iter().map(|(v, word)| (count(*v), word)).filter(|(n, _)| *n > 0);
    let counts: Vec<_> = counts.map(|(n, word)| format!("{n} {word}")).collect();
    let bad = jobs.iter().filter(|j| j.answer.verdict != Verdict::Ok);
    let bad: Vec<_> = bad.map(|j| format!("j{} {}", j.n, j.answer.verdict.word())).collect();
    let mut line1 = counts.join(", ");
    if !bad.is_empty() && jobs.len() > 1 {
        line1 += &format!(" ({})", bad.join(", "));
    }
    let mut out = format!("{line1}\n");
    if !note.is_empty() {
        out += &format!("{note}\n");
    }
    out.extend(jobs.iter().map(|j| block(j, ALL / jobs.len())));
    if out.lines().count() > 6 {
        out += &format!("= {line1}\n");
    }
    out
}

fn block(j: &Shown, room: usize) -> String {
    let a = &j.answer;
    let mut head = format!("j{} {}", j.n, a.verdict.word());
    for (sep, more) in [(" ", &j.title), (": ", &a.why)].iter().filter(|(_, more)| !more.is_empty())
    {
        head += &format!("{sep}{more}");
    }
    let n = a.parts.iter().filter(|p| p.value.is_some()).count().max(1);
    let cap = (room / n).max(120);
    let mut lines = Vec::new();
    for (k, p) in a.parts.iter().enumerate() {
        // The error that ended the job is its reason and stands in the head already.
        let told = k + 1 == a.parts.len() && p.error.as_ref().is_some_and(|e| a.why.contains(e));
        let error = p.error.as_ref().filter(|_| !told).map(|e| format!("error: {e}"));
        let value = p.value.as_deref().map(|v| bound(v, cap, !p.files.is_empty()));
        let files = p.files.iter().map(|f| f.display().to_string());
        let said: Vec<String> = error.into_iter().chain(value).chain(files).collect();
        if !said.is_empty() {
            lines.push(format!("R[{}] {}: {}", p.n, p.what, said.join("  ")));
        }
    }
    lines.extend(a.errors.iter().map(|e| format!("game error: {e}")));
    lines.extend(Some(a.grey.clone()).filter(|g| !g.is_empty()));
    let prints = j.file.with_file_name("prints.txt");
    if prints.metadata().is_ok_and(|m| m.len() > 0) {
        lines.push(format!("printed by the game, {} warnings: {}", a.warnings, prints.display()));
    }
    // The head keeps 600 letters whatever else there is: verdict and reason stand in it. The rest shares what is left.
    let short = cut(&head, 600);
    let mut whole = short == head;
    let time = format!(" ({:.1} s)", a.ms as f64 / 1000.0);
    let mut out = short + if a.ms > 0 { &time } else { "" } + "\n";
    let each = (room.saturating_sub(out.len()) / lines.len().max(1)).max(120);
    for (n, l) in lines.iter().enumerate() {
        if out.len() + 120 > room.max(720) {
            out += &format!("  and {} lines more\n", lines.len() - n);
            whole = false;
            break;
        }
        let short = cut(l, each);
        whole &= short == *l;
        out += &format!("  {short}\n");
    }
    if !whole {
        out += &format!("  whole: {}\n", j.file.display());
    }
    out
}

/// At most `cap` letters of a long value, keeping a non-space behind it when `cut` must still clip it.
fn bound(v: &str, cap: usize, more: bool) -> String {
    let h = if more { v } else { v.trim_end() };
    match h.char_indices().nth(cap) {
        Some((i, _)) => format!("{}{}", &h[..i], if more { "" } else { "!" }),
        None => v.into(),
    }
}

/// Not more than so many letters.
fn cut(text: &str, most: usize) -> String {
    let text = text.trim_end();
    let short: String = text.chars().take(most).collect();
    let end = if short.len() < text.len() { "…" } else { "" };
    short + end
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer(verdict: Verdict, why: &str) -> Answer {
        let shot = json!({"n": 1, "line": 2, "what": "shot", "ms": 5, "value": "[1,2]", "error": null, "files": ["a.jpg"]});
        let bad = json!({"n": 2, "line": 4, "what": "server", "ms": 5, "value": null, "error": "line 9: oh", "files": []});
        let all = json!({"verdict": verdict.word(), "why": why, "ms": 4210, "parts": [shot, bad],
                         "errors": ["Shop:4: nil"], "warnings": 3});
        let answer = Answer::deserialize(&all).unwrap();
        assert_eq!((json!(answer), answer.verdict), (all, verdict));
        answer
    }
    fn shown(n: u32, answer: Answer) -> Shown {
        Shown { n, title: "does it open?".into(), answer, file: "C:/kit/jobs/7/answer.json".into() }
    }

    #[test]
    fn json_there_and_back() {
        VERDICTS.iter().for_each(|(v, _)| _ = answer(*v, "because \"so\"\nand so"));
        let of = |text: &str| serde_json::from_str::<Answer>(text);
        assert!(of("{\"why\": \"\"}").is_err(), "no verdict is no OK");
        // Red when a caller of an older kit takes a newer kit's answer for BROKEN: its job was saved, and is sent again
        assert_eq!(of("{\"verdict\": \"FAIL\", \"new\": 1}").unwrap().verdict, Verdict::Fail);
    }

    /// `head -1` and `tail -1` both show a FAIL, and what is too long names its file.
    #[test]
    fn no_verdict_is_lost_when_an_agent_cuts() {
        let mut long = answer(Verdict::Ok, "");
        long.parts[0].value = Some("é".repeat(20_000));
        let t = text(&[shown(7, long), shown(8, answer(Verdict::Fail, "part 2, line 9: oh"))], "");
        assert!(t.starts_with("1 OK, 1 FAIL (j8 FAIL)\n"), "{t}");
        assert!(t.trim_end().ends_with("= 1 OK, 1 FAIL (j8 FAIL)"), "{t}");
        assert!(t.contains("whole: C:/kit/jobs/7/answer.json") && t.len() < 9_000, "{}", t.len());
        assert!(t.contains("j8 FAIL does it open?: part 2, line 9: oh (4.2 s)"), "{t}");
    }

    /// Red when an agent takes the plain colour of a hidden image for a fault of the map: not said, said twice, or said where nothing is hidden.
    #[test]
    fn the_first_picture_says_that_images_are_hidden() {
        let mut a = answer(Verdict::Ok, "");
        a.parts.push(Ended { n: 3, ..a.parts[0].clone() });
        a.parts.rotate_left(1); // the first part has no picture
        let plain = a.clone();
        a.bare(0, 3);
        assert_eq!(a, plain);
        a.bare(2, 3);
        assert_eq!([&a.parts[0], &a.parts[2]], [&plain.parts[0], &plain.parts[2]]);
        assert!(a.parts[1].value.as_ref().unwrap().starts_with("[1,2]; 2 of 3 surfaces show "));
        // The picture of a click that failed, on the way and as the end.
        a = plain.clone();
        (a.parts[1].value, a.parts[1].error) = (None, Some("nothing to click".into()));
        a.bare(2, 3);
        let t = text(&[shown(7, a)], "");
        assert!(
            t.contains("error: nothing to click  2 of 3 surfaces show ") && t.contains("a.jpg"),
            "{t}"
        );
    }

    /// The error of a `try` part on the way is not the reason at the end, and is shown.
    #[test]
    fn many_errors_are_counted_and_none_is_hidden() {
        let mut a = answer(Verdict::Fail, "line 9: oh nil");
        a.parts[0].error = Some("nil".into());
        a.errors = (0..90).map(|k| format!("Shop:{k}: {}", "x".repeat(300))).collect();
        let t = text(&[shown(7, a)], "");
        assert!(t.contains("R[1] shot: error: nil") && !t.contains("error: line 9"), "{t}");
        assert!(t.contains("lines more\n  whole: ") && t.len() < 8_300, "{} {t}", t.len());
    }

    #[test]
    fn long_values_are_bounded_without_changing_output() {
        let big = "é".repeat(50_000);
        let short = bound(&big, 200, false);
        assert_eq!(short.chars().count(), 201, "bounded to cap plus clip mark");
        assert_eq!(bound(&big, 200, true).chars().count(), 200, "files already force the clip");
        // Trailing whitespace at or under the cap stays intact so `whole:` matches the unbounded path.
        let spaced = format!("{}   ", "a".repeat(200));
        assert_eq!(bound(&spaced, 200, false), spaced);
        let mut a = answer(Verdict::Ok, "");
        a.parts[0].files.clear();
        a.parts[0].value = Some("a".repeat(10) + "   ");
        let t = text(&[shown(7, a)], "");
        assert!(t.contains("whole: C:/kit/jobs/7/answer.json"), "{t}");
    }
}
