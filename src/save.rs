//! The end of a job that keeps something: files are written, made or taken away, and `answer.json` appears, all in one move.
//! Called by `hub.rs` when every part has passed: `--@ save` is one such file, `--@ pull` many.
//!
//! The one idea: one Windows transaction holds every target, compares it with the copy the job began with, writes over it and
//! makes the answer. Killed anywhere, nothing has happened or all of it, so there is nothing to repair afterwards. Measured with
//! 480 kills beside a second program that saved into the same file all the time: nothing of his was gone. To look first and
//! rename then lost 11 of his 563 saves: no lock helps there, because Studio and Rojo do not take ours (`lab/lost/plain.py`).
//! The undo is the `old` copy in the job's folder: we write only onto exactly these bytes.

use crate::answer::{Answer, Verdict};
use crate::folder::{Folder, Home, Write, alike, same_bytes};
use crate::win::{self, Transaction};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Seek, Write as _};
use std::path::Path;
use std::time::{Duration, Instant};

/// Does all of `files` and ends the job with `good`; or ends it with FAIL and touches nothing.
/// Has somebody else ended the job already (`kit stop`), nothing is touched either.
pub fn commit(home: &Home, job: &Folder, files: &[Write], good: &Answer) -> io::Result<()> {
    let end = Instant::now() + Duration::from_secs(5);
    let why = loop {
        match once(job, files, good) {
            Ok(None) => return Ok(()),
            Ok(Some(w)) => {
                let by = who(home, job, w).map_or("somebody else".into(), |n| format!("j{n}"));
                break format!("{by} changed {} since this job copied it", w.to.display());
            }
            Err(_) if job.has("answer.json") => return Ok(()),
            Err((_, e)) if win::is_held(&e) && Instant::now() < end => {
                std::thread::sleep(Duration::from_millis(20))
            }
            Err((path, e)) => break format!("{} can not be written: {e}", path.display()),
        }
    };
    let ours = match files {
        [Write { new: Some(new), .. }] => job.dir.join(new),
        _ => job.dir.clone(),
    };
    let why = format!("not saved: {why}. Your version lies in {}", ours.display());
    let answer = Answer {
        verdict: Verdict::Fail,
        why,
        ..good.clone()
    };
    job.end(&answer).map(drop)
}

/// `Some`: this target is not what the job began with. An error comes with the file it is about.
fn once<'a>(
    job: &'a Folder,
    files: &'a [Write],
    good: &Answer,
) -> Result<Option<&'a Write>, (&'a Path, io::Error)> {
    let own = |e| (job.dir.as_path(), e);
    let all = Transaction::new().map_err(own)?;
    let mut open = Vec::new();
    for w in files {
        let at = |e| (w.to.as_path(), e);
        if w.old.is_none() {
            all.folders_for(&w.to).map_err(at)?;
        }
        let f = match all.file(&w.to, w.old.is_none()) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => return Ok(Some(w)),
            Err(e) if e.kind() == ErrorKind::NotFound && w.old.is_some() => return Ok(Some(w)),
            Err(e) => return Err(at(e)),
        };
        // From here on nobody else can write there.
        if let Some(old) = &w.old {
            let old = File::open(job.dir.join(old)).map_err(own)?;
            if !same_bytes(&f, &old).map_err(at)? {
                return Ok(Some(w));
            }
        }
        open.push((w, f));
    }
    let answer = good.to_json().to_string();
    let made = all.file(&job.path("answer.json"), true);
    made.and_then(|mut f| f.write_all(answer.as_bytes()))
        .map_err(own)?;
    for (w, mut f) in open {
        let done = match &w.new {
            Some(new) => fs::read(job.dir.join(new)).and_then(|b| over(&mut f, &b)),
            None => all.delete(&w.to),
        };
        done.map_err(|e| (w.to.as_path(), e))?;
    }
    all.commit().map_err(own).map(|()| None)
}

fn over(f: &mut File, new: &[u8]) -> io::Result<()> {
    f.rewind()?;
    f.write_all(new)?;
    f.set_len(new.len() as u64)
}

/// Which job of ours left what lies there now? Asked only after a refusal.
fn who(home: &Home, me: &Folder, w: &Write) -> Option<u32> {
    (1..=home.highest()).rev().filter(|n| *n != me.n).find(|n| {
        let job = home.job(*n);
        let Some((job, call)) = job.and_then(|j| Some((j.clone(), j.call().ok()?))) else {
            return false;
        };
        let left = |x: &Write| {
            x.to == w.to
                && x.new
                    .as_ref()
                    .is_some_and(|new| alike(&job.dir.join(new), &w.to).unwrap_or(false))
        };
        job.answer().is_some_and(|a| a.verdict == Verdict::Ok) && call.saves.iter().any(left)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::{Call, Made};

    fn home(name: &str) -> Home {
        let dir = std::env::temp_dir().join(format!("kit-test-save-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Home::at(dir).unwrap()
    }
    /// A job that puts `text` to `target`, where it has seen `old`.
    fn job(h: &Home, text: &str, target: &Path, old: Option<&str>) -> (Folder, Vec<Write>) {
        let saves = vec![Write {
            to: target.into(),
            old: old.map(|_| "place.rbxl".into()),
            new: Some("saved.rbxl".into()),
        }];
        let call = Call {
            text: text.into(),
            place: Some(target.into()),
            copy: "place.rbxl".into(),
            saves: saves.clone(),
            ..Call::default()
        };
        let fill = |d: &Path| {
            fs::write(d.join("place.rbxl"), old.unwrap_or("")).map_err(|e| e.to_string())
        };
        let Ok(Made::New(f)) = h.make(&call, fill) else {
            panic!()
        };
        fs::write(f.path("saved.rbxl"), text).unwrap();
        (f, saves)
    }
    fn run(h: &Home, (job, files): &(Folder, Vec<Write>)) -> Answer {
        commit(h, job, files, &Answer::short(Verdict::Ok, "")).unwrap();
        job.answer().unwrap()
    }

    #[test]
    fn a_save_goes_only_onto_what_the_job_copied() {
        let h = home("look");
        let t = h.dir.join("Town.rbxl");
        fs::write(&t, "old and long").unwrap();
        let (a, b) = (
            job(&h, "A's", &t, Some("old and long")),
            job(&h, "B's", &t, Some("old and long")),
        );
        assert_eq!(run(&h, &a).verdict, Verdict::Ok);
        assert_eq!(fs::read_to_string(&t).unwrap(), "A's");
        let no = run(&h, &b);
        assert!(
            no.verdict == Verdict::Fail && no.why.contains(&format!("j{} changed", a.0.n)),
            "{}",
            no.why
        );
        fs::write(&t, "his").unwrap();
        let no = run(&h, &job(&h, "C's", &t, Some("A's")));
        assert!(
            no.why.contains("somebody else changed") && no.why.contains("saved.rbxl"),
            "{}",
            no.why
        );
        assert_eq!(
            run(&h, &job(&h, "D's", &t, None)).verdict,
            Verdict::Fail,
            "a file that came meanwhile is not written over"
        );
        assert_eq!(fs::read_to_string(&t).unwrap(), "his");
        let no = run(&h, &job(&h, "E's", &t.join("in a file.rbxl"), None));
        assert!(no.why.contains("can not be written"), "{}", no.why);
        fs::remove_dir_all(h.dir).unwrap();
    }

    /// What a pull does: one file changed, two made in folders that are not there yet, one taken away. All or nothing.
    #[test]
    fn many_files_are_one_move() {
        let h = home("many");
        let (a, b, new) = (h.dir.join("a"), h.dir.join("b"), h.dir.join("x/y/new"));
        for f in [&a, &b] {
            fs::write(f, "old").unwrap();
        }
        let files = |j: &mut (Folder, Vec<Write>)| {
            j.1.push(Write {
                to: b.clone(),
                new: None,
                ..j.1[0].clone()
            });
            j.1.push(Write {
                to: new.clone(),
                old: None,
                ..j.1[0].clone()
            });
            j.1.push(Write {
                to: new.with_file_name("new2"),
                old: None,
                ..j.1[0].clone()
            });
        };
        let mut j = job(&h, "ours", &a, Some("old"));
        files(&mut j);
        fs::write(
            new.with_file_name("new2")
                .parent()
                .unwrap()
                .parent()
                .unwrap(),
            "",
        )
        .unwrap(); // `x` is a file: no folder can be made
        assert_eq!(run(&h, &j).verdict, Verdict::Fail);
        assert_eq!(
            (fs::read_to_string(&a).unwrap(), b.exists()),
            ("old".into(), true)
        );
        fs::remove_file(h.dir.join("x")).unwrap();
        let mut j = job(&h, "ours 2", &a, Some("old"));
        files(&mut j);
        assert_eq!(
            run(&h, &j).verdict,
            Verdict::Ok,
            "{}",
            j.0.answer().unwrap().why
        );
        assert_eq!(
            (
                fs::read_to_string(&a).unwrap(),
                b.exists(),
                fs::read_to_string(&new).unwrap()
            ),
            ("ours 2".into(), false, "ours 2".into())
        );
        fs::remove_dir_all(h.dir).unwrap();
    }

    #[test]
    fn a_stopped_job_saves_nothing() {
        let h = home("stop");
        let t = h.dir.join("Town.rbxl");
        fs::write(&t, "old").unwrap();
        let j = job(&h, "ours", &t, Some("old"));
        assert!(j.0.end(&Answer::short(Verdict::Fail, "stopped")).unwrap());
        assert_eq!(run(&h, &j).why, "stopped");
        assert_eq!(fs::read_to_string(&t).unwrap(), "old");
        assert!(
            !j.0.end(&Answer::short(Verdict::Ok, "")).unwrap(),
            "the first answer stands"
        );
        fs::remove_dir_all(h.dir).unwrap();
    }

    /// Between our look and our write nobody gets in, whichever way he saves. Red when `file` opens without the transaction.
    #[test]
    #[cfg(windows)]
    fn nobody_else_can_save_while_we_hold_the_file() {
        let h = home("hold");
        let (t, his) = (h.dir.join("t"), h.dir.join("his"));
        fs::write(&t, "old").unwrap();
        fs::write(&his, "his").unwrap();
        let all = Transaction::new().unwrap();
        let f = all.file(&t, false).unwrap();
        assert!(
            fs::write(&t, "his").is_err()
                && fs::rename(&his, &t).is_err()
                && fs::remove_file(&t).is_err()
        );
        assert_eq!(
            fs::read_to_string(&t).unwrap(),
            "old",
            "and readers are not disturbed"
        );
        drop((f, all));
        fs::rename(&his, &t).unwrap();
        fs::remove_dir_all(h.dir).unwrap();
    }

    /// Two targets, a child that saves as fast as it can, killed at random: files and answers always agree.
    /// Red when the transaction is replaced by plain writes, or when Windows drops it.
    #[test]
    #[cfg(windows)]
    fn a_kill_leaves_all_of_it_or_nothing() {
        let body = |n: usize| format!("{n} ").repeat(20_000);
        if let Some(dir) = std::env::var_os("KIT_TEST_SAVER") {
            let h = Home::at(dir.into()).unwrap();
            for n in 1.. {
                let mut j = job(&h, &body(n), &h.dir.join("one"), Some(&body(n - 1)));
                j.1.push(Write {
                    to: h.dir.join("two"),
                    ..j.1[0].clone()
                });
                assert_eq!(run(&h, &j).verdict, Verdict::Ok);
            }
        }
        let one = |i: u64| {
            let h = home(&format!("kill{i}"));
            for t in ["one", "two"] {
                fs::write(h.dir.join(t), body(0)).unwrap();
            }
            let mut c = std::process::Command::new(std::env::current_exe().unwrap());
            c.args(["a_kill_leaves", "--nocapture"])
                .env("KIT_TEST_SAVER", &h.dir);
            let quiet = std::process::Stdio::null;
            let mut c = c.stdout(quiet()).stderr(quiet()).spawn().unwrap();
            let first = h.dir.join("jobs/1/answer.json");
            while !first.exists() && c.try_wait().unwrap().is_none() {
                std::thread::sleep(Duration::from_millis(1));
            }
            std::thread::sleep(Duration::from_millis(3 + 7 * i));
            c.kill().unwrap();
            c.wait().unwrap();
            let ended = |n: &u32| h.job(*n).is_some_and(|j| j.has("answer.json"));
            let done = (1..).take_while(ended).count();
            assert!(done > 0, "the child never came to a save");
            for t in ["one", "two"] {
                let same = fs::read_to_string(h.dir.join(t)).unwrap() == body(done);
                assert!(
                    same,
                    "kill {i}: {done} answers, but {t} says something else"
                );
            }
            fs::remove_dir_all(h.dir).unwrap();
        };
        std::thread::scope(|s| {
            for k in 0..4 {
                s.spawn(move || (0..3).for_each(|i| one(i * 4 + k)));
            }
        });
    }
}
