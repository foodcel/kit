//! The end of a job that keeps something: the new bytes go to their places and `answer.json` appears, in one move.
//! Called by `hub.rs` when every part has passed.
//!
//! The one idea: one Windows transaction holds every target, compares it with the copy the job began with, writes over it and
//! makes the answer. Killed anywhere, nothing has happened or all of it, so there is nothing to repair afterwards. Measured with
//! 480 kills beside a second program that saved into the same file all the time: nothing of his was gone. To look first and
//! rename then lost 11 of his 563 saves: no lock helps there, because Studio and Rojo do not take ours (`lab/lost/plain.py`).
//! The undo is `place.rbxl` in the job's folder: we write only onto exactly these bytes.

use crate::answer::{Answer, Verdict};
use crate::folder::{Folder, Home, Save, alike, same_bytes};
use crate::win::{self, Transaction};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::Path;
use std::time::{Duration, Instant};

/// Saves `new` to every target and ends the job with `good`; or ends it with FAIL and touches nothing.
/// Somebody else has ended the job already (`kit stop`): nothing is saved either.
pub fn commit(
    home: &Home,
    job: &Folder,
    new: &Path,
    saves: &[Save],
    good: &Answer,
) -> io::Result<()> {
    let bytes = fs::read(new)?;
    let end = Instant::now() + Duration::from_secs(5);
    let why = loop {
        match once(job, &bytes, saves, good) {
            Ok(None) => return Ok(()),
            Ok(Some(changed)) => {
                let by =
                    who(home, job, changed).map_or("somebody else".into(), |n| format!("j{n}"));
                break format!(
                    "not saved: {by} changed {} since this job copied it",
                    changed.to.display()
                );
            }
            Err(_) if job.has("answer.json") => return Ok(()),
            Err((_, e)) if win::is_held(&e) && Instant::now() < end => {
                std::thread::sleep(Duration::from_millis(20))
            }
            Err((s, e)) => {
                break format!(
                    "not saved: {} can not be written: {e}",
                    s.map_or(job.dir.as_path(), |s| &s.to).display()
                );
            }
        }
    };
    let why = format!("{why}. Your version lies in {}", new.display());
    job.end(&Answer {
        verdict: Verdict::Fail,
        why,
        ..good.clone()
    })
    .map(drop)
}

/// `Some`: this target is not what the job began with. An error names the target it met, or none for the answer itself.
fn once<'a>(
    job: &Folder,
    new: &[u8],
    saves: &'a [Save],
    good: &Answer,
) -> Result<Option<&'a Save>, (Option<&'a Save>, io::Error)> {
    let all = Transaction::new().map_err(|e| (None, e))?;
    let mut open: Vec<(&Save, File)> = Vec::new();
    for s in saves {
        let f = match all.file(&s.to, s.over.is_none()) {
            Ok(f) => f,
            // Gone, or come since the call. A folder that is gone under a new file is an error with a sentence of its own.
            Err(e) if e.kind() == ErrorKind::AlreadyExists => return Ok(Some(s)),
            Err(e) if e.kind() == ErrorKind::NotFound && s.over.is_some() => return Ok(Some(s)),
            Err(e) => return Err((Some(s), e)),
        };
        // From here on nobody else can write there.
        if let Some(copy) = &s.over {
            let copy = File::open(job.path(copy)).map_err(|e| (None, e))?;
            if !same_bytes(&f, &copy).map_err(|e| (Some(s), e))? {
                return Ok(Some(s));
            }
        }
        open.push((s, f));
    }
    let answer = good.to_json().to_string();
    all.file(&job.path("answer.json"), true)
        .and_then(|mut f| f.write_all(answer.as_bytes()))
        .map_err(|e| (None, e))?;
    for (s, mut f) in open {
        over(&mut f, new).map_err(|e| (Some(s), e))?;
    }
    all.commit().map_err(|e| (None, e)).map(|()| None)
}

fn over(f: &mut File, new: &[u8]) -> io::Result<()> {
    use std::io::Seek;
    f.rewind()?;
    f.write_all(new)?;
    f.set_len(new.len() as u64)
}

/// Which job of ours left what lies there now? Asked only after a refusal.
fn who(home: &Home, me: &Folder, s: &Save) -> Option<u32> {
    (1..=home.highest()).rev().filter(|n| *n != me.n).find(|n| {
        let Some((job, call)) = home.job(*n).and_then(|j| Some((j.clone(), j.call().ok()?))) else {
            return false;
        };
        call.saves.iter().any(|x| x.to == s.to)
            && job.answer().is_some_and(|a| a.verdict == Verdict::Ok)
            && alike(&job.path(&call.saved()), &s.to).unwrap_or(false)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::{Call, Made};
    use std::path::PathBuf;

    fn home(name: &str) -> Home {
        let dir = std::env::temp_dir().join(format!("kit-test-save-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Home::at(dir).unwrap()
    }
    fn job(h: &Home, text: &str, target: &Path, over: Option<&str>) -> (Folder, Vec<Save>) {
        let saves = vec![Save {
            to: target.into(),
            over: over.map(|_| "place.rbxl".into()),
        }];
        let call = Call {
            chat: "a".into(),
            cwd: "C:/".into(),
            what: "t".into(),
            nth_place: 0,
            nth_job: 0,
            text: text.into(),
            place: Some(target.into()),
            copy: "place.rbxl".into(),
            saves: saves.clone(),
            title: "t".into(),
            after: None,
        };
        let fill = |d: &Path| {
            fs::write(d.join("place.rbxl"), over.unwrap_or("")).map_err(|e| e.to_string())
        };
        let Ok(Made::New(f)) = h.make(&call, fill) else {
            panic!()
        };
        fs::write(f.path("saved.rbxl"), text).unwrap();
        (f, saves)
    }
    fn run(h: &Home, j: &(Folder, Vec<Save>)) -> Answer {
        commit(
            h,
            &j.0,
            &j.0.path("saved.rbxl"),
            &j.1,
            &Answer::short(Verdict::Ok, ""),
        )
        .unwrap();
        j.0.answer().unwrap()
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
        let no = run(&h, &job(&h, "D's", &t, None));
        assert!(
            no.verdict == Verdict::Fail,
            "a file that came meanwhile is not written over"
        );
        assert_eq!(fs::read_to_string(&t).unwrap(), "his");
        let no = run(&h, &job(&h, "D2", &h.dir.join("gone/new.rbxl"), None));
        assert!(no.why.contains("can not be written"), "{}", no.why);
        let fresh = h.dir.join("new.rbxl");
        assert_eq!(run(&h, &job(&h, "E's", &fresh, None)).verdict, Verdict::Ok);
        assert_eq!(fs::read_to_string(&fresh).unwrap(), "E's");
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

    /// Two targets, a child that saves as fast as it can, killed at random: files and answers always agree.
    /// Red when the transaction is replaced by plain writes, or when Windows drops it.
    #[test]
    #[cfg(windows)]
    fn a_kill_leaves_all_of_it_or_nothing() {
        if let Some(dir) = std::env::var_os("KIT_TEST_SAVER") {
            let (h, mut n) = (Home::at(PathBuf::from(dir)).unwrap(), 0u32);
            let body = |n: u32| format!("{n} ").repeat(20_000);
            let to = |k: &str| h.dir.join(k);
            loop {
                n += 1;
                let mut j = job(&h, &body(n), &to("one"), Some(&body(n - 1)));
                j.1.push(Save {
                    to: to("two"),
                    ..j.1[0].clone()
                });
                assert_eq!(run(&h, &j).verdict, Verdict::Ok);
            }
        }
        let one = |i: u64| {
            let h = home(&format!("kill{i}"));
            for t in ["one", "two"] {
                fs::write(h.dir.join(t), "0 ".repeat(20_000)).unwrap();
            }
            let mut c = std::process::Command::new(std::env::current_exe().unwrap());
            c.args(["a_kill_leaves", "--nocapture"])
                .env("KIT_TEST_SAVER", &h.dir)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            let mut c = c.spawn().unwrap();
            let first = h.dir.join("jobs/1/answer.json");
            while !first.exists() && c.try_wait().unwrap().is_none() {
                std::thread::sleep(Duration::from_millis(1));
            }
            std::thread::sleep(Duration::from_millis(3 + 7 * i));
            c.kill().unwrap();
            c.wait().unwrap();
            let done = (1..)
                .take_while(|n| h.job(*n).is_some_and(|j| j.has("answer.json")))
                .count();
            for t in ["one", "two"] {
                assert!(
                    fs::read_to_string(h.dir.join(t)).unwrap() == format!("{done} ").repeat(20_000),
                    "kill {i}: {done} answers, but {t} says something else"
                );
            }
            assert!(done > 0, "the child never came to a save");
            fs::remove_dir_all(h.dir).unwrap();
        };
        std::thread::scope(|s| {
            for k in 0..4 {
                s.spawn(move || (0..3).for_each(|i| one(i * 4 + k)));
            }
        });
    }
}
