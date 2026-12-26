//! The end of a job that keeps something: files are written, made or taken away, and `answer.json` appears, all in one move.
//! Called by `hub.rs` when every part has passed: `--@ save` is one such file, `--@ pull` many.
//!
//! The one idea: one Windows transaction holds every target, compares it with the copy the job began with, writes over it and
//! makes the answer. Killed anywhere, nothing has happened or all of it, so there is nothing to repair afterwards. Measured with
//! 480 kills beside a second program that saved into the same file all the time: nothing of his was gone. To look first and
//! rename then lost 11 of his 563 saves: no lock helps there, because Studio and Rojo do not take ours (`lab/lost/plain.py`).
//! The undo is the `old` copy in the job's folder: we write only onto exactly these bytes.

use crate::answer::{Answer, Verdict};
use crate::folder::{Folder, Home, Write, alike, copied, same_bytes};
use crate::win::{self, Transaction};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read as _, Seek, Write as _};
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// Does all of `files` and ends the job with `good`; or ends it with FAIL and touches nothing.
/// Has somebody else ended the job already (`kit stop`), nothing is touched either.
pub fn commit(home: &Home, job: &Folder, files: &[Write], good: &Answer) -> io::Result<()> {
    let end = Instant::now() + Duration::from_secs(5);
    let why = loop {
        match attempt(home, job, files, good) {
            Ok(()) => return Ok(()),
            Err(_) if job.has("answer.json") => return Ok(()),
            Err(No::Held(_)) if Instant::now() < end => sleep(Duration::from_millis(20)),
            Err(No::Held(why) | No::Refused(why)) => break why,
            // This takes a while, and nobody waits for it: the transaction is gone already.
            Err(No::Changed(w)) => {
                let by = who(home, job, w).map_or("somebody else".into(), |n| format!("j{n}"));
                break format!("{by} changed {} since this job copied it", w.to.display());
            }
        }
    };
    let ours = match files {
        [Write { new: Some(new), .. }] => job.dir.join(new),
        _ => job.dir.clone(),
    };
    let mut why = format!("not saved: {why}. Your version lies in {}", ours.display());
    if let Some(once) = job.once() {
        why += &format!(". Do not send all of it again, this has happened already: {once}");
    }
    let answer = Answer { verdict: Verdict::Fail, why, ..good.clone() };
    job.end(&answer).map(drop)
}

pub fn read_only(file: &Path) -> bool {
    fs::metadata(file).is_ok_and(|m| m.is_file() && m.permissions().readonly())
}

/// Why nothing has happened. `Held`: somebody has the file in his hand just now, so try again.
enum No<'a> {
    Held(String),
    Refused(String),
    Changed(&'a Write),
}

fn attempt<'a>(home: &Home, job: &Folder, files: &'a [Write], good: &Answer) -> Result<(), No<'a>> {
    let refused = |path: &Path, e: io::Error| match read_only(path) {
        true => No::Refused(format!("{} is read-only", path.display())),
        false => {
            let why = format!("{} can not be written: {e}", path.display());
            if win::is_held(&e) { No::Held(why) } else { No::Refused(why) }
        }
    };
    let own = |e| refused(&job.dir, e);
    let all = Transaction::new().map_err(own)?;
    let mut open = Vec::new();
    for w in files {
        let at = |e| refused(&w.to, e);
        if w.old.is_none() {
            all.folders_for(&w.to).map_err(at)?;
        }
        let f = all.file(&w.to, w.old.is_none()).map_err(|e| match e.kind() {
            ErrorKind::AlreadyExists => No::Changed(w),
            ErrorKind::NotFound if w.old.is_some() => No::Changed(w),
            _ => at(e),
        })?;
        // From here on nobody else can write there.
        if let Some(old) = &w.old {
            let old = File::open(job.dir.join(old)).map_err(own)?;
            if !copied(home, &old, &f) && !same_bytes(&f, &old).map_err(at)? {
                return Err(No::Changed(w));
            }
        }
        open.push((w, f));
    }
    let answer = serde_json::to_vec(good).map_err(|e| own(e.into()))?;
    let made = all.file(&job.path("answer.json"), true);
    made.and_then(|mut f| f.write_all(&answer)).map_err(own)?;
    for (w, mut f) in open {
        let done = match &w.new {
            Some(new) => fs::read(job.dir.join(new)).and_then(|b| over(&mut f, &b)),
            None => all.delete(&w.to),
        };
        done.map_err(|e| refused(&w.to, e))?;
    }
    all.commit().map_err(own)
}

/// One file that belongs to no job, by the same idea: `new` goes only onto exactly `old` (`None`: there is none yet), or nothing happens.
pub fn put(file: &Path, old: Option<&[u8]>, new: &[u8]) -> io::Result<()> {
    let one = Transaction::new()?;
    let mut f = one.file(file, old.is_none())?;
    // From here on nobody else can write there.
    let mut now = Vec::new();
    f.read_to_end(&mut now)?;
    if now != old.unwrap_or_default() {
        return Err(io::Error::other("somebody has changed it just now"));
    }
    over(&mut f, new)?;
    drop(f);
    one.commit()
}

fn over(f: &mut File, new: &[u8]) -> io::Result<()> {
    f.rewind()?;
    f.write_all(new)?;
    f.set_len(new.len() as u64)
}

/// Which job of ours left what lies there now? Asked only after a refusal.
fn who(home: &Home, me: &Folder, w: &Write) -> Option<u32> {
    let left = |job: &Folder| {
        let same = |new: &Path| alike(&job.dir.join(new), &w.to).unwrap_or(false);
        let it = |x: &Write| x.to == w.to && x.new.as_deref().is_some_and(same);
        job.n != me.n
            && job.answer().is_some_and(|a| a.verdict == Verdict::Ok)
            && job.call().is_ok_and(|c| c.saves.iter().any(it))
    };
    (1..=home.highest()).rev().take(1000).filter_map(|n| home.job(n)).find(left).map(|j| j.n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::{Call, tests::home};

    /// Red when a job loses its save because somebody had the file in his hand for a moment. A transaction that Windows has dropped is the same
    /// to it (`win::is_held`).
    #[test]
    fn a_save_waits_for_who_holds_the_file() {
        use std::os::windows::fs::OpenOptionsExt;
        let h = home("wait");
        let town = h.dir.join("town");
        fs::write(&town, "old").unwrap();
        let j = job(&h, "new", &town, Some("old"));
        let his = File::options().read(true).share_mode(0).open(&town).unwrap();
        std::thread::scope(|s| {
            s.spawn(move || {
                sleep(Duration::from_millis(200));
                drop(his);
            });
            assert_eq!(run(&h, &j).why, "");
        });
        assert_eq!(fs::read_to_string(&town).unwrap(), "new");
        let _ = fs::remove_dir_all(&h.dir);
    }

    /// Red when a file of no job is written over though somebody has changed or made it since it was read, or when a folder that has gone comes back.
    #[test]
    fn one_file_goes_only_onto_what_was_read() {
        let h = home("put");
        let f = h.dir.join("one.json");
        let read = || fs::read_to_string(&f).unwrap();
        put(&f, None, b"the first").unwrap();
        assert!(put(&f, None, b"mine").is_err(), "somebody has made it");
        fs::write(&f, "his").unwrap();
        assert!(put(&f, Some(b"the first"), b"mine").is_err(), "somebody has changed it");
        assert_eq!(read(), "his");
        put(&f, Some(b"his"), b"2").unwrap();
        assert_eq!(read(), "2");
        let gone = h.dir.join("gone");
        assert!(put(&gone.join("one.json"), None, b"mine").is_err());
        assert!(!gone.exists());
        let _ = fs::remove_dir_all(&h.dir);
    }

    /// A job that puts `text` to `target`, where it has seen `old`.
    fn job(h: &Home, text: &str, target: &Path, old: Option<&str>) -> (Folder, Vec<Write>) {
        let (was, new) = (old.map(|_| "place.rbxl".into()), Some("saved.rbxl".into()));
        let saves = vec![Write { to: target.into(), old: was, new }];
        let call = Call {
            text: text.into(),
            place: Some(target.into()),
            copy: "place.rbxl".into(),
            saves: saves.clone(),
            ..Call::default()
        };
        let f = h.new_folder().unwrap();
        fs::write(f.path("place.rbxl"), old.unwrap_or("")).unwrap();
        h.make(&call, &f).unwrap();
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
        let old = Some("old and long");
        fs::write(&t, "old and long").unwrap();
        let (a, b) = (job(&h, "A's", &t, old), job(&h, "B's", &t, old));
        assert_eq!(run(&h, &a).verdict, Verdict::Ok);
        assert_eq!(fs::read_to_string(&t).unwrap(), "A's");
        let refused = |j: &(Folder, Vec<Write>), words: &str| {
            let no = run(&h, j);
            assert!(no.verdict == Verdict::Fail && no.why.contains(words), "{}", no.why);
        };
        refused(&b, &format!("j{} changed", a.0.n));
        fs::write(&t, "his").unwrap();
        let c = job(&h, "C's", &t, Some("A's"));
        refused(&c, "somebody else changed");
        refused(&c, "saved.rbxl");
        refused(&job(&h, "D's", &t, None), "changed"); // a file that came meanwhile is not written over
        assert_eq!(fs::read_to_string(&t).unwrap(), "his");
        refused(&job(&h, "E's", &t.join("in a file.rbxl"), None), "can not be written");
        // Sent once more as a whole, it would reach the web twice
        let f = job(&h, "F's", &t, Some("A's"));
        f.0.mark("once", "line 3: version 7 is live\n").unwrap();
        refused(
            &f,
            "Do not send all of it again, this has happened already: line 3: version 7 is live",
        );
        assert!(!run(&h, &c).why.contains("again"));
    }

    /// Red when a refused save holds the file while it looks who has changed it: here that takes a second, for one answer is cut short.
    #[test]
    fn a_refused_save_is_in_nobodys_way() {
        let h = home("way");
        let t = h.dir.join("Town.rbxl");
        fs::write(&t, "his").unwrap();
        fs::write(h.new_folder().unwrap().path("answer.json"), "{").unwrap();
        let j = job(&h, "ours", &t, Some("old"));
        std::thread::scope(|s| {
            let ours = s.spawn(|| run(&h, &j));
            sleep(Duration::from_millis(400));
            fs::write(&t, "his next").unwrap();
            assert!(!ours.is_finished(), "it looked for less than 0.4 s: this proves nothing");
            assert!(ours.join().unwrap().why.contains("somebody else changed"));
        });
    }

    /// What a pull does: one file changed, two made in folders that are not there yet, one taken away. All or nothing.
    #[test]
    fn many_files_are_one_move() {
        let h = home("many");
        let (a, b, new) = (h.dir.join("a"), h.dir.join("b"), h.dir.join("x/y/new"));
        let pull = |text: &str| {
            let mut j = job(&h, text, &a, Some("old"));
            let one = j.1[0].clone();
            j.1.push(Write { to: b.clone(), new: None, ..one.clone() });
            j.1.push(Write { to: new.clone(), old: None, ..one.clone() });
            j.1.push(Write { to: new.with_file_name("new2"), old: None, ..one });
            run(&h, &j)
        };
        let now = || (fs::read_to_string(&a).unwrap(), b.exists(), fs::read_to_string(&new).ok());
        for f in [&a, &b] {
            fs::write(f, "old").unwrap();
        }
        fs::write(h.dir.join("x"), "").unwrap(); // a file: no folder can be made there
        assert_eq!(pull("ours").verdict, Verdict::Fail);
        assert_eq!(now(), ("old".into(), true, None));
        fs::remove_file(h.dir.join("x")).unwrap();
        assert_eq!(pull("ours 2").why, "");
        assert_eq!(now(), ("ours 2".into(), false, Some("ours 2".into())));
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
        assert!(!j.0.end(&Answer::short(Verdict::Ok, "")).unwrap(), "the first answer stands");
    }

    /// Between our look and our write nobody gets in, whichever way he saves. Red when `file` opens without the transaction.
    #[test]
    fn nobody_else_can_save_while_we_hold_the_file() {
        let h = home("hold");
        let (t, his) = (h.dir.join("t"), h.dir.join("his"));
        fs::write(&t, "old").unwrap();
        fs::write(&his, "his").unwrap();
        let all = Transaction::new().unwrap();
        let f = all.file(&t, false).unwrap();
        let refused = [fs::write(&t, "his"), fs::rename(&his, &t), fs::remove_file(&t)];
        assert!(refused.iter().all(|r| r.is_err()), "{refused:?}");
        assert_eq!(fs::read_to_string(&t).unwrap(), "old", "and readers are not disturbed");
        drop((f, all));
        fs::rename(&his, &t).unwrap();
    }

    /// Two targets, a child that saves as fast as it can, killed at random: files and answers always agree.
    /// Red when the transaction is replaced by plain writes, or when Windows drops it.
    #[test]
    fn a_kill_leaves_all_of_it_or_nothing() {
        let body = |n: usize| format!("{n} ").repeat(20_000);
        if let Some(dir) = std::env::var_os("KIT_TEST_SAVER") {
            let h = Home::at(dir.into()).unwrap();
            for n in 1.. {
                let mut j = job(&h, &body(n), &h.dir.join("one"), Some(&body(n - 1)));
                j.1.push(Write { to: h.dir.join("two"), ..j.1[0].clone() });
                assert_eq!(run(&h, &j).verdict, Verdict::Ok);
            }
        }
        let one = |i: u64| {
            let h = home(&format!("kill{i}"));
            for t in ["one", "two"] {
                fs::write(h.dir.join(t), body(0)).unwrap();
            }
            let mut c = std::process::Command::new(std::env::current_exe().unwrap());
            c.args(["a_kill_leaves", "--nocapture"]).env("KIT_TEST_SAVER", &h.dir);
            let quiet = std::process::Stdio::null;
            let mut c = c.stdout(quiet()).stderr(quiet()).spawn().unwrap();
            let first = h.dir.join("jobs/1/answer.json");
            while !first.exists() && c.try_wait().unwrap().is_none() {
                sleep(Duration::from_millis(1));
            }
            sleep(Duration::from_millis(3 + 7 * i));
            c.kill().unwrap();
            c.wait().unwrap();
            let ended = |n: &u32| h.job(*n).is_some_and(|j| j.has("answer.json"));
            let done = (1..).take_while(ended).count();
            assert!(done > 0, "the child never came to a save");
            for t in ["one", "two"] {
                let same = fs::read_to_string(h.dir.join(t)).unwrap() == body(done);
                assert!(same, "kill {i}: {done} answers, but {t} says something else");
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
