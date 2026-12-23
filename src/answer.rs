//! What a job has to say in the end: the types, `answer.json`, and the text an agent reads.
//! `play.rs` fills it, `save.rs` puts it on the disk, `main.rs` prints it.
//!
//! The one idea of the text: agents cut answers with `head` and `tail` (F195), so line 1 holds every verdict and the last
//! line says it again. Long things are cut here, by us, with the name of the file that holds them whole.

use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Every part passed, and what was to be saved is saved.
    Ok,
    /// The agent's code or test did not hold, or somebody else changed the file. Nothing was saved.
    Fail,
    /// The call itself is wrong; nothing ran.
    Bad,
    /// Not over yet, or it needs the owner's yes.
    Wait,
    /// Studio failed three times. Nothing was saved.
    Broken,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub verdict: Verdict,
    /// One sentence. Empty only for a plain OK.
    pub why: String,
    pub ms: u64,
    pub parts: Vec<Ended>,
    /// What the game logged as errors, each kind once.
    pub errors: Vec<String>,
    pub warnings: u32,
    /// Lines of Studio itself, only counted (F209).
    pub noise: u32,
}

/// One part that came to its end.
#[derive(Debug, Clone, PartialEq, Default)]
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

impl Verdict {
    const ALL: [Verdict; 5] = [
        Verdict::Ok,
        Verdict::Fail,
        Verdict::Bad,
        Verdict::Wait,
        Verdict::Broken,
    ];
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Ok => "OK",
            Verdict::Fail => "FAIL",
            Verdict::Bad => "BAD",
            Verdict::Wait => "WAIT",
            Verdict::Broken => "BROKEN",
        }
    }
}

impl Answer {
    /// An answer without parts.
    pub fn short(verdict: Verdict, why: impl Into<String>) -> Answer {
        Answer {
            verdict,
            why: why.into(),
            ms: 0,
            parts: vec![],
            errors: vec![],
            warnings: 0,
            noise: 0,
        }
    }

    pub fn to_json(&self) -> Value {
        let part = |p: &Ended| json!({"n": p.n, "line": p.line, "what": p.what, "ms": p.ms, "value": p.value, "error": p.error, "files": p.files});
        json!({"verdict": self.verdict.word(), "why": self.why, "ms": self.ms, "parts": self.parts.iter().map(part).collect::<Vec<_>>(),
               "errors": self.errors, "warnings": self.warnings, "noise": self.noise})
    }

    /// `None` when a field is missing: then the file is not one of ours.
    pub fn from_json(v: &Value) -> Option<Answer> {
        let word = |v: &Value| v.as_str().map(String::from);
        let number = |v: &Value| v.as_u64();
        let mut parts = Vec::new();
        for p in v["parts"].as_array()? {
            parts.push(Ended {
                n: number(&p["n"])? as usize,
                line: number(&p["line"])? as usize,
                what: word(&p["what"])?,
                ms: number(&p["ms"])?,
                value: word(&p["value"]),
                error: word(&p["error"]),
                files: p["files"]
                    .as_array()?
                    .iter()
                    .filter_map(|f| f.as_str().map(PathBuf::from))
                    .collect(),
            });
        }
        Some(Answer {
            verdict: Verdict::ALL
                .into_iter()
                .find(|k| v["verdict"] == k.word())?,
            why: word(&v["why"])?,
            ms: number(&v["ms"])?,
            parts,
            errors: v["errors"].as_array()?.iter().filter_map(word).collect(),
            warnings: number(&v["warnings"])? as u32,
            noise: number(&v["noise"])? as u32,
        })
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

/// Letters for one job, and for a whole call: more than that an agent cuts away itself, and not where we would (F195).
const ONE: usize = 2000;
const ALL: usize = 8000;

/// The whole answer to a call. `note` stands under line 1: "your same call from 10:31", for instance.
pub fn text(jobs: &[Shown], note: &str) -> String {
    let count = |v: Verdict| jobs.iter().filter(|j| j.answer.verdict == v).count();
    let counts: Vec<String> = Verdict::ALL
        .into_iter()
        .filter(|v| count(*v) > 0)
        .map(|v| format!("{} {}", count(v), v.word()))
        .collect();
    let bad: Vec<String> = jobs
        .iter()
        .filter(|j| j.answer.verdict != Verdict::Ok)
        .map(|j| format!("j{} {}", j.n, j.answer.verdict.word()))
        .collect();
    let mut line1 = counts.join(", ");
    if !bad.is_empty() && jobs.len() > 1 {
        line1 += &format!(" ({})", bad.join(", "));
    }
    let mut out = line1.clone() + "\n";
    if !note.is_empty() {
        out += &format!("{note}\n");
    }
    let room = (ALL / jobs.len().max(1)).min(ONE);
    for j in jobs {
        out += &block(j, room);
    }
    if out.lines().count() > 6 {
        out += &format!("= {line1}\n");
    }
    out
}

fn block(j: &Shown, room: usize) -> String {
    let a = &j.answer;
    let mut head = format!("j{} {}", j.n, a.verdict.word());
    for (more, sep) in [(&j.title, " "), (&a.why, ": ")] {
        if !more.is_empty() {
            head += sep;
            head += more;
        }
    }
    let mut lines = Vec::new();
    for (k, p) in a.parts.iter().enumerate() {
        // The error that ended the job is its reason and stands in the head already.
        let told = k + 1 == a.parts.len() && p.error.as_ref().is_some_and(|e| a.why.contains(e));
        let error = p
            .error
            .as_ref()
            .filter(|_| !told)
            .map(|e| format!("error: {e}"));
        let files = p.files.iter().map(|f| f.display().to_string());
        let said: Vec<String> = error.or(p.value.clone()).into_iter().chain(files).collect();
        if !said.is_empty() {
            lines.push(format!("R[{}] {}: {}", p.n, p.what, said.join("  ")));
        }
    }
    lines.extend(a.errors.iter().map(|e| format!("game error: {e}")));
    if a.warnings + a.noise > 0 {
        lines.push(format!(
            "{} warnings, {} lines of Studio itself",
            a.warnings, a.noise
        ));
    }
    // The head keeps 600 letters whatever else there is: verdict and reason stand in it. The rest shares what is left.
    let short = cut(&head, 600);
    let mut whole = short.len() == head.len();
    let mut out = format!("{short} ({:.1} s)\n", a.ms as f64 / 1000.0);
    let each = (room.saturating_sub(out.len()) / lines.len().max(1)).max(120);
    let mut left = lines.len();
    for l in &lines {
        if out.len() + 120 > room.max(720) {
            break;
        }
        let short = cut(l, each);
        whole &= short.len() == l.len();
        out += &format!("  {short}\n");
        left -= 1;
    }
    if left > 0 {
        out += &format!("  and {left} lines more\n");
    }
    if left > 0 || !whole {
        out += &format!("  whole: {}\n", j.file.display());
    }
    out
}

/// Not more than so many letters; further lines of a text stand further in.
fn cut(text: &str, most: usize) -> String {
    let text = text.trim_end();
    let short: String = text.chars().take(most).collect();
    let end = if short.len() < text.len() { "…" } else { "" };
    short + end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(verdict: Verdict, why: &str) -> Answer {
        let part = |n, value: Option<&str>, error: Option<&str>| Ended {
            n,
            line: n * 2,
            what: "server".into(),
            ms: 5,
            value: value.map(String::from),
            error: error.map(String::from),
            files: vec!["C:/a/door.jpg".into()],
        };
        let parts = vec![
            part(1, Some("[1,2]"), None),
            part(2, None, Some("line 9: oh")),
        ];
        Answer {
            parts,
            errors: vec!["Shop:4: nil".into()],
            warnings: 3,
            noise: 70,
            ms: 4210,
            ..Answer::short(verdict, why)
        }
    }
    fn shown(n: u32, answer: Answer) -> Shown {
        Shown {
            n,
            title: "does it open?".into(),
            answer,
            file: "C:/kit/jobs/7/answer.json".into(),
        }
    }

    #[test]
    fn json_there_and_back() {
        for v in Verdict::ALL {
            let a = answer(v, "because \"so\"\nand so");
            assert_eq!(Answer::from_json(&a.to_json()), Some(a));
        }
        assert_eq!(Answer::from_json(&json!({"verdict": "OK"})), None);
    }

    /// `head -1` and `tail -1` both show a FAIL, and what is too long names its file.
    #[test]
    fn no_verdict_is_lost_when_an_agent_cuts() {
        let mut long = answer(Verdict::Ok, "");
        long.parts[0].value = Some("é".repeat(20_000));
        let t = text(
            &[
                shown(7, long),
                shown(8, answer(Verdict::Fail, "part 2, line 9: oh")),
            ],
            "",
        );
        assert!(t.starts_with("1 OK, 1 FAIL (j8 FAIL)\n"), "{t}");
        assert!(t.trim_end().ends_with("= 1 OK, 1 FAIL (j8 FAIL)"), "{t}");
        assert!(
            t.contains("whole: C:/kit/jobs/7/answer.json") && t.len() < 9_000,
            "{}",
            t.len()
        );
        assert!(
            t.contains("j8 FAIL does it open?: part 2, line 9: oh (4.2 s)"),
            "{t}"
        );
        assert!(t.contains("3 warnings, 70 lines of Studio itself"), "{t}");
    }

    /// The error of a `try` part on the way is not the reason at the end, and is shown.
    #[test]
    fn many_errors_are_counted_and_none_is_hidden() {
        let mut a = answer(Verdict::Fail, "line 9: oh nil");
        a.parts[0].error = Some("nil".into());
        a.errors = (0..40)
            .map(|k| format!("Shop:{k}: {}", "x".repeat(300)))
            .collect();
        let t = text(&[shown(7, a)], "");
        assert!(
            t.contains("R[1] server: error: nil") && !t.contains("error: line 9"),
            "{t}"
        );
        assert!(
            t.contains("lines more") && t.contains("whole: ") && t.len() < 2_300,
            "{} {t}",
            t.len()
        );
    }
}
