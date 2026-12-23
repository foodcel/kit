//! The program in the background that plays the jobs: `kit hub`, started by a call when none runs.
//!
//! The one idea: it remembers nothing. What is to be done stands in `line/`, what is done in `jobs/*/answer.json`. Killed at any
//! moment, the next one looks into the same folders and goes on; the only thing it repeats is a job without an answer.
//! One thread for each Studio, and the first one decides how many there are.

use crate::answer::{Answer, Verdict};
use crate::folder::{Call, Folder, Home, alike, copy_whole, now_ms};
use crate::job::{self, Kind, Part};
use crate::line::{self, Wait};
use crate::studio::{End, Studio};
use crate::{save, win};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// An empty Studio goes after this time without a job, and with the last one the hub.
const EMPTY: Duration = Duration::from_secs(600);
/// `--@ keep`: a game is held for the next call; shorter when somebody else waits for a Studio.
const HELD: Duration = Duration::from_secs(120);
const HELD_IN_NEED: Duration = Duration::from_secs(30);

struct Hub {
    home: Home,
    state: Mutex<State>,
    /// Rung when the line has changed.
    bell: Condvar,
}

#[derive(Default)]
struct State {
    waiting: Vec<Wait>,
    seats: BTreeMap<usize, Seat>,
    /// No new jobs: a newer kit is installed, or the owner said `pause`.
    closed: Option<&'static str>,
    /// Why no Studio more starts, for those who wait.
    full: String,
    /// The last start of a Studio failed.
    trouble: Option<(String, u64)>,
}

impl State {
    /// The jobs that no Studio plays yet, without those that go on in a game that is held: its own Studio takes them.
    fn open(&self) -> impl Iterator<Item = &Wait> {
        let taken = |w: &Wait| {
            self.seats
                .values()
                .any(|s| s.job.as_ref().is_some_and(|j| j.n == w.n))
        };
        let its = |w: &Wait| w.after.is_some() && self.seats.values().any(|s| s.held == w.after);
        self.waiting.iter().filter(move |w| !taken(w) && !its(w))
    }
}

/// One Studio and its thread, as the others see it.
#[derive(Default)]
struct Seat {
    state: &'static str,
    since: u64,
    job: Option<Wait>,
    held: Option<u32>,
    pid: u32,
    gb: f64,
}

/// Works until there is nothing more to do. `source`: the kit.exe that was called; this is a copy of it, so that installing
/// a new one never meets a file in use. Is it another one some day, this hub ends its jobs and goes, and the next call starts the new.
pub fn run(home: Home, source: &Path) -> Result<(), String> {
    let lock = File::create(home.dir.join("hub.lock")).map_err(|e| format!("hub.lock: {e}"))?;
    let end = Instant::now() + Duration::from_secs(2); // a call that looks whether we live holds it for a moment
    while lock.try_lock().is_err() {
        if Instant::now() > end {
            return Ok(()); // another hub works
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = fs::remove_dir_all(home.dir.join("open"));
    fs::create_dir_all(home.dir.join("open")).map_err(|e| format!("open: {e}"))?;
    Studio::end_leftovers(&home);
    home.sweep();
    let hub = Hub {
        home,
        state: Mutex::default(),
        bell: Condvar::new(),
    };
    std::thread::scope(|s| hub.lead(s, source));
    Ok(())
}

impl Hub {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner()) // a thread that fell leaves whole lines behind
    }

    /// The first thread: reads the line, starts Studios, writes `now.json`.
    fn lead<'s>(&'s self, threads: &'s std::thread::Scope<'s, '_>, source: &Path) {
        let (mine, mut next) = (stamp(source), 0);
        let (mut told, mut busy, mut calm) = (Instant::now(), Instant::now(), Instant::now());
        let mut line = vec![];
        loop {
            let now = self.home.line();
            let news =
                (now != line).then(|| self.home.waiting().iter().map(wait).collect::<Vec<Wait>>());
            line = now;
            let mut st = self.state();
            st.closed = if stamp(source) != mine {
                Some("a new kit takes over")
            } else {
                self.home
                    .dir
                    .join("pause")
                    .exists()
                    .then_some("the owner has paused kit")
            };
            if let Some(waiting) = news {
                st.waiting = waiting;
                self.bell.notify_all();
            }
            let waits = st.open().count();
            let free = st
                .seats
                .values()
                .filter(|s| s.job.is_none() && s.held.is_none())
                .count();
            if waits > 0 || !st.seats.is_empty() {
                busy = Instant::now();
            }
            if st.closed.is_none() && waits > free && Instant::now() > calm {
                let (ram, promise) = win::memory();
                let ours: Vec<f64> = st.seats.values().map(|s| s.gb).collect();
                match line::room(ram, promise, &ours) {
                    Ok(()) => {
                        next += 1;
                        st.full.clear();
                        st.seats.insert(
                            next,
                            Seat {
                                state: "starts",
                                since: now_ms(),
                                ..Seat::default()
                            },
                        );
                        threads.spawn(move || self.seat(next));
                    }
                    Err(why) => st.full = why,
                }
                // After a failed start the next one waits: an hour without Roblox is no reason for a thousand starts.
                calm = Instant::now()
                    + Duration::from_millis(if st.trouble.is_some() { 5000 } else { 50 });
            }
            let over = st.seats.is_empty()
                && (st.closed == Some("a new kit takes over") || busy.elapsed() > EMPTY);
            if over || told.elapsed() > Duration::from_secs(1) {
                told = Instant::now();
                self.tell(&st);
            }
            drop(st);
            if over {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The thread of one Studio, from its start to its end.
    fn seat(&self, id: usize) {
        let seat = Chair { hub: self, id }; // whatever happens below, its job is free again and the seat is gone
        let mut studio = match Studio::start(&self.home) {
            Ok(s) => s,
            Err(e) => return self.state().trouble = Some((e, now_ms())),
        };
        self.state().trouble = None;
        let _ = seat.work(&mut studio); // why it is of no more use stands in the job it was playing
        studio.end();
    }

    fn tell(&self, st: &State) {
        let studio = |s: &Seat| json!({"pid": s.pid, "state": s.state, "job": s.job.as_ref().map(|j| j.n).or(s.held), "since": s.since, "gb": s.gb});
        let why = st.closed.unwrap_or(if st.full.is_empty() {
            "its Studio starts"
        } else {
            &st.full
        });
        let waiting: Vec<Value> = st.open().map(|w| json!({"job": w.n, "why": why})).collect();
        let trouble: Vec<Value> = st
            .trouble
            .iter()
            .map(|(say, at)| json!({"what": "studio", "say": say, "since": at}))
            .collect();
        let exe = std::env::current_exe().unwrap_or_default();
        let now = json!({"at": now_ms(), "pid": std::process::id(), "exe": exe, "studios": st.seats.values().map(studio).collect::<Vec<_>>(),
                         "waiting": waiting, "trouble": trouble});
        let (new, file) = (
            self.home.dir.join("now.new"),
            self.home.dir.join("now.json"),
        );
        let _ = fs::write(&new, now.to_string()).and_then(|()| fs::rename(&new, &file)); // somebody reads it just now: in a second again
    }
}

struct Chair<'a> {
    hub: &'a Hub,
    id: usize,
}

impl Drop for Chair<'_> {
    fn drop(&mut self) {
        self.hub.state().seats.remove(&self.id);
        self.hub.bell.notify_all();
    }
}

impl Chair<'_> {
    fn set(&self, change: impl FnOnce(&mut Seat)) {
        if let Some(s) = self.hub.state().seats.get_mut(&self.id) {
            change(s);
        }
    }
    fn is(&self, state: &'static str) {
        self.set(|s| (s.state, s.since) = (state, now_ms()));
    }

    /// Job after job until this Studio is of no more use (an error) or not needed any more.
    fn work(&self, studio: &mut Studio) -> Result<(), String> {
        let mut last: Option<PathBuf> = None; // the untouched copy of the job before
        let mut ready = false; // a fresh copy of it lies open already
        let (mut held, mut free) = (None, Instant::now());
        self.set(|s| s.pid = studio.pid());
        self.is("empty");
        loop {
            let gb = studio.gb();
            self.set(|s| (s.gb, s.held) = (gb, held));
            let Some(job) = self.take(held) else {
                let st = self.hub.state();
                let (closed, need) = (st.closed.is_some(), st.open().next().is_some());
                if held.is_some()
                    && (closed || free.elapsed() > if need { HELD_IN_NEED } else { HELD })
                {
                    drop(st);
                    held = None;
                    self.close(studio)?;
                } else if held.is_none() && (closed || free.elapsed() > EMPTY) {
                    return Ok(());
                } else if let (None, false, false, Some(place)) = (held, ready, need, &last) {
                    drop(st);
                    // Nobody waits, so the last place is opened again: the next call is mostly about the same one.
                    studio.open(&self.fresh(place)?)?;
                    ready = true;
                    self.is("ready");
                } else {
                    let nap = Duration::from_millis(if need { 10 } else { 200 });
                    drop(self.hub.bell.wait_timeout(st, nap));
                }
                continue;
            };
            let Some(call) = self.begin(&job)? else {
                self.set(|s| s.job = None);
                continue;
            };
            let began = now_ms();
            let place = job.path(&call.copy);
            if held.is_none() {
                let same = ready
                    && last
                        .as_ref()
                        .is_some_and(|l| alike(l, &place).unwrap_or(false));
                if ready && !same {
                    self.close(studio)?;
                }
                if !same {
                    self.is("opens");
                    let opened = self.fresh(&place).and_then(|copy| studio.open(&copy));
                    opened.map_err(|why| died(&job, why))?;
                }
            }
            ready = false;
            self.is("plays");
            let on = self
                .play(studio, &job, &call, held.is_some(), began)
                .map_err(|why| died(&job, why))?;
            held = on.then_some(job.n);
            (last, free) = (Some(place), Instant::now());
            self.set(|s| s.job = None);
            if held.is_none() {
                self.close(studio)?;
            } else {
                self.is("held");
            }
        }
    }

    /// The next job for this Studio; from here on it is ours alone.
    fn take(&self, held: Option<u32>) -> Option<Folder> {
        let mut st = self.hub.state();
        if st.closed.is_some() {
            return None;
        }
        let taken: Vec<&Wait> = st.seats.values().filter_map(|s| s.job.as_ref()).collect();
        let open: Vec<Wait> = st
            .waiting
            .iter()
            .filter(|w| !taken.iter().any(|t| t.n == w.n))
            .cloned()
            .collect();
        let others: Vec<u32> = st.seats.values().filter_map(|s| s.held).collect();
        let chats: Vec<String> = taken.iter().map(|t| t.chat.clone()).collect();
        let w = open[line::next(&open, held, &others, &chats)?].clone();
        // The list is some milliseconds old: it may have got its answer since.
        let job = self.hub.home.job(w.n).filter(|j| !j.has("answer.json"));
        let job = job.or_else(|| {
            st.waiting.retain(|x| x.n != w.n);
            None
        })?;
        st.seats.get_mut(&self.id)?.job = Some(w);
        Some(job)
    }

    /// A copy of the untouched copy, under a name nobody else has: Studio writes into what it opens.
    fn fresh(&self, place: &Path) -> Result<PathBuf, String> {
        let end = place.extension().unwrap_or_default().to_string_lossy();
        let name = format!("{}-{}-{}.{end}", std::process::id(), self.id, now_ms());
        let to = self.hub.home.dir.join("open").join(name);
        copy_whole(place, &to).map(|()| to)
    }

    fn close(&self, studio: &mut Studio) -> Result<(), String> {
        self.is("closes");
        studio.close()?;
        self.is("empty");
        Ok(())
    }

    /// One letter more in `tries`, and off it goes. `None`: this job must not begin once more, and has its answer.
    fn begin(&self, job: &Folder) -> Result<Option<Call>, String> {
        let (tries, files) = (job.tries(), "Your files are as before");
        let call = job.call();
        let why = if let Err(e) = &call {
            format!("the job's own folder can not be read: {e}")
        } else if tries > 0 && job.has("once") {
            format!(
                "Studio or kit ended after this job had begun something that must not run twice (web, cloud, publish): it may have happened. {files}"
            )
        } else if tries >= 3 {
            let died = fs::read_to_string(job.path("died")).unwrap_or_default();
            format!(
                "Studio failed three times: {}. {files}",
                died.trim().replace('\n', "; ")
            )
        } else {
            job.begin()
                .map_err(|e| format!("{}: {e}", job.dir.display()))?;
            return Ok(call.ok());
        };
        self.end(job, &Answer::short(Verdict::Broken, why), 0)?;
        Ok(None)
    }

    /// Plays one job in the open place, or in the game that is held. `true`: its game is held now. An error: this Studio is of no more use,
    /// and the job, still without an answer, goes to another one.
    fn play(
        &self,
        studio: &mut Studio,
        job: &Folder,
        call: &Call,
        goes_on: bool,
        began: u64,
    ) -> Result<bool, String> {
        let mut parts = if goes_on {
            vec![]
        } else {
            earlier_parts(&self.hub.home, call)?
        };
        let before = parts.len();
        parts.append(&mut own_parts(call)?);
        let (mut answer, saved, held) = match studio.play(job, &parts) {
            End::Dead(why) => return Err(why),
            End::Done {
                answer,
                saved,
                held,
            } => (answer, saved, held),
        };
        answer.parts.retain(|p| p.n > before);
        if answer.verdict != Verdict::Ok || call.saves.is_empty() {
            self.end(job, &answer, began)?;
        } else if saved.is_some() {
            let done = save::commit(&self.hub.home, job, &call.saves, &answer);
            done.map_err(|e| format!("{}: {e}", job.dir.display()))?;
            self.log(job, began);
        } else {
            return Err("all parts passed, but Studio gave no file to save".into());
        }
        Ok(held)
    }

    fn end(&self, job: &Folder, answer: &Answer, began: u64) -> Result<(), String> {
        job.end(answer)
            .map_err(|e| format!("{}: {e}", job.dir.display()))?;
        self.log(job, began);
        Ok(())
    }

    /// The answer is out: the promise is kept. One line for the board.
    fn log(&self, job: &Folder, began: u64) {
        self.hub.home.off_the_line(job.n);
        let (Some(a), Ok(c)) = (job.answer(), job.call()) else {
            return;
        };
        let verdict = if a.why == STOPPED {
            "STOPPED"
        } else {
            a.verdict.word()
        };
        let gb = self.hub.state().seats.get(&self.id).map(|s| s.gb);
        let line = json!({"job": job.n, "chat": c.chat, "cwd": c.cwd, "title": c.title, "place": c.what, "verdict": verdict, "why": a.why, "sent": c.sent,
                          "began": began, "ended": now_ms(), "tries": job.tries(), "gb": gb, "saved": c.saves.first().filter(|_| a.verdict == Verdict::Ok).map(|s| &s.to)});
        let day = self.hub.home.dir.join("days").join(win::today() + ".jsonl");
        // One write of a whole line, so two threads do not mix.
        let _ = OpenOptions::new()
            .append(true)
            .create(true)
            .open(day)
            .and_then(|mut f| f.write_all(format!("{line}\n").as_bytes()));
    }
}

/// The reason in the answer of `kit stop`.
pub const STOPPED: &str = "stopped";

/// What the line has to know. A job whose folder can not be read stays in it, too: the Studio that takes it says so.
fn wait(job: &Folder) -> Wait {
    let c = job.call().unwrap_or_default();
    Wait {
        n: job.n,
        chat: c.chat,
        after: c.after,
    }
}

/// Written down for the answer of a job that fails three times.
fn died(job: &Folder, why: String) -> String {
    let file = OpenOptions::new()
        .append(true)
        .create(true)
        .open(job.path("died"));
    let _ = file.and_then(|mut f| writeln!(f, "{why}"));
    why
}

fn own_parts(call: &Call) -> Result<Vec<Part>, String> {
    let mut all = job::read(&call.text)?;
    if call.nth_job >= all.len() {
        return Err(format!("its text has no job {}", call.nth_job + 1));
    }
    Ok(all.swap_remove(call.nth_job).parts)
}

/// `kit do j812`, and the game of j812 is gone: what ran in j812 runs once more before the new parts. Nothing of it saves or
/// goes out a second time, and an error that was there the first time stops nothing now.
fn earlier_parts(home: &Home, call: &Call) -> Result<Vec<Part>, String> {
    let Some(n) = call.after else {
        return Ok(vec![]);
    };
    let old = home
        .job(n)
        .ok_or(format!("j{n} is gone: jobs stay three days"))?;
    let (ran, call) = (old.answer().map_or(0, |a| a.parts.len()), old.call()?);
    let mut all = earlier_parts(home, &call)?;
    let again = |p: &Part| {
        !matches!(
            p.kind,
            Kind::Save { .. } | Kind::Publish { .. } | Kind::Cloud { .. } | Kind::Keep
        )
    };
    let own = own_parts(&call)?.into_iter().take(ran).filter(again);
    all.extend(own.map(|p| Part { go_on: true, ..p }));
    Ok(all)
}

/// Another file at the same path has another stamp.
fn stamp(file: &Path) -> Option<(u64, std::time::SystemTime)> {
    let m = fs::metadata(file).ok()?;
    Some((m.len(), m.modified().ok()?))
}
