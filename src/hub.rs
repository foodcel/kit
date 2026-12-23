//! The program in the background that plays the jobs: `kit hub`, started by a call when none runs.
//!
//! The one idea: it remembers nothing. What is to be done stands in `line/`, what is done in `jobs/*/answer.json`. Killed at any
//! moment, the next one looks into the same folders and goes on; the only thing it repeats is a job without an answer.
//! One thread for each Studio, one for each job that needs none, and the first one decides how many Studios there are.

use crate::answer::{Answer, Verdict};
use crate::finish::{asks, finish, note, so_far, takes_time};
use crate::folder::{Call, Folder, Home, now_ms};
use crate::job::{self, Kind, Part, starts};
use crate::line::{self, Desk, Sizes, Wait};
use crate::place;
use crate::play::{End, of_the_hub};
use crate::studio::{self, Studio};
use crate::win::{self, Program};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{Scope, sleep};
use std::time::{Duration, Instant};

/// An empty Studio goes after this time without a job, and with the last one the hub.
const EMPTY: Duration = Duration::from_secs(600);
/// `--@ keep`: a game is held for the next call. Does somebody else wait for a Studio, then only as long as its job took:
/// after that it is cheaper to play it once more.
const HELD: Duration = Duration::from_secs(120);
/// The reason in the answer of `kit stop`.
pub const STOPPED: &str = "stopped";
const NEW_KIT: &str = "a new kit takes over";
const DISK: &str = "less than 5 GB are free on the drive with kit's folder, so no job begins";
/// All jobs together may take so much of the disk, and so much stays free for others.
const MOST_GB: u64 = 20;

struct Hub {
    home: Home,
    state: Mutex<State>,
    /// Rung when the line has changed.
    bell: Condvar,
}

#[derive(Default)]
struct State {
    /// The jobs without an answer that need a Studio.
    waiting: Vec<Wait>,
    /// What each of them asks of the PC.
    sorts: BTreeMap<u32, Sort>,
    /// Jobs that need no Studio any more: each gets a thread of its own. `true`: it has it.
    apart: BTreeMap<u32, bool>,
    seats: BTreeMap<usize, Seat>,
    sizes: Sizes,
    /// No new jobs: a newer kit is installed, or the owner said `pause`.
    closed: Option<&'static str>,
    /// Why no job more begins, for those who wait.
    full: String,
    /// How often a Studio has tried to send something to the owner's account by itself. It never should (F271).
    uploads: u32,
    /// The last start of a Studio failed.
    trouble: Option<(String, u64)>,
}

/// Place, world, players, with a picture: what the line learns sizes by.
type Sort = (String, &'static str, u64, bool);

impl State {
    /// The jobs that no Studio plays yet, without those that go on in a game that is held: its own Studio takes them.
    fn open(&self) -> Vec<Wait> {
        let taken =
            |w: &Wait| self.seats.values().any(|s| s.job.as_ref().is_some_and(|j| j.n == w.n));
        let its = |w: &Wait| w.after.is_some() && self.seats.values().any(|s| s.held == w.after);
        self.waiting.iter().filter(|w| !taken(w) && !its(w)).cloned().collect()
    }
    fn needs(&self, w: &Wait) -> f64 {
        self.sorts.get(&w.n).map_or(0.0, |(place, world, players, picture)| {
            self.sizes.need(place, world, *players, *picture)
        })
    }
    /// Is there memory for `more` GB beside what the others of ours still take?
    fn room(&self, more: f64) -> Result<(), String> {
        let (free, promise) = win::memory();
        let works = |s: &&Seat| s.job.is_some() || s.state == "starts";
        let at_work: Vec<_> = self.seats.values().filter(works).map(|s| (s.gb, s.needs)).collect();
        line::room(free, promise, &at_work, more)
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
    let lock = File::create(home.dir.join("hub.lock")).map_err(|e| format!("hub.lock: {e}"))?;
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
    let left = studio::clean(&home).err();
    fs::create_dir_all(home.dir.join("open")).map_err(|e| format!("open: {e}"))?;
    let mut state = State { trouble: left.map(|e| (e, now_ms())), ..State::default() };
    let mut days: Vec<_> = fs::read_dir(home.dir.join("days"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path())
        .collect();
    days.sort();
    for day in days.iter().rev().take(3).rev() {
        let text = fs::read_to_string(day).unwrap_or_default();
        text.lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .for_each(|l| state.sizes.learn(&l));
    }
    let hub = Hub { home, state: state.into(), bell: Condvar::new() };
    std::thread::scope(|threads| hub.lead(threads, source));
    Ok(())
}

impl Hub {
    /// Everything of ours that is of no more use goes: at the start, and every ten minutes.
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
        let live = |name: &str| {
            self.state()
                .seats
                .values()
                .any(|s| s.studio.as_ref().is_none_or(|p| name.starts_with(&format!("{}-", p.pid))))
        };
        for (path, name) in files(&dir.join("open")) {
            if !live(&name) {
                let _ = fs::remove_file(path);
            }
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner()) // a thread that fell leaves whole lines behind
    }

    /// The first thread: reads the line, starts Studios, writes `now.json`.
    fn lead<'s>(&'s self, threads: &'s Scope<'s, '_>, source: &Path) {
        let (mine, mut next) = (stamp(source), 0);
        let mut told: Option<Instant> = None;
        let (mut busy, mut calm) = (Instant::now(), Instant::now());
        let mut swept: Option<Instant> = None;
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
                st.closed = if stamp(source) != mine {
                    Some(NEW_KIT)
                } else if win::disk(&self.home.dir) < 5.0 {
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
            }
            if swept.is_none_or(|t| t.elapsed() > EMPTY) && st.closed != Some(NEW_KIT) {
                swept = Some(Instant::now());
                threads.spawn(|| self.sweep());
            }
            let waits = st.open();
            let idle = st.seats.values().filter(|s| s.job.is_none() && s.held.is_none()).count();
            if !(waits.is_empty() && st.seats.is_empty() && st.apart.is_empty()) {
                busy = Instant::now();
            }
            if st.closed.is_none() && waits.len() > idle && Instant::now() > calm {
                let (needs, burnt) =
                    (st.needs(&waits[idle]), st.seats.values().map(|s| s.burns).sum());
                match st.room(needs).and_then(|()| line::pays(all, burnt, st.seats.len())) {
                    Ok(()) => {
                        next += 1;
                        st.full.clear();
                        st.seats.insert(
                            next,
                            Seat { state: "starts", since: now_ms(), needs, ..Seat::default() },
                        );
                        threads.spawn(move || self.seat(next));
                    }
                    Err(why) => st.full = why,
                }
                // After a failed start the next one waits: an hour without Roblox is no reason for a thousand starts.
                calm = Instant::now()
                    + Duration::from_millis(if st.trouble.is_some() { 5000 } else { 50 });
            }
            let over =
                st.seats.is_empty() && (st.closed == Some(NEW_KIT) || busy.elapsed() > EMPTY);
            if over {
                self.tell(&st);
                return;
            }
            drop(st);
            sleep(Duration::from_millis(5));
        }
    }

    /// A new job in the line, and what it asks of the PC; `None` there: it needs no Studio (any more).
    /// One whose folder can not be read goes to a Studio, too: there it gets its answer.
    fn look(&self, n: u32) -> Option<(Wait, Option<Sort>)> {
        let Some(job) = self.home.job(n).filter(|j| !j.has("answer.json")) else {
            self.home.off_the_line(n); // the hub before us was ended between the answer and this
            return None;
        };
        let c = job.call().unwrap_or_default();
        let parts = self.parts(&c);
        let alone = job.has("played.json")
            || c.after.is_none() && !parts.is_empty() && world(&parts) == "file";
        let sort = (!alone).then(|| sort(&c, &parts));
        let place = lies(&c, &job.path(&c.copy));
        Some((Wait { n, chat: c.chat, after: c.after, place }, sort))
    }

    /// Empty when the text can not be read: `play` says why.
    fn parts(&self, call: &Call) -> Vec<Part> {
        levels(&self.home, call).and_then(|l| own_parts(call, &l.concat())).unwrap_or_default()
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
                    let own = own_parts(&c, &levels(&self.home, &c)?.concat())?;
                    let so_far = so_far(&job).unwrap_or(Answer::short(Verdict::Ok, ""));
                    finish(&self.home, &job, &c, &own, so_far)
                });
                match done {
                    Ok(false) => {}
                    Ok(true) => self.log(&job, began, None),
                    Err(why) => {
                        let _ = job.end(&Answer::short(Verdict::Fail, why));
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
                                       "since": s.since, "gb": s.gb, "cpu": s.burns, "needs": s.needs})
        };
        let why =
            st.closed.unwrap_or(if st.full.is_empty() { "its Studio starts" } else { &st.full });
        let waiting: Vec<Value> =
            st.open().iter().map(|w| json!({"job": w.n, "why": why})).collect();
        let trouble: Vec<Value> = st
            .trouble
            .iter()
            .map(|(say, at)| json!({"what": "studio", "say": say, "since": at}))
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
        self.home.off_the_line(job.n);
        let (Some(a), Ok(c)) = (job.answer(), job.call()) else {
            return;
        };
        let parts = self.parts(&c);
        let (place, world, players, picture) = sort(&c, &parts);
        let ok = a.verdict == Verdict::Ok;
        let verdict = if a.why.starts_with(STOPPED) { "STOPPED" } else { a.verdict.word() };
        let published = parts.iter().find_map(|p| match p.kind {
            Kind::Publish { place, .. } if ok => Some(place),
            _ => None,
        });
        let picture = a
            .parts
            .iter()
            .flat_map(|p| &p.files)
            .next()
            .map(|f| f.display().to_string())
            .or(picture.then(String::new));
        let mut st = self.state();
        let most = seat.and_then(|id| st.seats.get(&id)).map(|s| s.most);
        let line = json!({"job": job.n, "chat": c.chat, "cwd": c.cwd, "title": c.title, "place": place, "verdict": verdict, "why": a.why, "sent": c.sent,
                          "began": began, "ended": now_ms(), "tries": job.tries(), "gb": most, "world": world, "players": players, "picture": picture,
                          "saved": c.saves.first().filter(|_| ok).map(|s| &s.to), "published": published});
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
        let mut last: Option<(PathBuf, String)> = None; // the place as the job before has left it: it shall lie ready
        let (mut held, mut free, mut took) = (None, Instant::now(), HELD);
        self.set(|s| s.studio = Some(studio.program.clone()));
        self.is("empty");
        loop {
            self.set(|s| s.held = held);
            let Some(job) = self.take(held) else {
                let mut st = self.hub.state();
                let (closed, need) = (st.closed.is_some(), !st.open().is_empty());
                // An empty Studio is a guess at the next call. The PC gets short of memory: all of them go but one, then the last.
                let empty = |s: &&Seat| {
                    s.job.is_none() && s.held.is_none() && !["starts", "ends"].contains(&s.state)
                };
                let spare = held.is_none() && st.seats.values().filter(empty).count() > 1;
                let short = win::memory().0 < if spare { line::FLOOR } else { line::ONE_RUNS };
                let goes = closed || short || free.elapsed() > EMPTY;
                if held.is_some() {
                    if goes || free.elapsed() > if need { took.min(HELD) } else { HELD } {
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
                    } else {
                        // Nobody waits: the next call is mostly about the same place, so it is opened ahead.
                        self.is("opens");
                        studio.open(&file)?;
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
            if let Some(call) = self.begin(&job)? {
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
    fn take(&self, held: Option<u32>) -> Option<Folder> {
        let mut st = self.hub.state();
        if st.closed.is_some() {
            return None;
        }
        let free =
            |w: &&Wait| !st.seats.values().any(|s| s.job.as_ref().is_some_and(|j| j.n == w.n));
        let open: Vec<Wait> = st.waiting.iter().filter(free).cloned().collect();
        let desk = |s: &Seat| Desk {
            held: s.held,
            place: s.place.clone(),
            chat: s.job.as_ref().map(|j| j.chat.clone()),
        };
        let others: Vec<Desk> =
            st.seats.iter().filter(|(id, _)| **id != self.id).map(|(_, s)| desk(s)).collect();
        let w = open[line::next(&open, &desk(st.seats.get(&self.id)?), &others)?].clone();
        // The list is some milliseconds old: it may have got its answer since.
        let Some(job) = self.hub.home.job(w.n).filter(|j| !j.has("answer.json")) else {
            st.waiting.retain(|x| x.n != w.n);
            self.hub.home.off_the_line(w.n);
            return None;
        };
        let (needs, holds) = (st.needs(&w), st.seats.get(&self.id)?.gb);
        // A held game has its memory already.
        if held.is_none()
            && let Err(why) = st.room(needs - holds)
        {
            st.full = why;
            return None;
        }
        let s = st.seats.get_mut(&self.id)?;
        (s.job, s.needs, s.most) = (Some(w), needs, s.gb);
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
        if !held || saves {
            self.is("opens");
            self.set(|s| s.place.clear());
            let place = job.path(&call.copy);
            if let Err(why) = studio.open(&place) {
                // Is it the file and not Studio? Then our own reader stumbles over it, too, and no other Studio needs to try.
                return match place::ask("facts", &[&place]) {
                    Err(e) if studio.program.lives() => {
                        let why = format!(
                            "{} does not open. Studio: {why}. kit's own reader: {e}",
                            call.what
                        );
                        self.end(job, &Answer::short(Verdict::Fail, why), began).map(|()| false)
                    }
                    _ => Err(why),
                };
            }
            self.is("plays");
            for level in &before {
                let from = call.after.unwrap_or_default();
                if level.iter().any(web) {
                    let why = format!(
                        "the game of j{from} is gone, and it reached the web: kit does not play it twice. Send all as a new job"
                    );
                    return self
                        .end(job, &Answer::short(Verdict::Fail, why), began)
                        .map(|()| false);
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
        }
        let (answer, saved, held) = match studio.play(job, &own) {
            End::Dead(why) => return Err(why),
            End::Done { answer, saved, held } => (answer, saved.or(file), held),
        };
        let edits = before.iter().flatten().chain(&own).any(is(|k| *k == Kind::Edit));
        if !edits {
            self.set(|s| s.place = lies(call, &job.path(&call.copy)));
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
            finish(&self.hub.home, job, call, &own, answer)?;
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

/// Written down for the answer of a job that fails three times.
fn died(job: &Folder, why: String) -> String {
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
    let (ran, its) = (old.answer().ok_or(format!("j{n} has no answer yet"))?.parts, old.call()?);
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
            (p.kind, p.code) = (Kind::Wait { time: Duration::ZERO }, String::new()); // it keeps its number, for `R`
        }
    }
    all.push(own);
    Ok(all)
}

fn sort(call: &Call, parts: &[Part]) -> Sort {
    let players =
        |p: &Part| if let Kind::Game { players, .. } = p.kind { players as u64 } else { 1 };
    let players = parts.iter().map(players).max().unwrap_or(1);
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
