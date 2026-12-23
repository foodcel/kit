//! The program in the background that plays the jobs: `kit hub`, started by a call when none runs.
//!
//! The one idea: it remembers nothing. What is to be done stands in `line/`, what is done in `jobs/*/answer.json`. Killed at any
//! moment, the next one looks into the same folders and goes on; the only thing it repeats is a job without an answer.
//! One thread for each Studio, one for each job that needs none, and the first one decides how many Studios there are.

use crate::answer::{Answer, Verdict};
use crate::finish::{asks, finish, note, so_far, takes_time};
use crate::folder::{Call, Folder, Home, alike, now_ms};
use crate::job::{self, Kind, Part, starts};
use crate::line::{self, Desk, Sizes, Wait};
use crate::place;
use crate::play::{End, of_the_hub};
use crate::studio::{self, Studio};
use crate::surfaces;
use crate::win::{self, Program};
use crate::window;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{Scope, sleep};
use std::time::{Duration, Instant};

/// An empty Studio goes after this time without a job, and with the last one the hub.
const EMPTY: Duration = Duration::from_secs(600);
/// `--@ keep`: a game is held for the next call. Does somebody else wait for a Studio, then only as long as its job took (after that it
/// is cheaper to play it once more), but time enough to look at a picture.
const HELD: Duration = Duration::from_secs(120);
const HELD_IN_NEED: Duration = Duration::from_secs(30);
/// A job that found no room for so long is not passed any more by smaller ones.
const PASSED: u64 = 120_000;
/// The reason in the answer of `kit stop`.
pub const STOPPED: &str = "stopped";
const NEW_KIT: &str = "a new kit takes over";
const DISK: &str = "less than 5 GB are free on the drive with kit's folder, so no job begins";
/// Nobody can sign in then, and each try would leave one more Studio hanging in its sign-in: no start until it answers.
const AWAY: &str = "Roblox does not answer from this PC";
/// All jobs together may take so much of the disk, and so much stays free for others.
const MOST_GB: u64 = 20;

struct Hub {
    home: Home,
    state: Mutex<State>,
    /// Rung when the line has changed.
    bell: Condvar,
    /// Places we have looked at, and what Studio may see of each: see `quiet`.
    quiets: Mutex<Vec<(PathBuf, PathBuf)>>,
}

#[derive(Default)]
struct State {
    /// The jobs without an answer that need a Studio.
    waiting: Vec<Wait>,
    /// What each of them asks of the PC.
    sorts: BTreeMap<u32, MemoryKey>,
    /// Jobs that need no Studio any more: each gets a thread of its own. `true`: it has it.
    apart: BTreeMap<u32, bool>,
    seats: BTreeMap<usize, Seat>,
    /// When the last job of each chat was taken.
    served: HashMap<String, u64>,
    sizes: Sizes,
    /// No new jobs: a newer kit is installed, or the owner said `pause`.
    closed: Option<&'static str>,
    /// Why no job more begins, for those who wait.
    full: String,
    /// How often a Studio has tried to send something to the owner's account by itself. It never should (F271).
    uploads: u32,
    /// The last start of a Studio failed, and when.
    trouble: Option<(String, u64)>,
    /// A thread asks whether Roblox answers.
    asks: bool,
}

/// Place, world, players, with a picture: what the line learns sizes by.
type MemoryKey = (String, &'static str, u64, bool);

impl State {
    fn away(&self) -> bool {
        self.trouble.as_ref().is_some_and(|(say, _)| say == AWAY)
    }
    /// The jobs that no Studio plays yet, without those that go on in a game that is held: its own Studio takes them.
    fn open(&self) -> Vec<Wait> {
        let taken =
            |w: &Wait| self.seats.values().any(|s| s.job.as_ref().is_some_and(|j| j.n == w.n));
        let its = |w: &Wait| w.after.is_some() && self.seats.values().any(|s| s.held == w.after);
        self.waiting.iter().filter(|w| !taken(w) && !its(w)).cloned().collect()
    }
    /// It needs a Studio with a window: one of its own, that comes and goes with it.
    fn has_window(&self, w: &Wait) -> bool {
        self.sorts.get(&w.n).is_some_and(|(_, world, ..)| *world == "window")
    }
    fn needs(&self, w: &Wait) -> f64 {
        self.sorts.get(&w.n).map_or(0.0, |(place, world, players, picture)| {
            self.sizes.need(place, world, *players, *picture)
        })
    }
    /// The job for this Studio, or for a new one: that is for those who find no empty one, and for a window. A job that finds no room is passed by those that do; but one that would fit beside nobody
    /// and has waited long enough is passed no more.
    fn pick(&mut self, id: Option<usize>, (free, promise): (f64, f64)) -> Option<Wait> {
        let taken =
            |w: &Wait| self.seats.values().any(|s| s.job.as_ref().is_some_and(|j| j.n == w.n));
        let empty = self.seats.values().filter(|s| s.job.is_none() && s.held.is_none()).count();
        let more = self.open().iter().filter(|w| !self.has_window(w)).count() > empty;
        let ours = |w: &&Wait| !taken(w) && (id.is_some() || more || self.has_window(w));
        let mut open: Vec<Wait> = self.waiting.iter().filter(ours).cloned().collect();
        if open.is_empty() {
            return None; // `full` still says why the others wait
        }
        let desk = |s: &Seat| Desk {
            held: s.held,
            place: s.place.clone(),
            chat: s.job.as_ref().map(|j| j.chat.clone()),
        };
        let me = id.and_then(|id| self.seats.get(&id));
        let (desk_of_me, holds) = me.map_or((Desk::default(), 0.0), |s| (desk(s), s.gb));
        let others = || self.seats.iter().filter(|(k, _)| Some(**k) != id).map(|(_, s)| s);
        let desks: Vec<Desk> = others().map(desk).collect();
        let works = |s: &&Seat| s.job.is_some() || s.state == "starts";
        let at_work: Vec<_> = others().filter(works).map(|s| (s.gb, s.needs)).collect();
        let ours: f64 = at_work.iter().map(|(holds, _)| holds).sum();
        let (mut full, mut found) = (String::new(), None);
        while let Some(i) =
            line::next(&open, &desk_of_me, &desks, |c| self.served.get(c).copied().unwrap_or(0))
        {
            let w = open.remove(i);
            let needs = self.needs(&w);
            let not_here = id.is_some() && self.has_window(&w);
            let holds = if not_here { 0.0 } else { holds };
            match line::room(free, promise, &at_work, holds, needs) {
                Err(why) if desk_of_me.held.is_none() => {
                    let alone = line::room(free + ours, promise + ours, &[], holds, needs).is_ok();
                    let long = now_ms().saturating_sub(w.sent) > PASSED;
                    if full.is_empty() || alone && long {
                        full = why;
                    }
                    if alone && long {
                        break;
                    }
                }
                _ if not_here => {} // the first thread starts one for it
                _ => {
                    found = Some(w); // a held game has its memory already
                    break;
                }
            }
        }
        self.full = full;
        found
    }
}

/// One Studio and its thread, as the others see it.
#[derive(Default)]
struct Seat {
    state: &'static str,
    since: u64,
    job: Option<Wait>,
    held: Option<u32>,
    /// `Wait::place` of what lies open there, unchanged.
    place: String,
    studio: Option<Arc<Program>>,
    needs: f64,
    gb: f64,
    /// The most it held in this job.
    most: f64,
    /// Seconds of a processor since its start, and processors it burns now.
    cpu: f64,
    burns: f64,
}

/// Works until there is nothing more to do. `source`: the kit.exe that was called; this is a copy of it, so that installing
/// a new one never meets a file in use. Is it another one some day, this hub ends its jobs and goes, and the next call starts the new.
pub fn run(home: Home, source: &Path) -> Result<(), String> {
    let lock = win::lock_file(&home.dir.join("hub.lock")).map_err(|e| format!("hub.lock: {e}"))?;
    let end = Instant::now() + Duration::from_secs(2); // a call that looks whether we live holds it for a moment
    while lock.try_lock().is_err() {
        if Instant::now() > end {
            return Ok(()); // another hub works
        }
        sleep(Duration::from_millis(10));
    }
    // Nobody sees what we say. A thread of ours that falls leaves its last words here, and its job gets another try.
    let words = home.dir.join("hub.log");
    std::panic::set_hook(Box::new(move |fall| {
        let file = OpenOptions::new().append(true).create(true).open(&words);
        let _ = file.and_then(|mut f| writeln!(f, "{} {fall}", win::today()));
    }));
    studio::clean(&home);
    fs::create_dir_all(home.dir.join("open")).map_err(|e| format!("open: {e}"))?;
    let hub = Hub { home, state: Mutex::default(), bell: Condvar::new(), quiets: Mutex::default() };
    let new_kit = std::thread::scope(|threads| hub.lead(threads, source));
    drop(lock);
    if new_kit && !hub.home.line().is_empty() {
        return crate::wake(&hub.home, Some(source)); // those who wait shall not wait for the next call of anybody
    }
    Ok(())
}

impl Hub {
    /// Everything of ours that is of no more use goes: half a minute after the start, at once when the disk is full, and every ten minutes.
    fn sweep(&self) {
        let dir = &self.home.dir;
        let held: Vec<u32> = self.state().seats.values().filter_map(|s| s.held).collect();
        self.home.sweep(&held, MOST_GB << 30, || win::disk(dir) < MOST_GB as f64);
        studio::old_versions(&self.home);
        let mine = std::env::current_exe().unwrap_or_default();
        let files = |d: &Path| {
            fs::read_dir(d)
                .into_iter()
                .flatten()
                .flatten()
                .map(|f| (f.path(), f.file_name().to_string_lossy().into_owned()))
                .collect::<Vec<_>>()
        };
        for (path, name) in files(dir) {
            if name.starts_with("kit-")
                && name != mine.file_name().unwrap_or_default().to_string_lossy()
            {
                let _ = fs::remove_file(path); // one that still runs can not go
            }
        }
        // Left behind by a Studio that died: each takes its own away. Older than any job; a copy keeps the change time of its source.
        let old = |f: &Path| f.metadata().ok()?.created().ok()?.elapsed().ok();
        for (path, _) in files(&dir.join("open")) {
            if old(&path).is_some_and(|age| age > Duration::from_secs(3 * 3600)) {
                let _ = fs::remove_file(path);
            }
        }
    }

    fn full(&self) -> bool {
        win::disk(&self.home.dir) < 5.0
    }

    /// What the jobs of the last three days have asked of the PC. Until this is read, `Sizes` guesses.
    fn learn(&self) {
        let days = fs::read_dir(self.home.dir.join("days")).into_iter().flatten().flatten();
        let mut days: Vec<_> = days.map(|d| d.path()).collect();
        days.sort();
        for day in days.iter().rev().take(3).rev() {
            let text = fs::read_to_string(day).unwrap_or_default();
            let lines: Vec<Value> =
                text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
            let sizes = &mut self.state().sizes;
            lines.iter().for_each(|l| sizes.learn(l));
        }
    }

    /// The file that Studio may open for this one: without the maps of its surfaces, for of those it makes packs and uploads them by itself
    /// (F271). `surfaces::put_back` brings them back. The same path: there is nothing to hide. The next job on the same bytes asks for nothing new.
    fn quiet(&self, place: &Path) -> Result<PathBuf, String> {
        let known = || self.quiets.lock().unwrap_or_else(|e| e.into_inner());
        let all = known().clone();
        let same = |(old, quiet): &&(PathBuf, PathBuf)| {
            quiet.exists() && alike(old, place).unwrap_or(false)
        };

        let old = all.iter().rev().find(same);
        let quiet = match old {
            Some((old, quiet)) if old == quiet => place.into(),
            Some((_, quiet)) => quiet.clone(),
            None => {
                let out = place.with_extension("quiet.rbxl");
                let hide =
                    || place::ask("quiet", &[place, &out, &self.home.dir.join("packs.json")]);
                let count = if surfaces::any(place) { hide()? } else { 0.into() };
                if count == 0 { place.into() } else { out }
            }
        };
        // One line for each content, with the newest copy: the next job most likely has that very file under another name.
        let mut known = known();
        known.retain(|k| Some(k) != old);
        known.push((place.into(), quiet.clone()));
        let more = known.len().saturating_sub(50);
        known.drain(..more);
        Ok(quiet)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner()) // a thread that fell leaves whole lines behind
    }

    /// The first thread: reads the line, starts Studios, writes `now.json`. `true` at its end: a new kit shall take over.
    fn lead<'s>(&'s self, threads: &'s Scope<'s, '_>, source: &Path) -> bool {
        let (mine, mut next) = (stamp(source), 0);
        let mut told: Option<Instant> = None;
        let (mut busy, mut calm) = (Instant::now(), Instant::now());
        threads.spawn(|| self.learn());
        // Behind the first jobs, unless there is no room for them.
        let mut sweep = Instant::now() + Duration::from_secs(if self.full() { 0 } else { 30 });
        let (mut line, all): (Vec<u32>, f64) =
            (vec![], std::thread::available_parallelism().map_or(4, |n| n.get()) as f64);
        loop {
            let now = self.home.line();
            let new: Vec<_> =
                now.iter().filter(|n| !line.contains(n)).filter_map(|n| self.look(*n)).collect();
            let mut st = self.state();
            if now != line {
                line = now;
                st.waiting.retain(|w| line.contains(&w.n));
                st.sorts.retain(|n, _| line.contains(n));
                for (w, sort) in new {
                    match sort {
                        Some(sort) => {
                            st.sorts.insert(w.n, sort);
                            st.waiting.push(w);
                        }
                        None => _ = st.apart.insert(w.n, false),
                    }
                }
                self.bell.notify_all();
            }
            for (n, _) in st.apart.iter_mut().filter(|(_, has)| !**has) {
                let n = *n;
                threads.spawn(move || self.alone(n));
            }
            st.apart.values_mut().for_each(|has| *has = true);

            let second = told.map(|t| t.elapsed().as_secs_f64());
            if second.is_none_or(|s| s >= 1.0) {
                told = Some(Instant::now());
                let old = |(_, at): &(String, u64)| now_ms() - at > 60_000;
                if st.trouble.as_ref().is_some_and(old) && !st.away() {
                    st.trouble = None; // it did not come again
                }
                st.closed = if stamp(source) != mine {
                    Some(NEW_KIT)
                } else if self.full() {
                    Some(DISK)
                } else {
                    self.home.dir.join("pause").exists().then_some("the owner has paused kit")
                };
                for s in st.seats.values_mut() {
                    let Some(p) = &s.studio else { continue };
                    let cpu = p.cpu();
                    (s.gb, s.burns, s.cpu) = (p.gb(), (cpu - s.cpu) / second.unwrap_or(1.0), cpu);
                    s.most = s.most.max(s.gb);
                }
                self.tell(&st);
                let slow = |s: &Seat| s.state == "starts" && now_ms() - s.since > 20_000;
                if !st.asks && (st.away() || st.seats.values().any(slow)) {
                    st.asks = true;
                    threads.spawn(|| self.ask_roblox());
                }
            }
            if Instant::now() > sweep && st.closed != Some(NEW_KIT) {
                sweep = Instant::now() + EMPTY;
                threads.spawn(|| self.sweep());
            }
            if !(st.waiting.is_empty() && st.seats.is_empty() && st.apart.is_empty()) {
                busy = Instant::now();
            }
            // One start after the other: they wait for each other's sign-in anyway, and until then the jobs may be done.
            let starts = st.seats.values().any(|s| s.state == "starts");
            if st.closed.is_none()
                && !starts
                && Instant::now() > calm
                && !st.away()
                && st.trouble.as_ref().is_none_or(|(_, at)| now_ms() - at > 5000)
                && let Some(w) = st.pick(None, win::memory())
            {
                let (needs, burnt) = (st.needs(&w), st.seats.values().map(|s| s.burns).sum());
                match line::pays(all, burnt, st.seats.len()) {
                    Ok(()) => {
                        next += 1;
                        let mut seat =
                            Seat { state: "starts", since: now_ms(), needs, ..Seat::default() };
                        if st.has_window(&w) {
                            st.served.insert(w.chat.clone(), now_ms());
                            seat.job = Some(w);
                        }
                        st.seats.insert(next, seat);
                        threads.spawn(move || self.seat(next));
                    }
                    Err(why) => st.full = why,
                }
                calm = Instant::now() + Duration::from_millis(50);
            }
            let over =
                st.seats.is_empty() && (st.closed == Some(NEW_KIT) || busy.elapsed() > EMPTY);
            if over {
                self.tell(&st);
                return st.closed == Some(NEW_KIT);
            }
            drop(st);
            sleep(Duration::from_millis(5));
        }
    }

    /// A new job in the line, and what it asks of the PC; `None` there: it needs no Studio (any more).
    /// One whose folder can not be read goes to a Studio, too: there it gets its answer.
    fn look(&self, n: u32) -> Option<(Wait, Option<MemoryKey>)> {
        let Some(job) = self.home.job(n).filter(|j| !j.has("answer.json")) else {
            self.home.off_the_line(n); // the hub before us was ended between the answer and this
            return None;
        };
        let c = job.call().unwrap_or_default();
        let (before, own) = self.parts(&c);
        let file = !own.is_empty() && world(&own) == "file";
        let file = file && (c.after.is_none() || own[0].kind == Kind::Tree);
        let alone = job.has("played.json") || file;
        let sort = (!alone).then(|| sort(&c, &[before, own].concat()));
        let place = lies(&c, &job.path(&c.copy));
        // A Studio that holds a game has no window: such a job plays all from the start.
        let after = c.after.filter(|_| sort.as_ref().is_none_or(|s| s.1 != "window"));
        Some((Wait { n, chat: c.chat, after, sent: c.sent, place }, sort))
    }

    /// What the jobs before have played that it goes on with, and its own. Empty when the text can not be read: `play` says why.
    fn parts(&self, call: &Call) -> (Vec<Part>, Vec<Part>) {
        let before = levels(&self.home, call).unwrap_or_default().concat();
        let own = own_parts(call, &before).unwrap_or_default();
        (before, own)
    }

    /// Every ten seconds while a start takes long, or while Roblox was away the last time.
    fn ask_roblox(&self) {
        let there = roblox_answers();
        let mut st = self.state();
        match (there, st.away()) {
            (true, true) => st.trouble = None,
            (false, false) => st.trouble = Some((AWAY.into(), now_ms())),
            _ => {}
        }
        drop(st);
        sleep(Duration::from_secs(10));
        self.state().asks = false;
    }

    /// The thread of one Studio, from its start to its end.
    fn seat(&self, id: usize) {
        let seat = Chair { hub: self, id }; // whatever happens below, its job is free again and the seat is gone
        // Started without Roblox it hangs for a minute, and signs in at some moment after that. So we look first.
        if !roblox_answers() {
            return self.no_start(AWAY.into());
        }
        let its = self.state().seats.get(&id).and_then(|s| s.job.as_ref().map(|j| j.n));
        if let Some(job) = its {
            return seat.window(job);
        }
        match Studio::start(&self.home) {
            Ok(mut studio) => {
                self.state().trouble = None;
                let _ = seat.work(&mut studio); // why it is of no more use stands in the job it was playing
                studio.end();
            }
            Err(e) => self.no_start(e),
        }
    }

    fn no_start(&self, why: String) {
        let away = why.starts_with("login:") && !roblox_answers();
        self.state().trouble = Some((if away { AWAY.into() } else { why }, now_ms()));
    }

    /// The thread of a job that needs no Studio (any more). It may wait for the owner's yes for days.
    fn alone(&self, n: u32) {
        while let Some(job) = self.home.job(n).filter(|j| !j.has("answer.json")) {
            let closed = self.state().closed;
            if closed == Some(NEW_KIT) {
                return; // the next hub goes on with it
            }
            if closed.is_none() && !asks(&job.dir) {
                let began = now_ms();
                let done = job.call().and_then(|c| {
                    let before = levels(&self.home, &c)?.concat();
                    let own = own_parts(&c, &before)?;
                    let edits = before.iter().chain(&own).any(|p| p.kind == Kind::Edit);
                    let so_far = match so_far(&job)? {
                        Some(answer) => answer,
                        None if world(&own) == "file" => Answer::short(Verdict::Ok, ""),
                        None => {
                            return Err("what this job has played is gone from its folder".into());
                        }
                    };
                    finish(&self.home, &job, &c, &own, so_far, edits)
                });
                match done {
                    Ok(false) => {}
                    Ok(true) => self.log(&job, began, None),
                    Err(why) => {
                        if job.end(&Answer::short(Verdict::Fail, why)).is_err() {
                            sleep(Duration::from_secs(5)); // the disk may be full: it stays in the line until its answer lies there
                        }
                        self.log(&job, began, None);
                    }
                }
            }
            sleep(Duration::from_millis(200));
        }
        self.home.off_the_line(n);
        self.state().apart.remove(&n);
    }

    fn tell(&self, st: &State) {
        let studio = |s: &Seat| {
            json!({"pid": s.studio.as_ref().map(|p| p.pid), "state": s.state, "job": s.job.as_ref().map(|j| j.n).or(s.held),
                                       "since": s.since, "gb": s.gb, "cpu": s.burns, "needs": s.needs,
                                       "part": (s.state == "plays").then(|| s.studio.as_ref().map(|p| p.part.lock().map_or(String::new(), |t| t.clone()))),
                                       "window": s.job.as_ref().is_some_and(|j| st.has_window(j))})
        };
        let starts = st.seats.values().filter(|s| s.state == "starts");
        let since = starts.map(|s| now_ms().saturating_sub(s.since) / 1000).max().unwrap_or(0);
        let slow = format!("its Studio starts since {since} s: Roblox is slow to answer it");
        let why = st.closed.unwrap_or(match () {
            () if st.away() => "no Studio can start",
            () if since > 20 => &slow,
            () if st.full.is_empty() => "its Studio starts",
            () => &st.full,
        });
        let waiting: Vec<Value> =
            st.open().iter().map(|w| json!({"job": w.n, "why": why})).collect();
        let what = |say: &str| match () {
            () if say == AWAY => "roblox",
            () if say.starts_with("login:") => "login",
            () => "studio",
        };
        let trouble: Vec<Value> = st
            .trouble
            .iter()
            .map(|(say, at)| json!({"what": what(say), "say": say, "since": at}))
            .collect();
        let disk = st
            .closed
            .filter(|c| *c == DISK)
            .map(|say| json!({"what": "disk", "say": say, "since": now_ms()}));
        let say =
            format!("Studio has tried {} times to upload textures of a map by itself", st.uploads);
        let uploads =
            (st.uploads > 0).then(|| json!({"what": "uploads", "say": say, "since": now_ms()}));
        let trouble: Vec<Value> = trouble.into_iter().chain(disk).chain(uploads).collect();
        let exe = std::env::current_exe().unwrap_or_default();
        let now = json!({"at": now_ms(), "pid": std::process::id(), "exe": exe, "studios": st.seats.values().map(studio).collect::<Vec<_>>(),
                         "waiting": waiting, "trouble": trouble});
        let (new, file) = (self.home.dir.join("now.new"), self.home.dir.join("now.json"));
        let _ = fs::write(&new, now.to_string()).and_then(|()| fs::rename(&new, &file)); // somebody reads it just now: in a second again
    }

    /// The answer is out: the promise is kept. One line for the board, and for the sizes of the next jobs.
    fn log(&self, job: &Folder, began: u64, seat: Option<usize>) {
        let Some(a) = job.answer() else { return }; // could not be written: the job is tried again
        self.home.off_the_line(job.n);
        let Ok(c) = job.call() else { return };
        let (before, own) = self.parts(&c);
        let (place, world, players, picture) = sort(&c, &[&before[..], &own].concat());
        let ok = a.verdict == Verdict::Ok;
        let verdict = if a.why.starts_with(STOPPED) { "STOPPED" } else { a.verdict.word() };
        let published = (1..).zip(&own).find_map(|(n, p)| {
            let Kind::Publish { place, draft } = p.kind else { return None };
            let went = a.parts.iter().find(|p| p.n == n && p.error.is_none())?;
            Some((place, draft, went.value.as_deref().and_then(version)))
        });
        let picture = a
            .parts
            .iter()
            .flat_map(|p| &p.files)
            .next()
            .map(|f| f.display().to_string())
            .or(picture.then(String::new));
        let mut st = self.state();
        let most = seat.and_then(|id| st.seats.get_mut(&id)).map(|s| {
            s.gb = s.studio.as_ref().map_or(s.gb, |p| p.gb()); // the next choice of a job goes by it
            s.most = s.most.max(s.gb);
            s.most
        });
        let line = json!({"job": job.n, "chat": c.chat, "cwd": c.cwd, "title": c.title, "place": place, "verdict": verdict, "why": a.why, "sent": c.sent,
                          "began": began, "ended": now_ms(), "tries": job.tries(), "gb": most, "world": world, "players": players, "picture": picture,
                          "saved": c.saves.first().filter(|_| ok).map(|s| &s.to), "published": published.map(|p| p.0),
                          "draft": published.map(|p| p.1), "version": published.and_then(|p| p.2)});
        st.sizes.learn(&line);
        drop(st);
        let day = self.home.dir.join("days").join(win::today() + ".jsonl");
        // One write of a whole line, so two threads do not mix.
        let _ = OpenOptions::new()
            .append(true)
            .create(true)
            .open(day)
            .and_then(|mut f| f.write_all(format!("{line}\n").as_bytes()));
    }
}

/// 41 of "version 41 is live (was 40)" and of "saved as version 41, not live".
fn version(say: &str) -> Option<u64> {
    say.split_once("version ")?.1.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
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
        self.set(|s| {
            s.state = state;
            if s.job.is_none() {
                s.since = now_ms(); // with a job it is the moment that one began
            }
        });
    }

    /// One job in a Studio with a window, which comes with the place open and goes with the job (F265). A start that fails for another reason
    /// than the sign-in costs the job a try: it may be its own fault, like a screen of a size that does not exist.
    fn window(&self, n: u32) {
        let hub = self.hub;
        let Some(job) = hub.home.job(n).filter(|j| !j.has("answer.json")) else { return };
        let began = now_ms();
        let studio = job.call().and_then(|c| {
            let (before, own) = hub.parts(&c);
            let quiet = hub.quiet(&job.path(&c.copy))?;
            window::start(&hub.home, &quiet, &[before, own].concat())
        });
        let mut studio = match studio {
            Ok(studio) => studio,
            Err(why) => {
                if !why.starts_with("login:") && matches!(self.begin(&job), Ok(Some(_))) {
                    died(&job, why.clone());
                }
                return hub.no_start(why);
            }
        };
        hub.state().trouble = None;
        self.set(|s| s.studio = Some(studio.program.clone()));
        if let Ok(Some(call)) = self.begin(&job)
            && let Err(why) = self.play(&mut studio, &job, &call, false, began)
        {
            died(&job, why);
        }
        self.is("ends");
        hub.state().uploads += studio.uploads;
        studio.end();
    }

    /// Job after job until this Studio is of no more use (an error) or not needed any more.
    fn work(&self, studio: &mut Studio) -> Result<(), String> {
        let mut last: Option<(PathBuf, String)> = None; // the place as the job before has left it: it shall lie ready
        let (mut held, mut free, mut took) = (None, Instant::now(), HELD);
        self.set(|s| s.studio = Some(studio.program.clone()));
        self.is("empty");
        loop {
            self.set(|s| s.held = held);
            let Some(job) = self.take() else {
                let mut st = self.hub.state();
                let (closed, need) = (st.closed.is_some(), !st.open().is_empty());
                // An empty Studio is a guess at the next call. The PC gets short of memory: all of them go but one, then the last.
                let empty = |s: &&Seat| {
                    s.job.is_none() && s.held.is_none() && !["starts", "ends"].contains(&s.state)
                };
                let spare = held.is_none() && st.seats.values().filter(empty).count() > 1;
                let floor = if spare { line::FLOOR } else { line::FLOOR_OF_ONE };
                let goes = closed || win::memory().0 < floor || free.elapsed() > EMPTY;
                if held.is_some() {
                    if goes
                        || free.elapsed() > if need { took.clamp(HELD_IN_NEED, HELD) } else { HELD }
                    {
                        held = None;
                    }
                } else if goes {
                    st.seats.entry(self.id).and_modify(|s| s.state = "ends");
                    return Ok(());
                } else if let Some((file, place)) = last.take() {
                    drop(st);
                    if need {
                        // Somebody waits, and there is no room for his job: this Studio gives back what it can.
                        self.is("closes");
                        studio.close()?;
                        self.set(|s| s.place.clear());
                        self.is("empty");
                    } else if let Ok(quiet) = self.hub.quiet(&file) {
                        // Nobody waits: the next call is mostly about the same place, so it is opened ahead.
                        self.is("opens");
                        studio.open(&quiet)?;
                        self.set(|s| s.place = place);
                        self.is("ready");
                    }
                    continue;
                }
                drop(
                    self.hub
                        .bell
                        .wait_timeout(st, Duration::from_millis(if need { 10 } else { 200 })),
                );
                continue;
            };
            free = Instant::now();
            let began = now_ms();
            let begun = self.begin(&job);
            if let Err(why) = &begun {
                // Its folder takes no writes. Another Studio would not help it, so this one goes on, and it comes again.
                self.hub.state().trouble = Some((why.clone(), began));
                sleep(Duration::from_secs(5));
            } else if let Ok(Some(call)) = begun {
                let on = self
                    .play(studio, &job, &call, held.is_some(), began)
                    .map_err(|why| died(&job, why))?;
                held = on.then_some(job.n);
                let saved_as = call.saved();
                let saved = job.has("answer.json")
                    && call.saves.iter().any(|w| Some(&w.to) == call.place.as_ref())
                    && job.has(&saved_as);
                let file = job.path(if saved { &saved_as } else { &call.copy });
                last = Some((file.clone(), lies(&call, &file)));
                self.hub.state().uploads += std::mem::take(&mut studio.uploads);
                (took, free) = (free.elapsed(), Instant::now());
            }
            self.set(|s| s.job = None);
            self.is(if held.is_some() { "held" } else { "empty" });
        }
    }

    /// The next job for this Studio; from here on it is ours alone.
    fn take(&self) -> Option<Folder> {
        let mut st = self.hub.state();
        if st.closed.is_some() {
            return None;
        }
        let w = st.pick(Some(self.id), win::memory())?;
        // The list is some milliseconds old: it may have got its answer since.
        let Some(job) = self.hub.home.job(w.n).filter(|j| !j.has("answer.json")) else {
            st.waiting.retain(|x| x.n != w.n);
            self.hub.home.off_the_line(w.n);
            return None;
        };
        st.served.insert(w.chat.clone(), now_ms());
        let needs = st.needs(&w);
        let s = st.seats.get_mut(&self.id)?;
        (s.job, s.needs, s.most, s.since) = (Some(w), needs, s.gb, now_ms());
        Some(job)
    }

    /// One letter more in `tries`, and off it goes. `None`: this job must not begin once more, and has its answer.
    fn begin(&self, job: &Folder) -> Result<Option<Call>, String> {
        let (call, files) = (job.call(), "Your files are as before");
        let why = match (&call, job.once()) {
            (Err(e), _) => format!("the job's own folder can not be read: {e}"),
            (_, Some(once)) => format!(
                "Studio or kit ended after this had begun, and kit does not repeat it: {once}. {files}"
            ),
            _ if job.tries() >= 3 => {
                let died = fs::read_to_string(job.path("died"));
                let died =
                    died.unwrap_or("it is kit's own fault, see hub.log in kit's folder".into());
                format!("Studio failed three times: {}. {files}", died.trim().replace('\n', "; "))
            }
            _ => {
                job.begin().map_err(|e| format!("{}: {e}", job.dir.display()))?;
                return Ok(call.ok());
            }
        };
        self.end(job, &Answer::short(Verdict::Broken, why), 0)?;
        Ok(None)
    }

    /// Plays one job in a fresh copy, or in the game that is held. `true`: its game is held now. An error: this Studio is of no more use,
    /// and the job, still without an answer, goes to another one.
    fn play(
        &self,
        studio: &mut Studio,
        job: &Folder,
        call: &Call,
        held: bool,
        began: u64,
    ) -> Result<bool, String> {
        let before = levels(&self.hub.home, call)?;
        let own = own_parts(call, &before.concat())?;
        let is = |of: fn(&Kind) -> bool| move |p: &Part| of(&p.kind);
        let web = is(|k| matches!(k, Kind::Game { web: true, .. }));
        // The file of a game that runs holds our own scripts, and the edits of the job before are to be in it: so from the start.
        let saves = own
            .iter()
            .any(is(|k| matches!(k, Kind::Save { .. } | Kind::Publish { .. } | Kind::Diff { .. })));
        let mut file = None;
        let place = job.path(&call.copy);
        let fail =
            |why: String| self.end(job, &Answer::short(Verdict::Fail, why), began).map(|()| false);
        let quiet = match self.hub.quiet(&place) {
            Ok(quiet) => quiet,
            Err(e) => return fail(format!("{} is not shown to Studio: {e}", call.what)),
        };
        if saves && quiet != place && place.extension().is_some_and(|e| e == "rbxlx") {
            return fail(format!(
                "{} is XML and has surfaces with maps: kit can play it, but not save it. Right: save it as .rbxl once",
                call.what
            ));
        }
        if !held || saves {
            self.is("opens");
            self.set(|s| s.place.clear());
            if let Err(why) = studio.open(&quiet) {
                // Is it the file and not Studio? Then our own reader stumbles over it, too, and no other Studio needs to try.
                return match place::ask("read", &[&place]) {
                    Err(e) if studio.program.lives() => fail(format!(
                        "{} does not open. Studio: {why}. kit's own reader: {e}",
                        call.what
                    )),
                    _ => Err(why),
                };
            }
            self.is("plays");
            for level in &before {
                let from = call.after.unwrap_or_default();
                if level.iter().any(web) {
                    return fail(format!(
                        "the game of j{from} is gone, and it reached the web: kit does not play it twice. Send all as a new job"
                    ));
                }
                let mut parts = level.clone();
                let more = |kind| Part { kind, ..parts[0].clone() };
                let more = [more(Kind::Keep), more(Kind::Save { to: None })];
                parts.extend(more.into_iter().take(if saves { 2 } else { 1 }));
                match studio.play(job, &parts) {
                    End::Dead(why) => return Err(why),
                    End::Done { answer, .. } if answer.verdict != Verdict::Ok => {
                        let why = format!(
                            "to go on, kit played j{from} once more, and this time: {}",
                            answer.why
                        );
                        return self
                            .end(job, &Answer::short(answer.verdict, why), began)
                            .map(|()| false);
                    }
                    End::Done { saved, .. } => file = saved.or(file),
                }
            }
        }
        self.is("plays");
        if let Some(p) = own.iter().find(|p| web(p)) {
            let say = format!("line {}: the game may have changed something on the web", p.line);
            job.mark("once", &say).map_err(|e| format!("{}: {e}", job.dir.display()))?;
            if job.has("stop") {
                // `kit stop` marks first and looks for `once` then, we the other way round: so one of us sees the other.
                return self
                    .end(job, &Answer::short(Verdict::Fail, STOPPED), began)
                    .map(|()| false);
            }
        }
        let (mut answer, saved, held) = match studio.play(job, &own) {
            End::Dead(why) => return Err(why),
            End::Done { answer, saved, held } => (answer, saved.or(file), held),
        };
        let edits = before.iter().flatten().chain(&own).any(is(|k| *k == Kind::Edit));
        if !edits {
            self.set(|s| s.place = lies(call, &job.path(&call.copy)));
        }
        // What Studio opened may have had another ending than the place.
        let own_name = job.path(&call.saved());
        if let Some(file) = saved.as_ref().filter(|f| **f != own_name) {
            fs::rename(file, &own_name).map_err(|e| format!("{}: {e}", own_name.display()))?;
        }
        let saved = saved.map(|_| own_name);
        // The same place: no surface is hidden, but an edit may have left an old pack beside a new map.
        if let Some(file) = saved.as_ref().filter(|f| quiet != place || surfaces::any(f))
            && let Err(e) = place::ask("put_back", &[file, &quiet, file])
        {
            (answer.verdict, answer.why) = (Verdict::Fail, format!("not saved: {e}"));
        }
        if answer.verdict != Verdict::Ok {
            self.end(job, &answer, began)?;
        } else if saves && edits && saved.is_none() {
            return Err("all parts passed, but Studio gave no file to save".into());
        } else if own.iter().any(is(takes_time)) {
            // Its own thread goes on with it, and this Studio takes the next job.
            note(job, &answer)?;
            let mut st = self.hub.state();
            st.apart.insert(job.n, false);
            st.waiting.retain(|w| w.n != job.n);
        } else {
            finish(&self.hub.home, job, call, &own, answer, edits)?;
            self.hub.log(job, began, Some(self.id));
        }
        Ok(held)
    }

    fn end(&self, job: &Folder, answer: &Answer, began: u64) -> Result<(), String> {
        job.end(answer).map_err(|e| format!("{}: {e}", job.dir.display()))?;
        self.hub.log(job, began, Some(self.id));
        Ok(())
    }
}

/// Does Roblox take connections? All three have to: `apis` answered while a Studio waited 21 s for each of the other two, and could not start.
fn roblox_answers() -> bool {
    let names = "apis.roblox.com:443 www.roblox.com:443 auth.roblox.com:443";
    let names = std::env::var("KIT_ROBLOX").unwrap_or(names.into());
    let takes = |a| TcpStream::connect_timeout(&a, Duration::from_secs(3)).is_ok();
    let one = |n: &str| n.to_socket_addrs().is_ok_and(|all| all.take(2).any(takes));
    std::thread::scope(|threads| {
        let all: Vec<_> = names.split(' ').map(|n| threads.spawn(move || one(n))).collect();
        all.into_iter().all(|t| t.join().unwrap_or(false))
    })
}

/// Written down for the answer of a job that fails three times. While Roblox is away it is no fault of the job, and costs it no try.
fn died(job: &Folder, why: String) -> String {
    if !roblox_answers() {
        let _ = fs::write(job.path("tries"), "x".repeat(job.tries().saturating_sub(1)));
    }
    let file = OpenOptions::new().append(true).create(true).open(job.path("died"));
    let _ = file.and_then(|mut f| writeln!(f, "{why}"));
    why
}

fn own_parts(call: &Call, before: &[Part]) -> Result<Vec<Part>, String> {
    let mut all = job::read_on(before, &call.text)?;
    if call.nth_job >= all.len() {
        return Err(format!("its text has no job {}", call.nth_job + 1));
    }
    Ok(all.swap_remove(call.nth_job).parts)
}

/// `kit do j812`, and the game of j812 is gone: what ran in j812, and before it in the job that went on with, runs once more, job after job.
/// Nothing of it goes out a second time. Only a part that had an error may have one again.
pub fn levels(home: &Home, call: &Call) -> Result<Vec<Vec<Part>>, String> {
    let Some(n) = call.after else { return Ok(vec![]) };
    let old = home.job(n).ok_or(format!("j{n} is gone: jobs stay three days"))?;
    let (ran, its) =
        (old.answer().ok_or(format!("j{n} has not ended yet: kit wait j{n}"))?.parts, old.call()?);
    let mut all = levels(home, &its)?;
    let mut own = own_parts(&its, &all.concat())?;
    for (k, p) in own.iter_mut().enumerate() {
        let then = ran.iter().find(|e| e.n == k + 1);
        p.go_on = then.is_some_and(|e| e.error.is_some());
        let of_the_end = of_the_hub(&p.kind) && !matches!(p.kind, Kind::Game { .. });
        if of_the_end
            || matches!(p.kind, Kind::Shot { .. } | Kind::NoErrors)
            || then.is_none() && !of_the_hub(&p.kind)
        {
            (p.kind, p.code) = (Kind::Keep, String::new()); // nothing to play, but it keeps its number, for `R`
        }
    }
    all.push(own);
    Ok(all)
}

fn sort(call: &Call, parts: &[Part]) -> MemoryKey {
    let players = |p: &Part| {
        if let Kind::Game { players, .. } = p.kind { Some(players as u64) } else { None }
    };
    let players = parts.iter().find_map(players).unwrap_or(1);
    let place = call.place.as_ref().map_or(call.what.clone(), |p| p.display().to_string());
    (place, world(parts), players, parts.iter().any(|p| matches!(p.kind, Kind::Shot { .. })))
}

/// The words by which the line knows what lies open: the place's path and its size. A wrong guess costs one opening, `Studio::open` compares.
fn lies(call: &Call, file: &Path) -> String {
    let size = fs::metadata(file).map_or(0, |m| m.len());
    format!("{} {size}", call.place.clone().unwrap_or(call.cwd.join(&call.what)).display())
}

/// What a job needs at least: no Studio, a place, its game, a window.
fn world(parts: &[Part]) -> &'static str {
    let any = |of: fn(&Kind) -> bool| parts.iter().any(|p| of(&p.kind));
    let window = |k: &Kind| match k {
        Kind::Game { players, size, .. } => *players > 1 || size.is_some(),
        Kind::Shot { light, .. } => *light,
        _ => false,
    };
    match () {
        () if any(window) => "window",
        () if any(|k| starts(k) || *k == Kind::NoErrors) => "game",
        () if any(|k| !of_the_hub(k)) => "edit",
        () => "file",
    }
}

/// Another file at the same path has another stamp.
fn stamp(file: &Path) -> Option<(u64, std::time::SystemTime)> {
    let m = fs::metadata(file).ok()?;
    Some((m.len(), m.modified().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_board_gets_the_version_out_of_what_publish_says() {
        assert_eq!(version("version 41 is live (was 40)"), Some(41));
        assert_eq!(version("saved as version 41, not live (newest before: 40)"), Some(41));
        assert_eq!(version("yes"), None);
    }

    #[test]
    fn a_job_too_big_is_passed_but_not_for_ever() {
        let mut st = State::default();
        let sort = |world| (String::new(), world, 1, false);
        for (n, world) in [(1, "edit"), (2, "window"), (3, "edit")] {
            st.waiting.push(Wait { n, sent: now_ms(), ..Wait::default() });
            st.sorts.insert(n, sort(world));
        }
        let one = Seat { job: Some(st.waiting[0].clone()), needs: 0.8, gb: 0.8, ..Seat::default() };
        st.seats.insert(1, one);
        let memory = (8.0, 40.0);
        assert_eq!(
            st.pick(None, memory).map(|w| w.n),
            Some(3),
            "the window needs 4 GB, 2 are to give"
        );
        st.waiting[1].sent -= PASSED + 1;
        assert_eq!(st.pick(None, memory), None, "beside nobody it fits, so now it waits for that");
        assert!(st.full.starts_with("needs 4.0 GB"), "{}", st.full);
        st.seats.clear();
        st.waiting.remove(0);
        assert_eq!(st.pick(None, memory).map(|w| w.n), Some(2));
        assert_eq!(
            st.pick(None, (4.5, 40.0)).map(|w| w.n),
            Some(3),
            "it fits not even alone: it stops nobody"
        );
    }

    #[test]
    fn a_job_with_a_window_gets_a_studio_of_its_own() {
        let mut st = State::default();
        for (n, world) in [(1, "window"), (2, "edit")] {
            st.waiting.push(Wait { n, sent: now_ms(), ..Wait::default() });
            st.sorts.insert(n, (String::new(), world, 1, false));
        }
        st.seats.insert(1, Seat { state: "ready", gb: 0.8, ..Seat::default() });
        let memory = (20.0, 40.0);
        let warm = |st: &mut State, memory| st.pick(Some(1), memory).map(|w| w.n);
        assert_eq!(warm(&mut st, memory), Some(2), "the empty Studio has no window");
        let new = st.pick(None, memory);
        assert_eq!(new.as_ref().map(|w| w.n), Some(1), "though one is empty");
        st.seats.insert(2, Seat { state: "starts", job: new, needs: 4.0, ..Seat::default() });
        assert_eq!(st.pick(None, memory), None, "the other job has the empty one");
        // It waits for room: small ones pass it, but not for ever.
        st.seats.remove(&2);
        let little = Seat { job: Some(Wait::default()), needs: 3.0, gb: 3.0, ..Seat::default() };
        st.seats.insert(3, little);
        assert_eq!(warm(&mut st, (7.5, 40.0)), Some(2));
        st.waiting[0].sent -= PASSED + 1;
        assert_eq!(warm(&mut st, (7.5, 40.0)), None);
    }
}
