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
    /// The most common kinds of them in words, short, and in the end how many kinds more there are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub common: Vec<String>,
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
    let mut lines = Vec::new();
    for (k, p) in a.parts.iter().enumerate() {
        // The error that ended the job is its reason and stands in the head already.
        let told = k + 1 == a.parts.len() && p.error.as_ref().is_some_and(|e| a.why.contains(e));
        let error = p.error.as_ref().filter(|_| !told).map(|e| format!("error: {e}"));
        let files = p.files.iter().map(|f| f.display().to_string());
        let said: Vec<String> = error.into_iter().chain(p.value.clone()).chain(files).collect();
        if !said.is_empty() {
            // The agent has written that line itself: one of 500 letters hid what came back
            lines.push(format!("R[{}] {}: {}", p.n, cut(&p.what, 80), said.join("  ")));
        }
    }
    lines.extend(a.errors.iter().map(|e| format!("game error: {e}")));
    lines.extend(Some(a.grey.clone()).filter(|g| !g.is_empty()));
    let prints = j.file.with_file_name("prints.txt");
    if prints.metadata().is_ok_and(|m| m.len() > 0) {
        // A job that was stopped knows of none, and there may be some
        let many = Some(a.warnings).filter(|n| *n > 0).map(|n| format!(", {n} warnings"));
        lines.push(format!(
            "printed by the game{}: {}",
            many.unwrap_or_default(),
            prints.display()
        ));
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
    // Right behind the line that counts them, in the room that is left: no result gives way to a warning
    for kind in a.common.iter().take(room.saturating_sub(out.len()) / 170) {
        out += &format!("    {}\n", cut(kind, 170));
    }
    if !whole {
        out += &format!("  whole: {}\n", j.file.display());
    }
    out
}

/// Not more than so many letters.
pub fn cut(text: &str, most: usize) -> String {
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

    /// Red when a long line of the job hides what it returned: 4 of 292 answers of 25 Dec did.
    #[test]
    fn a_long_line_of_the_job_hides_no_value() {
        let mut a = answer(Verdict::Ok, "");
        a.parts[0].what = "client until ".repeat(40);
        let t = text(&[shown(7, a)], "");
        assert!(t.contains("R[1] client until ") && t.contains("…: [1,2]  a.jpg\n"), "{t}");
        assert!(!t.contains("whole:"), "nothing is missing that the agent does not know: {t}");
    }

    /// Red when an agent reads only how many warnings came, when they push out anything else that he has to read, or when a stopped job, which
    /// knows of none, says that there were 0.
    #[test]
    fn the_most_common_warnings_stand_there_in_words() {
        let dir = std::env::temp_dir().join(format!("kit-test-warns-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("prints.txt"), "warning: no room\n").unwrap();
        let say = |a: &Answer| {
            block(&Shown { file: dir.join("answer.json"), ..shown(7, a.clone()) }, 2_000)
        };
        let mut a = answer(Verdict::Ok, "");
        a.parts[0].value = Some("é".repeat(20_000));
        let plain = say(&a);
        assert!(plain.contains("  printed by the game, 3 warnings: "), "{plain}");
        a.common =
            ["90x no room", "3 like no look for 9", "and 7 kinds more"].map(String::from).into();
        let (front, end) = plain.split_once("  whole: ").unwrap();
        let right = format!(
            "{front}    90x no room\n    3 like no look for 9\n    and 7 kinds more\n  whole: {end}"
        );
        assert_eq!(say(&a), right);
        a.warnings = 0;
        assert!(say(&a).contains("  printed by the game: "), "{}", say(&a));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The error of a `try` part on the way is not the reason at the end, and is shown.
    #[test]
    fn many_errors_are_counted_and_none_is_hidden() {
        let mut a = answer(Verdict::Fail, "line 9: oh nil");
        a.parts[0].error = Some("nil".into());
        a.errors = (0..90).map(|k| format!("Shop:{k}: {}", "x".repeat(300))).collect();
        a.common = vec!["9x no room".repeat(17); 4]; // no room is left for them
        let t = text(&[shown(7, a)], "");
        assert!(t.contains("R[1] shot: error: nil") && !t.contains("error: line 9"), "{t}");
        assert!(!t.contains("9x no room"), "{t}");
        assert!(t.contains("lines more\n  whole: ") && t.len() < 8_300, "{} {t}", t.len());
    }
}
