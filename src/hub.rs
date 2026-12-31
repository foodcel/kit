//! The program in the background that plays the jobs: `kit hub`, started by a call when none runs.
//!
//! The one idea: it remembers nothing. What is to be done stands in `line/`, what is done in `jobs/*/answer.json`. Killed at any
//! moment, the next one looks into the same folders and goes on; the only thing it repeats is a job without an answer.
//! One thread for each Studio, one for each job that needs none, and the first one decides how many Studios there are.

use crate::answer::{Answer, Verdict};
use crate::finish::{asks, finish, note, so_far, takes_time};
use crate::folder::{
    Call, Folder, Home, Write, alike, append, at, emptied, flush, list, now_ms, patient,
};
use crate::job::{self, Kind, Part, starts};
use crate::line::{self, Both, Sizes, Wait};
use crate::place;
use crate::play::{End, of_the_hub};
use crate::studio::{self, Studio};
use crate::surfaces;
use crate::win::{self, Program};
use crate::window;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::Read;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{Scope, sleep};
use std::time::{Duration, Instant};

/// An empty Studio goes after this time without a job, and the hub so long after the last Studio.
const EMPTY: Duration = Duration::from_secs(600);
/// `--@ keep`: a game is held for the next call. Does somebody else wait for a Studio, then only as long as its job took (after that it
/// is cheaper to play it once more), but time enough to look at a picture.
const HELD: Duration = Duration::from_secs(120);
const HELD_IN_NEED: Duration = Duration::from_secs(30);
/// A job that found no room for so long is not passed any more by smaller ones.
const PASSED: u64 = 120_000;
/// Two jobs may want a window at the same place, a phone's screen and a tablet's. While the first is younger than this (ms), the second waits
/// for its Studio: a new one is not there sooner. So long (s) that Studio goes on while others wait for a window.
const SOON: u64 = 30_000;
/// So long (ms) the first job on a big place nobody has seen keeps others of the kind waiting. Then its Studio shows what it takes, though it
/// may go on for half an hour.
const SHOWS: u64 = 60_000;
const IN_A_ROW: u64 = 60;
/// Is memory short, a free Studio waits so long before it goes. Mostly some comes back, and a new Studio takes more of it, and longer.
const SHORT: Duration = Duration::from_secs(10);
/// Jobs wait, but an idle Studio finds room for none: so long it waits for one of the others to end. Then it goes, if that makes the room.
/// In a model of the line 3 s brought as much as 6, and a third more starts.
const IDLE: Duration = Duration::from_secs(6);
/// The reason in the answer of `kit stop`.
pub const STOPPED: &str = "stopped";
const NEW_KIT: &str = "a new kit takes over";
/// For so long this one goes on beside a new kit, until a moment comes when no job plays: see `hands_over`.
const BESIDE: Duration = Duration::from_secs(1200);
const DISK: &str = "less than 5 GB are free on the drive with kit's folder, so no job begins";
/// Nobody can sign in then, and each try would leave one more Studio hanging in its sign-in: no start until it answers.
const AWAY: &str = "Roblox does not answer from this PC";
const EMPTIED: &str = "the PC went down just after this was sent, and kit's own copy of it is empty. Right: send it again. Your files are as before";
/// A Studio that holds less (GB) gives too little back for the work of packing it.
const PACKS: f64 = 0.9;
/// GB that all packed games together may have lent to others. Should each want its own back at the same moment, half of what stays free is still there.
const LENT: f64 = 3.0;
/// All jobs together may take so much of the disk, and so much stays free for others.
const MOST_GB: u64 = 20;

/// The file Studio may open, and how many of its surfaces show no image, of how many.
type Quiet = (PathBuf, [usize; 2]);

struct Hub {
    home: Home,
    state: Mutex<State>,
    bell: Condvar,
    /// Wakes the first thread, which else sleeps until a name comes or goes in `line/`. A job whose Studio is done with it, or has died under it,
    /// changes nothing there, and only the first thread finds it a thread or a Studio of its own.
    lead: win::Bell,
    /// Places we have looked at, and what Studio may see of each: see `quiet`.
    quiets: Mutex<Vec<(PathBuf, Quiet)>>,
}

#[derive(Default)]
struct State {
    /// The jobs without an answer, and what each asks of the PC. `None`: it needs no Studio (any more), a thread of its own has it.
    jobs: BTreeMap<u32, (Wait, Option<MemoryKey>)>,
    seats: BTreeMap<usize, Seat>,
    /// When the last job of each chat was taken.
    served: HashMap<String, u64>,
    sizes: Sizes,
    direct_failures: u8,
    /// GB that stay free in hours when the owner gives us the PC: see `Hub::given`.
    given: Option<f64>,
    /// So many Studios of ours may be open at this hour: `line::most`.
    most: usize,
    /// No new jobs: a newer kit is installed, or the owner said `pause`.
    closed: Option<&'static str>,
    /// The processor is full: no Studio more starts, for nobody.
    full: String,
    /// This job has waited so long that nobody passes it any more: see `pick`.
    first: Option<u32>,
    /// How often a Studio has tried to send something to the owner's account by itself. It never should (F271).
    uploads: u32,
    started: Option<Instant>,
    /// Why the last start of a Studio failed, and since when.
    trouble: Option<(String, u64)>,
    guess: Option<Guess>,
}

/// Somebody has only read this place so far: his first real job shall find it open. Never before a job, one at a time, one try.
struct Guess {
    file: PathBuf,
    /// As in `Wait::place`.
    place: String,
    needs: f64,
    since: u64,
}

/// Place, world, players, with a picture, bytes of the place: what the line learns sizes by.
type MemoryKey = (String, &'static str, u64, bool, u64);

impl State {
    /// So many seconds lie between two starts while they fail. Each signs in to the owner's one login: on 25 Dec a Studio that could not come up
    /// was started 67 times in six minutes, and Roblox refused his account (F374). So each one that did not come up (`failed`) doubles it.
    fn rest(&self, failed: u32) -> u64 {
        let says = |w| self.trouble.as_ref().is_some_and(|(why, _)| why.starts_with(w));
        match () {
            // Roblox's own no holds until another Studio has gone, or the owner has signed in: to ask often is only a burden for those that work
            () if says(studio::HIS_TURN) => 90, // such a start may take 65 s
            () if says(studio::TOO_MANY) => 20,
            () if self.trouble.is_none() && failed == 0 => 0,
            () => (5 << failed.saturating_sub(1).min(6)).min(300),
        }
    }
    fn waiting(&self) -> impl Iterator<Item = &Wait> {
        self.jobs.values().filter(|(_, key)| key.is_some()).map(|(w, _)| w)
    }
    fn taken(&self, w: &Wait) -> bool {
        self.seats.values().any(|s| s.job.as_ref().is_some_and(|j| j.n == w.n))
    }
    /// The jobs that no Studio plays yet, oldest first, without those that go on in a game that is held: its own Studio takes them.
    fn open(&self) -> impl Iterator<Item = &Wait> {
        let its = |w: &Wait| w.after.is_some() && self.seats.values().any(|s| s.held == w.after);
        self.waiting().filter(move |w| !self.taken(w) && !its(w))
    }
    /// The job of this Studio is over. It leaves the list, too: that is some milliseconds old, and the Studio would pick it once more, as the
    /// oldest at its place, and take that for "nothing to do". One that comes again the first thread finds anew.
    /// `held`: it holds the game of this one now. Both at once, or a new kit takes over in between and the game is lost.
    fn over(&mut self, id: usize, held: Option<u32>) {
        let Some(s) = self.seats.get_mut(&id) else { return };
        s.held = held;
        if let Some(job) = s.job.take() {
            self.jobs.remove(&job.n);
        }
    }
    /// It needs a Studio with a window. That one keeps its place for life (F265), so it plays only jobs that want the same.
    fn has_window(&self, w: &Wait) -> bool {
        matches!(self.jobs.get(&w.n), Some((_, Some((_, "window" | "direct", ..)))))
    }
    fn direct(&self, n: u32) -> bool {
        matches!(self.jobs.get(&n), Some((_, Some((_, "direct", ..)))))
    }
    /// More players are copies of Studio, and all of them go with their job.
    fn one_player(&self, w: &Wait) -> bool {
        matches!(self.jobs.get(&w.n), Some((_, Some((_, "window", 1, ..)))))
    }
    /// A Studio with a window plays a job at the same place, and takes this one next. Each keeps one waiting; for more, another may start.
    fn soon(&self, w: &Wait) -> bool {
        let its = |s: &&Seat| {
            let same = s.place == w.place || s.job.as_ref().is_some_and(|j| j.place == w.place);
            s.again && same && now_ms().saturating_sub(s.since) < SOON
        };
        let before = |o: &&Wait| o.n < w.n && o.place == w.place && self.one_player(o);
        let next = self.seats.values().filter(its).count();
        self.one_player(w) && self.open().filter(before).take(next).count() < next
    }
    /// The next job for a Studio with a window that has played one. `long`: it has gone on for a while, and gives way to others. An error: none,
    /// or (`true`) one for which there is no memory just now.
    fn same_again(&mut self, id: usize, long: bool, memory: (f64, f64)) -> Result<Wait, bool> {
        let me = self.seats.get(&id).filter(|s| s.again && !s.place.is_empty()).ok_or(false)?;
        // One without a window finds an empty Studio soon, or it has waited too long
        let (same, others): (Vec<_>, Vec<_>) = (self.open())
            .filter(|w| self.has_window(w) || now_ms().saturating_sub(w.sent) > PASSED)
            .partition(|w| self.one_player(w) && w.place == me.place);
        if same.is_empty() || long && !others.is_empty() {
            return Err(false);
        }
        self.pick(Some(id), memory).ok_or(true)
    }
    /// Studios that come beside its own: a game with more players is one for each, and one for the server.
    fn copies(&self, w: &Wait) -> usize {
        let key = self.jobs.get(&w.n).and_then(|(_, key)| key.as_ref());
        key.map_or(0, |(_, _, players, ..)| if *players > 1 { *players as usize + 1 } else { 0 })
    }
    /// Do so many more Studios find a place once `gone` of ours have left? Players count from the start of their job, before they are there.
    fn roof(&self, more: usize, gone: usize) -> Result<(), String> {
        let ours: usize = self.seats.values().map(Seat::studios).sum();
        line::roof(ours.saturating_sub(gone), more, self.most)
    }
    /// More of ours are open than this hour allows: the owner's hours are over. Those that end just now count no more.
    fn too_many(&self) -> bool {
        let stay = self.seats.values().filter(|s| s.state != "ends");
        stay.map(Seat::studios).sum::<usize>() > self.most
    }
    fn needs(&self, w: &Wait) -> f64 {
        let key = |w: &Wait| self.jobs.get(&w.n).and_then(|(_, key)| key.as_ref());
        let Some(its @ (place, world, players, picture, size)) = key(w) else { return 0.0 };
        let need = self.sizes.need(place, *size, world, *players, *picture);
        // While it is a guess, it is no less than what those of the kind hold that play already
        let alike = |j: &Wait| {
            key(j).is_some_and(|k| self.unseen(w) && (k.1, k.2, k.3) == (its.1, its.2, its.3))
        };
        let like = self.seats.values().filter(|s| s.job.as_ref().is_some_and(alike));
        like.map(|s| s.most).fold(need, f64::max)
    }
    fn unseen(&self, w: &Wait) -> bool {
        let key = self.jobs.get(&w.n).and_then(|(_, key)| key.as_ref());
        key.is_some_and(|(place, world, n, shot, size)| {
            self.sizes.unseen(place, *size, world, *n, *shot)
        })
    }
    /// One plays that nobody has seen before, and does not show yet what it takes.
    fn shows(&self) -> bool {
        let young = |s: &Seat| s.state == "starts" || now_ms().saturating_sub(s.since) < SHOWS;
        let guessed = |s: &Seat| young(s) && s.job.as_ref().is_some_and(|j| self.unseen(j));
        self.seats.values().any(guessed)
    }
    fn floor(&self) -> f64 {
        self.given.unwrap_or(line::FLOOR)
    }
    /// Why each of the waiting jobs has not begun: its own need, or what holds up all of them. One reason for everybody said "needs 9.4 GB"
    /// behind a blank place as well, and an agent made that a rule for its helpers.
    /// The app sorts the waiting jobs by how these sentences begin (`lacks` in src/data.rs of foodcel/kit-rbx-interface): change both together.
    fn whys(&self, (free, promise): (f64, f64)) -> Vec<(u32, String)> {
        let (floor, at_work, shows) = (self.floor(), self.at_work(None), self.shows());
        let warm = self.seats.values().filter(|s| s.idle()).max_by(|a, b| a.gb.total_cmp(&b.gb));
        let ours = add((free, promise), self.seats.values().map(Seat::both));
        let starts = self.seats.values().filter(|s| s.state == "starts");
        let since = starts.map(|s| now_ms().saturating_sub(s.since) / 1000).max().unwrap_or(0);
        let (failed, none) = (studio::FAILED.load(Relaxed), Seat::default());
        let first = self.open().find(|w| Some(w.n) == self.first).map(|w| (w.n, self.needs(w)));
        let why = |w: &Wait| {
            let (needs, warm) = (self.needs(w), warm.filter(|_| !self.has_window(w)));
            let all = self.grows(&none, Some(w), needs);
            let walls = [(all.0, ours.0, "memory"), (all.1, ours.1, line::PROMISED)];
            for (needs, ours, what) in walls {
                let alone = ours - line::FLOOR_OF_ONE.min(floor);
                if needs > alone {
                    return format!(
                        "needs {needs:.1} GB of {what} and would find {alone:.1} even alone: it begins when other programs give some back"
                    );
                }
            }
            let new = || if warm.is_some() { Ok(()) } else { self.roof(1 + self.copies(w), 0) };
            let more = self.grows(warm.unwrap_or(&none), Some(w), needs);
            let room = line::room((free, promise), floor, &at_work, more);
            match (room.and_then(|()| new()), first) {
                _ if shows && self.unseen(w) => line::FIRST.into(),
                (Err(why), _) => why,
                (_, Some((n, gb))) if n != w.n => {
                    format!("j{n} has waited longer and needs {gb:.1} GB: it goes first")
                }
                _ if !self.full.is_empty() => self.full.clone(),
                _ if self.trouble.is_some() && failed > 1 => {
                    let rest = self.rest(failed);
                    format!(
                        "its Studio starts again: the last {failed} starts failed, the next one comes {rest} s after the last"
                    )
                }
                _ if self.trouble.is_some() => {
                    "its Studio starts again: the last start failed".into()
                }
                _ if since > 20 => {
                    format!(
                        "its Studio starts since {since} s: most likely Roblox is slow to answer it"
                    )
                }
                _ => "its Studio starts".into(),
            }
        };
        self.open().map(|w| (w.n, why(w))).collect()
    }
    /// What this Studio will still take for `job`, which needs `needs` GB. Windows promises each Studio 0.8 GB more than it ever holds,
    /// 1.5 with a window, also the one from which Edit starts a test (F397). One that is packed gives back none of it.
    fn grows(&self, s: &Seat, job: Option<&Wait>, needs: f64) -> Both {
        let copies = job.map_or(0, |w| self.copies(w));
        let edit = s.again || job.is_some_and(|w| self.has_window(w) && !self.direct(w.n));
        let more = if edit { 1.5 * (copies + 1) as f64 } else { 0.8 * copies.max(1) as f64 };
        let most = if s.job.is_some() { needs.max(s.was) } else { needs };
        ((needs - s.gb).max(0.0), (most + more - s.promised()).max(0.0))
    }
    /// The others of ours that have a job or start: what each will still take. One with a window between two jobs has a claim
    /// against a new Studio (`None`), but not against others: two that wait for memory would hold each other up.
    fn at_work(&self, me: Option<usize>) -> Vec<Both> {
        let works = |s: &Seat| s.job.is_some() || s.state == "starts" || s.again && me.is_none();
        let others = self.seats.iter().filter(|(k, s)| Some(**k) != me && works(s));
        others.map(|(_, s)| self.grows(s, s.job.as_ref(), s.needs)).collect()
    }
    /// GB for the guess, in this Studio or in one more: when nobody waits, no other is idle, and all 6 GB stay free.
    fn ahead(&self, id: Option<usize>, (free, promise): (f64, f64)) -> Option<f64> {
        let (needs, me) = (self.guess.as_ref()?.needs, id.and_then(|id| self.seats.get(&id)));
        let more = self.grows(me.unwrap_or(&Seat::default()), None, needs);
        let none = me.is_some() || !self.seats.values().any(Seat::idle);
        let holds = me.map_or(0.0, |s| s.gb);
        let all = free >= needs - holds + self.floor() && promise >= more.1 + self.floor();
        let at_work = self.at_work(id);
        let room = || line::room((free, promise), self.floor(), &at_work, more).is_ok();
        let place = me.is_some() || self.roof(1, 0).is_ok();
        (self.open().next().is_none() && none && all && place && room()).then_some(needs)
    }
    /// Memory is the wall: less is free than shall stay free, or somebody waits for some.
    fn short(&self, free: Both) -> bool {
        let (floor, at_work, new) = (self.floor(), self.at_work(None), Seat::default());
        let warm = self.seats.values().filter(|s| s.idle()).max_by(|a, b| a.gb.total_cmp(&b.gb));
        let none = |w: &Wait| {
            let seat = warm.filter(|_| !self.has_window(w)).unwrap_or(&new);
            line::room(free, floor, &at_work, self.grows(seat, Some(w), self.needs(w))).is_err()
        };
        free.0 < floor || self.open().any(none)
    }
    /// GB of memory and promise that come back from those of ours that end just now.
    fn back(&self) -> Both {
        add((0.0, 0.0), self.seats.values().filter(|s| s.state == "ends").map(Seat::both))
    }
    /// Does a job wait that finds room, in memory and under the roof, only when idle Studios go? This one goes then, and no more than must:
    /// what those hold that end already counts. A job with a window can use no idle one. Any other goes to one that stays, and that is worth
    /// a Studio only when this one has stood idle for a while (`late`): on 24 Dec two of ten worked beside 90 jobs, and the rest held the memory.
    fn in_the_way(&self, id: usize, late: bool, free: Both) -> bool {
        let idle = || self.seats.iter().filter(|(_, s)| s.idle());
        let stays = idle()
            .filter(|(k, _)| late && **k != id)
            .max_by(|(_, a), (_, b)| a.gb.total_cmp(&b.gb))
            .map(|(_, s)| s);
        let ends = self.seats.values().filter(|s| s.state == "ends").map(Seat::studios).sum();
        let (floor, at_work, new_one) = (self.floor(), self.at_work(None), Seat::default());
        let back = add(free, [self.back()]);
        self.open().filter(|w| !self.soon(w)).any(|w| {
            let (stay, new) = match (self.has_window(w), stays) {
                (true, _) => (&new_one, 1 + self.copies(w)),
                (false, Some(s)) => (s, 0),
                (false, None) => return false,
            };
            let more = self.grows(stay, Some(w), self.needs(w));
            let with = |free: Both, gone: usize| {
                line::room(free, floor, &at_work, more).and_then(|()| self.roof(new, gone))
            };
            let go = idle().filter(|(_, s)| !std::ptr::eq(*s, stay)).map(|(_, s)| s.both());
            with(back, ends).is_err() && with(add(back, go), ends + idle().count()).is_ok()
        })
    }
    /// The job for this Studio, or for a new one: that is for those who find no empty one, and for a window. One with a window takes only
    /// those that want its place, too. A job that finds no room is passed by those that do; but one that would fit beside nobody and has
    /// waited long enough is passed only in a Studio that is open, by those that do not hold it up: see `leaves`.
    fn pick(&mut self, id: Option<usize>, free: Both) -> Option<Wait> {
        let free_seat = |s: &&Seat| s.job.is_none() && s.held.is_none() && !s.again;
        let empty = self.seats.values().filter(free_seat).count();
        let more = self.open().filter(|w| !self.has_window(w)).nth(empty).is_some();
        // It lies ready in another idle Studio, and not in this one: that one takes it. In a second it has, or it can not.
        let ready = |w: &Wait| {
            let holds = |s: &Seat| s.place == w.place;
            let here = id.and_then(|id| self.seats.get(&id)).is_some_and(holds);
            let there = self.seats.values().filter(|s| s.idle() && holds(s)).count();
            let before = |o: &&Wait| o.n < w.n && o.place == w.place && !self.has_window(o);
            let first = || self.open().filter(before).take(there).count() < there;
            !here && there > 0 && now_ms().saturating_sub(w.sent) < 1000 && first()
        };
        let me = id.and_then(|id| self.seats.get(&id));
        if me.is_some_and(|s| s.held.is_none()) && self.too_many() {
            return None; // the owner's hours are over, and this one has played its last job
        }
        let at_window = me.filter(|s| s.again);
        let ours = |w: &&Wait| match (at_window, self.has_window(w)) {
            _ if self.taken(w) => false,
            (Some(me), _) => self.one_player(w) && w.place == me.place,
            (None, true) => !self.soon(w),
            (None, false) => (id.is_some() || more) && !ready(w),
        };
        let mut open: Vec<Wait> = self.waiting().filter(ours).cloned().collect();
        if open.is_empty() {
            return None;
        }
        let none = Seat::default();
        let me = me.unwrap_or(&none);
        let others: Vec<&Seat> =
            self.seats.iter().filter(|(k, _)| Some(**k) != id).map(|(_, s)| s).collect();
        let at_work = self.at_work(id);
        // Beside a new one the idle ones take a job each, and at once: the memory for that is spoken for
        let idle: Vec<&Seat> =
            others.iter().filter(|s| id.is_none() && s.idle()).copied().collect();
        let served = |chat: &str| self.served.get(chat).copied().unwrap_or(0);
        let long = |w: &Wait| now_ms().saturating_sub(w.sent) > PASSED;
        let (mut first, mut found) = (None::<Wait>, None);
        let (floor, shows) = (self.floor(), self.shows());
        while found.is_none()
            && let Some(i) = line::next(&open, me, &others, served)
        {
            let w = open.remove(i);
            if me.held.is_none() && shows && self.unseen(&w) {
                open.retain(|o| !self.unseen(o)); // they are passed meanwhile: others need not wait for them
                continue;
            }
            let (needs, window, copies) = (self.needs(&w), self.has_window(&w), self.copies(&w));
            let not_here = id.is_some() && at_window.is_none() && window;
            let size = |w: &Wait| self.grows(&none, Some(w), self.needs(w));
            let (all, seat) = (size(&w), if not_here { &none } else { me });
            let more = self.grows(seat, Some(&w), needs);
            let idle = idle.iter().filter(|_| !window).map(|s| self.grows(s, Some(&w), needs));
            let beside: Vec<_> = at_work.iter().copied().chain(idle).collect();
            // Only a new Studio asks for a place under the roof; none of ours counts when it is asked whether the job would fit beside nobody
            let new = id.is_none() || not_here;
            let place = |gone| if new { self.roof(1 + copies, gone) } else { Ok(()) };
            // What one look says holds for all that need no less, or no more: 1,000 jobs do not cost 1,000 looks at the whole line
            match line::room(free, floor, &beside, more).and_then(|()| place(0)) {
                Err(_) if me.held.is_none() => {
                    // the idle ones go, too: `in_the_way`
                    let go = self.seats.values().filter(|s| !std::ptr::eq(*s, seat));
                    let free = add(free, go.map(Seat::both));
                    let beside_nobody =
                        line::room(free, floor, &[], more).and_then(|()| place(usize::MAX));
                    let last = |w: &Wait| beside_nobody.is_ok() && long(w);
                    if first.is_none() && last(&w) {
                        first = Some(w);
                        if id.is_none() {
                            break; // one Studio starts at a time: that would hold up the start for this one
                        }
                    }
                    let less = |o: &Wait| {
                        let its = size(o);
                        its.0 < all.0 || its.1 < all.1 || self.copies(o) < copies
                    };
                    let old = |o: &Wait| first.is_none() && last(o);
                    open.retain(|o| self.has_window(o) != window || old(o) || less(o));
                }
                // The first thread starts one for it
                _ if not_here => {
                    let more = |o: &Wait| {
                        let its = size(o);
                        its.0 > all.0 || its.1 > all.1 || self.copies(o) > copies
                    };
                    open.retain(|o| !self.has_window(o) || more(o));
                    if first.is_none() && long(&w) {
                        first = Some(w); // it has not begun yet: the next small one would take the room again that the last one left
                    }
                }
                _ if id
                    .zip(first.as_ref())
                    .is_some_and(|(id, f)| !self.leaves(f, &w, id, free)) =>
                {
                    open.retain(|o| self.has_window(o) != window || self.needs(o) < needs);
                }
                _ => found = Some(w), // a held game has its memory already
            }
        }
        self.first = first.map(|w| w.n);
        found
    }
    /// May this open Studio take `more`, though `w` has waited so long that nobody passes it any more? Yes, when `w` finds its room as soon as if this
    /// Studio went: at once, or at the end of any one job that is enough for it. Else four games with two players, one after the other, leave the rest
    /// of the PC empty for two minutes. What is enough for `w` stays enough, so it begins at the latest when the first of those jobs ends.
    fn leaves(&self, w: &Wait, more: &Wait, me: usize, free: Both) -> bool {
        let (seat, new) = (&self.seats[&me], Seat::default());
        let others = self.seats.iter().filter(|(id, _)| **id != me);
        let (go, stay): (Vec<_>, Vec<_>) = others.partition(|(_, s)| s.idle() || s.state == "ends");
        let free = add(free, go.iter().map(|(_, s)| s.both())); // the idle ones go for `w`
        let fits = |ends: Option<usize>, beside_it: bool| {
            let stay = || stay.iter().filter(|(id, _)| Some(**id) != ends).map(|(_, s)| s);
            let mut at_work: Vec<_> =
                stay().map(|s| self.grows(s, s.job.as_ref(), s.needs)).collect();
            let mut open: usize = stay().map(|s| s.studios()).sum();
            let mut free = add(free, ends.map(|id| self.seats[&id].both()));
            if beside_it {
                at_work.push(self.grows(seat, Some(more), self.needs(more)));
                open += 1;
            } else {
                free = add(free, [seat.both()]);
            }
            let needs = self.grows(&new, Some(w), self.needs(w));
            line::room(free, self.floor(), &at_work, needs).is_ok()
                && line::roof(open, 1 + self.copies(w), self.most).is_ok()
        };
        let ends = stay.iter().filter(|(_, s)| s.job.is_some()).map(|(id, _)| Some(**id));
        let enough: Vec<_> =
            std::iter::once(None).chain(ends).filter(|it| fits(*it, false)).collect();
        !enough.is_empty() && enough.into_iter().all(|it| fits(it, true))
    }
}

fn add(to: Both, more: impl IntoIterator<Item = Both>) -> Both {
    more.into_iter().fold(to, |(gb, promised), more| (gb + more.0, promised + more.1))
}

/// One Studio.
#[derive(Default)]
pub struct Seat {
    pub state: &'static str,
    pub since: u64,
    /// The one it plays now.
    pub job: Option<Wait>,
    /// The job whose game it holds: then it takes nobody but the one that goes on with it.
    pub held: Option<u32>,
    /// `Wait::place` of what lies open there, unchanged. Empty: nothing.
    pub place: String,
    /// It has a window, and its job will leave the place as it is, for the next one.
    pub again: bool,
    pub studio: Option<Arc<Program>>,
    /// See `State::copies`. They stay until this Studio has gone.
    pub copies: usize,
    pub needs: f64,
    pub gb: f64,
    /// GB Windows has promised it (`PrivateUsage`).
    pub promised: f64,
    /// The most it held in this job.
    pub most: f64,
    /// A part of its job plays in a game; seconds since it last grew; what it held when it was packed: see `packs`.
    pub game: bool,
    pub calm: u32,
    pub was: f64,
    /// Seconds of a processor since its start, and processors it burns now.
    pub cpu: f64,
    pub burns: f64,
}

impl Seat {
    /// GB Windows has promised it, never less than what it holds in RAM.
    fn promised(&self) -> f64 {
        self.promised.max(self.gb)
    }
    /// What comes back when it goes.
    fn both(&self) -> Both {
        (self.gb, self.promised())
    }
    /// One tick of the hub's clock: record what this Studio holds, what Windows has promised it, and its processor use.
    fn sample(&mut self, cpu: f64, (gb, promised): (f64, f64), game: bool, second: f64) {
        self.calm = if gb > self.gb + 0.05 { 0 } else { self.calm + 1 };
        self.game = game;
        if !self.game {
            self.needs = self.needs.max(self.was); // the next game of its job loads all again
        }
        (self.gb, self.promised, self.burns, self.cpu) =
            (gb, promised, (cpu - self.cpu) / second, cpu);
        self.most = self.most.max(self.gb);
    }
    /// All of its own that run, or will run.
    fn studios(&self) -> usize {
        1 + self.copies
    }
    /// Its game has loaded and touches a third of what it holds, a big town a sixth (F361): the rest can go to others. What comes back it does
    /// touch: once more only when it has held more than it needs for a minute.
    fn packs(&self) -> bool {
        let game = self.game && self.job.as_ref().is_none_or(|j| !j.measures);
        let (calm, needs) = if self.was > 0.0 { (60, self.needs) } else { (3, 0.0) };
        game && self.calm >= calm
            && self.gb > needs.max(PACKS)
            && !["starts", "ends"].contains(&self.state)
    }
    /// GB that it has lent and may want back.
    fn lent(&self) -> f64 {
        (self.was - self.gb.max(self.needs)).max(0.0)
    }
    /// It could take any job now. One with a window can not.
    fn idle(&self) -> bool {
        let busy = self.job.is_some() || self.held.is_some() || self.again;
        !busy && !["starts", "ends"].contains(&self.state)
    }
}

/// Works until there is nothing more to do. `source`: the kit.exe that was called; this is a copy of it, so that installing
/// a new one never meets a file in use. Is it another one some day, this hub ends its jobs and goes, and the next call starts the new.
pub fn run(home: Home, source: &Path) -> Result<(), String> {
    let lock = win::lock_file(&home.dir.join("hub.lock")).map_err(|e| format!("hub.lock: {e}"))?;
    // A call that looks whether we live holds it for a moment.
    if patient(2, |_| true, || Ok(lock.try_lock()?)).is_err() {
        return Ok(()); // another hub works
    }
    // Nobody sees what we say. A thread of ours that falls leaves its last words here, and its job gets another try.
    let words = home.dir.join("hub.log");
    std::panic::set_hook(Box::new(move |fall| {
        let _ = append(&words, &format!("{} {fall}\n", win::today()));
    }));
    studio::clean(&home);
    let open = home.dir.join("open");
    fs::create_dir_all(&open).map_err(at(&open))?;
    let lead = win::Bell::new().map_err(|e| format!("Windows gives no event: {e}"))?;
    let (state, bell, quiets) = (Mutex::default(), Condvar::new(), Mutex::default());
    let hub = Hub { home, state, bell, lead, quiets };
    let new_kit = std::thread::scope(|threads| hub.lead(threads, source));
    crate::link::forget();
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
        let kit = |f: &Path| f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("kit-"));
        for copy in list(dir).iter().filter(|f| kit(f) && f.file_name() != mine.file_name()) {
            let _ = fs::remove_file(copy); // one that still runs can not go
        }
        // Left behind by a Studio that died: each takes its own away. Older than any job; a copy keeps the change time of its source.
        let old = |f: &Path| f.metadata().ok()?.created().ok()?.elapsed().ok();
        for file in list(&dir.join("open")) {
            if old(&file).is_some_and(|age| age > Duration::from_secs(3 * 3600)) {
                let _ = fs::remove_file(file);
            }
        }
    }

    fn full(&self) -> bool {
        win::disk(&self.home.dir) < 5.0
    }

    /// What the jobs of the last three days have asked of the PC. Until this is read, `Sizes` guesses.
    fn learn(&self) {
        for day in list(&self.home.dir.join("days")).iter().rev().take(3).rev() {
            let text = fs::read_to_string(day).unwrap_or_default();
            let lines: Vec<Value> =
                text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
            let sizes = &mut self.state().sizes;
            lines.iter().for_each(|l| sizes.learn(l));
        }
    }

    /// The file that Studio may open for this one: without the maps of its surfaces, for of those it makes packs and uploads them by itself
    /// (F271). `surfaces::put_back` brings them back. The same path: there is nothing to hide. The next job on the same bytes asks for nothing new.
    fn quiet(&self, place: &Path) -> Result<Quiet, String> {
        let known = || self.quiets.lock().unwrap_or_else(|e| e.into_inner());
        let all = known().clone();
        let same = |k: &&(PathBuf, Quiet)| k.1.0.exists() && alike(&k.0, place).unwrap_or(false);
        let (old, out) = (all.iter().rev().find(same), place.with_extension("quiet.rbxl"));
        let quiet = match old {
            Some((old, (quiet, bare))) if old == quiet => (place.into(), *bare),
            Some((_, (quiet, bare))) => {
                // Under a name of its own: the job that made it may be swept away while this one plays
                let own = out.exists() || fs::hard_link(quiet, &out).is_ok();
                (if own { out } else { quiet.clone() }, *bare)
            }
            None => {
                let packs = self.home.dir.join("packs.json");
                let [changed, bare, all] = if surfaces::any(place) {
                    let counts = place::ask("quiet", &[place, &out, &packs])?;
                    serde_json::from_value(counts).map_err(|e| e.to_string())?
                } else {
                    [0; 3]
                };
                (if changed > 0 { out } else { place.into() }, [bare, all])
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
        let made = || fs::metadata(source).ok().map(|m| (m.modified().ok(), m.len()));
        let (mine, mut next, mut told) = (made(), 0, None::<Instant>);
        let mut newer = None::<Instant>;
        let mut busy = Instant::now();
        threads.spawn(|| self.learn());
        // Behind the first jobs, unless there is no room for them.
        let mut sweep = Instant::now() + Duration::from_secs(if self.full() { 0 } else { 30 });
        let all = std::thread::available_parallelism().map_or(4, |n| n.get()) as f64;
        let (mut idle, mut beside, his) = (win::idle(), false, studio::his_most());
        let mut packs = Instant::now();
        let mut watch = win::Watch::new(&self.home.dir.join("line"));
        loop {
            let line = self.home.line();
            let mut new = line.clone();
            {
                let known = &mut self.state().jobs;
                // One without a Studio leaves with its thread: found anew it would get a second one, and that would say what it does not know
                known.retain(|n, (_, key)| key.is_none() || line.binary_search(n).is_ok());
                new.retain(|n| !known.contains_key(n));
            }
            let new: Vec<_> = new.into_iter().filter_map(|n| self.look(n)).collect();
            let mut st = self.state();
            for job in new {
                let n = job.0.n;
                if job.1.is_none() {
                    threads.spawn(move || self.without_studio(n, None));
                }
                st.jobs.insert(n, job);
                self.bell.notify_all();
            }

            // A changed Studio switch must not hold up every start on the PC. Leave running tests alone.
            if st.direct_failures >= 2 {
                let queued = st.open().filter(|w| st.direct(w.n)).map(|w| w.n);
                for n in queued.collect::<Vec<_>>() {
                    if let Some((_, Some(key))) = st.jobs.get_mut(&n) {
                        key.1 = "window";
                    }
                }
            }
            let paused = || self.home.dir.join("pause").exists();
            // For a moment of an install there is no kit.exe at all: that is no new one
            let other = made().filter(|m| mine.as_ref() != Some(m));
            newer = other.map(|_| newer.unwrap_or_else(Instant::now));
            // Said once, it stands: from then on threads leave their jobs to the next hub
            let new_kit = st.closed == Some(NEW_KIT)
                || newer.is_some_and(|since| hands_over(since.elapsed(), &st.seats));
            st.closed = new_kit
                .then_some(NEW_KIT)
                .or_else(|| self.full().then_some(DISK))
                .or_else(|| paused().then_some("the owner has paused kit"));
            let second = told.map(|t| t.elapsed().as_secs_f64());
            if second.is_none_or(|s| s >= 1.0) {
                told = Some(Instant::now());
                if st.waiting().next().is_none() {
                    st.trouble = None; // nobody needs what does not go
                }
                st.guess.take_if(|g| now_ms().saturating_sub(g.since) > 60_000); // he has gone, or his job has been here
                st.given = self.given();
                st.most = line::most(st.given.is_none(), his, all as usize);
                for w in st.open().cloned().collect::<Vec<_>>() {
                    let never = line::never(1 + st.copies(&w), st.most);
                    if never.is_some() {
                        st.jobs.entry(w.n).and_modify(|(_, key)| *key = None);
                        threads.spawn(move || self.without_studio(w.n, never));
                    }
                }
                for s in st.seats.values_mut() {
                    let Some(p) = &s.studio else { continue };
                    s.sample(p.cpu(), p.gb(), p.game.load(Relaxed), second.unwrap_or(1.0));
                }
                let was = std::mem::replace(&mut idle, win::idle());
                let ours = st.seats.values().map(|s| s.burns).sum();
                let spare = (idle - was) / second.unwrap_or(1.0);
                beside = line::beside(beside, all, spare, ours);
                // Memory is the wall and not the processor: the biggest first, and the next one when Windows is through with it (F361)
                let lends = LENT - st.seats.values().map(Seat::lent).sum::<f64>();
                if spare > 2.0
                    && Instant::now() >= packs
                    && lends > 0.5
                    && st.short(win::memory())
                    && let big = st.seats.values_mut().filter(|s| s.packs())
                    && let Some(s) = big.max_by(|a, b| a.gb.total_cmp(&b.gb))
                {
                    packs = Instant::now() + Duration::from_secs_f64(3.0 * s.gb);
                    (s.was, s.needs, s.calm) = (s.gb, s.gb - (s.gb * 0.6).min(lends), 0);
                    let program = s.studio.clone();
                    threads.spawn(move || program.map(|p| p.pack()));
                }
                st.seats.values().filter_map(|s| s.studio.as_ref()).for_each(|p| p.rank(beside));
                self.tell(&st);
            }
            if Instant::now() > sweep && st.closed != Some(NEW_KIT) {
                sweep = Instant::now() + EMPTY;
                threads.spawn(|| self.sweep());
            }
            if !(st.jobs.is_empty() && st.seats.is_empty()) {
                busy = Instant::now();
            }
            // One start after the other: they wait for each other's sign-in anyway, and until then the jobs may be done.
            let starts = st.seats.values().any(|s| s.state == "starts");
            let rest = st.rest(studio::FAILED.load(Relaxed));
            st.full.clear();
            if st.closed.is_none()
                && !starts
                && st.started.is_none_or(|t| t.elapsed().as_secs() >= rest)
                && let memory = win::memory()
                && let w = st.pick(None, memory)
                && let Some(needs) =
                    w.as_ref().map_or(st.ahead(None, memory), |w| Some(st.needs(w)))
            {
                let burnt = st.seats.values().map(|s| s.burns).sum();
                match line::pays(all, burnt, st.seats.len()) {
                    Ok(()) => {
                        next += 1;
                        let previous = st.started.replace(Instant::now());
                        let mut seat =
                            Seat { state: "starts", since: now_ms(), needs, ..Seat::default() };
                        if let Some(w) = w.filter(|w| st.has_window(w)) {
                            st.served.insert(w.chat.clone(), now_ms());
                            seat.copies = st.copies(&w);
                            seat.job = Some(w);
                        }
                        st.seats.insert(next, seat);
                        threads.spawn(move || self.seat(next, previous));
                    }
                    Err(why) => st.full = why,
                }
            }
            if st.seats.is_empty() && (new_kit || busy.elapsed() > EMPTY) {
                self.tell(&st);
                return new_kit;
            }
            // Memory that comes back rings no bell: with a job or a guess that may want a new Studio it looks 18 times a second. Else once, for all
            // that is written or looked at each second, and for a ring that got lost.
            let wants = st.guess.is_some() || st.waiting().any(|w| !st.taken(w));
            drop(st);
            sleep(Duration::from_millis(5));
            let second = Duration::from_secs(1);
            let left = second.saturating_sub(told.map_or(second, |t| t.elapsed()));
            let most = if wants { left.min(Duration::from_millis(50)) } else { left };
            watch.wait(Some(&self.lead), most);
        }
    }

    /// The file `floor`: the owner gives us the PC for some hours, so that only so many GB stay free. It counts for 90 minutes after it was
    /// last written: forgotten, it is no harm to the next day.
    fn given(&self) -> Option<f64> {
        let file = self.home.dir.join("floor");
        let age = fs::metadata(&file).ok()?.modified().ok()?.elapsed().ok()?;
        if age.as_secs() >= 90 * 60 {
            return None;
        }
        // Somebody writes it anew just now, and it is empty for a moment: half of our Studios would go (`too_many`)
        let gb: f64 = [0, 20, 40].iter().find_map(|ms| {
            sleep(Duration::from_millis(*ms));
            fs::read_to_string(&file).ok()?.trim().parse().ok()
        })?;
        (gb >= 1.0).then_some(gb)
    }

    /// A new job in the line, and what it asks of the PC; `None` there: it needs no Studio (any more).
    /// One whose folder can not be read goes to a Studio, too: there it gets its answer.
    fn look(&self, n: u32) -> Option<(Wait, Option<MemoryKey>)> {
        let job = self.home.waits(n)?;
        let c = job.call().unwrap_or_default();
        let old = c.saves.iter().filter_map(|w| w.old.as_deref());
        let files = ["call.json", "job.luau", &c.copy].map(Path::new);
        // Sent before the PC was started: later, a file of zeros is his own
        if c.sent < now_ms().saturating_sub(win::uptime())
            && job.once().is_none()
            && files.into_iter().chain(old).any(|f| emptied(&job.dir.join(f)))
        {
            if job.end(&Answer::short(Verdict::Broken, EMPTIED)).is_ok() {
                self.log(&job, now_ms(), None);
                let _ = File::create(job.path("call.json")); // its name in `same/` is a link to this: empty, and the same call makes a new job
            }
            return None;
        }
        let (mut parts, own) = self.parts(&c);
        let file = !own.is_empty() && world(&own) == "file";
        let file = file && (c.after.is_none() || own[0].kind == Kind::Tree);
        let needs_none = job.has("played.json") || file;
        let file = job.path(&c.copy);
        parts.extend(own);
        let mut key = (!needs_none).then(|| memory_key(&c, &file, &parts));
        if let Some((_, world, 2.., ..)) = &mut key
            && !c.copy.to_ascii_lowercase().ends_with(".rbxlx")
            && window::direct(&parts, job.tries(), c.after)
            && !job.has("direct")
        {
            *world = "direct";
        }
        let (place, measures) = (lies(&c, &file), parts.iter().any(|p| p.measure));
        // A Studio that holds a game has no window: such a job plays all from the start.
        let after = c.after.filter(|_| !window::needed(&parts));
        Some((Wait { n, chat: c.chat, after, sent: c.sent, place, measures }, key))
    }

    /// What the jobs before have played that it goes on with, and its own. Empty when the text can not be read: `play` says why.
    fn parts(&self, call: &Call) -> (Vec<Part>, Vec<Part>) {
        let before = levels(&self.home, call).unwrap_or_default().concat();
        let own = own_parts(call, &before).unwrap_or_default();
        (before, own)
    }

    /// The thread of one Studio, from its start to its end. One with a window comes with the place of its job open (F265).
    fn seat(&self, id: usize, previous: Option<Instant>) {
        let seat = Chair { hub: self, id }; // whatever happens below, its job is free again and the seat is gone
        // Started without Roblox it hangs for a minute, and signs in at some moment after that. So we look first.
        if !roblox_answers() {
            return self.no_start(AWAY.into(), previous);
        }
        let n = self.state().seats.get(&id).and_then(|s| s.job.as_ref().map(|j| j.n));
        let its = n.and_then(|n| self.home.waits(n));
        let started = match &its {
            None if n.is_some() => return,
            None => Studio::start(&self.home),
            Some(job) => seat.for_window(job).and_then(|(quiet, parts)| {
                if self.state().direct(job.n) && !job.has("stop") {
                    job.mark("direct", "").map_err(at(&job.dir))?;
                    let result = window::server(&self.home, &quiet, &parts, job);
                    match &result {
                        Ok(_) => self.state().direct_failures = 0,
                        Err(why) if why == window::SPELLING || why == window::OLD_LOGIN => (),
                        Err(_) => self.state().direct_failures += 1,
                    }
                    result
                } else {
                    let needs = self.state().seats.get(&id).map_or(0.0, |s| s.needs);
                    window::start(&self.home, &quiet, &parts, needs)
                }
            }),
        };
        let mut studio = match started {
            Ok(studio) => studio,
            Err(why) => {
                // A reason other than the sign-in may be the job's own fault, like a screen of a size that does not exist: that costs it a try.
                if let Some(job) = its.filter(|_| !studio::no_jobs_fault(&why))
                    && matches!(seat.begin(&job), Ok(Some(_)))
                {
                    died(&job, why.clone());
                }
                self.state().over(id, None); // the next try needs room for Edit too
                return self.no_start(why, previous);
            }
        };
        self.state().trouble = None;
        seat.set(|s| (s.studio, s.since) = (Some(studio.program.clone()), now_ms()));
        let said = match its {
            Some(job) => seat.at_the_window(&mut studio, job),
            None => seat.work(&mut studio),
        };
        if let Err(why) = said {
            // In a job's folder it stands, too, unless it happened between two jobs
            let say = format!(
                "{} Studio {} is of no more use: {why}\n",
                win::today(),
                studio.program.pid
            );
            let _ = append(&self.home.dir.join("hub.log"), &say);
        }
        seat.is("ends");
        studio.begin(); // what its log has said since its last job
        self.state().uploads += studio.uploads;
        studio.end();
    }

    fn no_start(&self, why: String, previous: Option<Instant>) {
        if why == window::OLD_LOGIN {
            // No Studio started. The previous start already paid its wait, even on a full PC.
            self.state().started = previous;
            return;
        }
        let away = studio::no_jobs_fault(&why) && !roblox_answers();
        self.trouble(if away { AWAY.into() } else { why });
    }
    fn trouble(&self, why: String) {
        let mut st = self.state();
        st.guess = None; // one try
        let known = st.trouble.as_ref().filter(|(old, _)| *old == why).map(|(_, since)| *since);
        st.trouble = Some((why, known.unwrap_or_else(now_ms)));
    }

    /// The thread of a job that needs no Studio (any more). It may wait for the owner's yes for days. `never`: why it gets none.
    fn without_studio(&self, n: u32, never: Option<String>) {
        while let Some(job) = self.home.waits(n) {
            let closed = self.state().closed;
            if closed == Some(NEW_KIT) {
                return; // the next hub goes on with it
            }
            if closed.is_none() && !asks(&job.dir) {
                let began = now_ms();
                let over = never.clone().map_or_else(|| self.last_parts(&job), Err);
                let over = over.unwrap_or_else(|why| {
                    if job.end(&Answer::short(Verdict::Fail, why)).is_err() {
                        sleep(Duration::from_secs(5)); // the disk may be full: it stays in the line until its answer lies there
                    }
                    true
                });
                if over {
                    self.log(&job, began, None);
                }
            }
            sleep(Duration::from_millis(200));
        }
        self.state().jobs.remove(&n);
    }

    /// `false`: it waits for the owner's yes.
    fn last_parts(&self, job: &Folder) -> Result<bool, String> {
        let c = job.call()?;
        let before = levels(&self.home, &c)?.concat();
        let own = own_parts(&c, &before)?;
        let edits = before.iter().chain(&own).any(|p| p.kind == Kind::Edit);
        let nothing = (world(&own) == "file").then(|| Answer::short(Verdict::Ok, ""));
        let so_far = so_far(job)?.or(nothing);
        let so_far = so_far.ok_or("what this job has played is gone from its folder")?;
        let over = finish(&self.home, job, &c, &own, so_far, edits)?;
        // It has only read a place, and that is a good one.
        if own.iter().all(|p| matches!(p.kind, Kind::Tree | Kind::Diff { .. }))
            && c.after.is_none()
            && job.answer().is_some_and(|a| a.verdict == Verdict::Ok)
        {
            let file = job.path(&c.copy);
            let (place, mut st) = (lies(&c, &file), self.state());
            if !st.seats.values().any(|s| s.idle() && s.place == place) {
                let (name, .., size) = memory_key(&c, &file, &[]);
                let needs = st.sizes.need(&name, size, "edit", 1, false);
                st.guess = Some(Guess { file, place, needs, since: now_ms() });
                self.bell.notify_all();
            }
        }
        Ok(over)
    }

    fn tell(&self, st: &State) {
        let now = now_ms();
        let studio = |s: &Seat| {
            let part = s.studio.as_ref().filter(|_| s.state == "plays");
            let part = part.and_then(|p| Some(p.part.lock().ok()?.clone()));
            json!({"pid": s.studio.as_ref().map(|p| p.pid), "state": s.state, "job": s.job.as_ref().map(|j| j.n).or(s.held), "since": s.since,
                   "gb": s.gb, "cpu": s.burns, "needs": s.needs, "part": part, "window": s.job.as_ref().is_some_and(|j| st.has_window(j))})
        };
        let away = st.trouble.as_ref().filter(|t| t.0 == AWAY).map(|_| "no Studio can start");
        let all = st.closed.or(away);
        let whys = st.whys(win::memory()).into_iter();
        let waiting = whys.map(|(n, why)| json!({"job": n, "why": all.unwrap_or(&why)}));
        let what = |say: &str| match () {
            () if say == AWAY => "roblox",
            () if say.starts_with("login:") => "login",
            () if say.starts_with(studio::SLOW) => "slow",
            () => "studio",
        };
        let uploads =
            format!("Studio has tried {} times to upload textures of a map by itself", st.uploads);
        let trouble = [
            st.trouble.as_ref().map(|(say, at)| (what(say), say.as_str(), *at)),
            (st.closed == Some(DISK)).then_some(("disk", DISK, now)),
            (st.uploads > 0).then_some(("uploads", &uploads, now)),
        ];
        let trouble = trouble.into_iter().flatten();
        let trouble = trouble.map(|(what, say, at)| json!({"what": what, "say": say, "since": at}));
        let now = json!({"at": now, "pid": std::process::id(), "exe": std::env::current_exe().unwrap_or_default(),
                         "studios": st.seats.values().map(studio).collect::<Vec<_>>(),
                         "waiting": waiting.collect::<Vec<_>>(), "trouble": trouble.collect::<Vec<_>>()});
        let (new, file) = (self.home.dir.join("now.new"), self.home.dir.join("now.json"));
        let _ = fs::write(&new, now.to_string()).and_then(|()| fs::rename(&new, &file)); // somebody reads it just now: in a second again
    }

    /// The answer is out: the promise is kept. One line for the board, and for the sizes of the next jobs.
    fn log(&self, job: &Folder, began: u64, seat: Option<usize>) {
        let Some(a) = job.answer() else { return }; // could not be written: the job is tried again
        let key = self.state().jobs.get(&job.n).and_then(|(_, k)| k.clone());
        self.home.off_the_line(job.n);
        let Ok(c) = job.call() else { return };
        let (before, own) = self.parts(&c);
        let parts = [&before[..], &own].concat();
        let (place, world, players, picture, size) =
            key.unwrap_or_else(|| memory_key(&c, &job.path(&c.copy), &parts));
        let ok = a.verdict == Verdict::Ok;
        let verdict = if a.why.starts_with(STOPPED) { "STOPPED" } else { a.verdict.word() };
        let published = (1..).zip(&own).find_map(|(n, p)| {
            let Kind::Publish { place, draft } = p.kind else { return None };
            let went = a.parts.iter().find(|p| p.n == n && p.error.is_none())?;
            Some((place, draft, went.value.as_deref().and_then(version)))
        });
        let made = a.parts.iter().flat_map(|p| &p.files).next().map(|f| f.display().to_string());
        let picture = made.or(picture.then(String::new));
        let mut st = self.state();
        let seat = seat.and_then(|id| st.seats.get_mut(&id)).map(|s| {
            if let Some(p) = &s.studio {
                (s.gb, s.promised) = p.gb(); // the next choice of a job goes by it
            }
            s.most = s.most.max(s.gb);
            (s.most, s.was > 0.0)
        });
        // shortcut: a packed job teaches a guess that is 0.2 to 0.5 GB too low (`gb`); leave those out when one sort is packed each time
        let (most, packed) = seat.unzip();
        let line = json!({"job": job.n, "chat": c.chat, "cwd": c.cwd, "title": c.title, "place": place, "size": size, "verdict": verdict, "why": a.why, "sent": c.sent,
                          "began": began, "ended": now_ms(), "tries": job.tries(), "gb": most, "packed": packed, "world": world, "players": players, "picture": picture,
                          "saved": c.saves.first().filter(|_| ok).map(|s| &s.to), "published": published.map(|p| p.0),
                          "draft": published.map(|p| p.1), "version": published.and_then(|p| p.2)});
        st.sizes.learn(&line);
        drop(st);
        let day = self.home.dir.join("days").join(win::today() + ".jsonl");
        let _ = append(&day, &format!("{line}\n")).and_then(|()| flush(&day)); // a crash of the PC took eight minutes of it (F348)
    }
}

/// Another kit.exe lies there since `since`. Does the line stop for it? Jobs that come from then on wait until the last one that plays has ended:
/// 9 minutes on 27 Dec, for a new window (F396). So it stops in a moment when none plays, or when none has come for too long.
fn hands_over(since: Duration, seats: &BTreeMap<usize, Seat>) -> bool {
    let works = |s: &Seat| s.job.is_some() || s.held.is_some() || s.state == "starts";
    since > BESIDE || !seats.values().any(works)
}

/// 41 of "version 41 is live (was 40)".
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
        self.hub.lead.ring();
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
        self.hub.lead.ring();
    }

    /// Begins a job and plays it. `Some`: how it was called, and whether its game is held now. An error: this Studio is of no more use.
    fn one(&self, studio: &mut Studio, job: &Folder) -> Result<Option<(Call, bool)>, String> {
        let call = match self.begin(job) {
            Ok(Some(call)) => call,
            Ok(None) => return Ok(None),
            Err(why) => {
                // Its folder takes no writes. Another Studio would not help it, so this one goes on, and it comes again.
                self.hub.trouble(why);
                sleep(Duration::from_secs(5));
                return Ok(None);
            }
        };
        let held = self.play(studio, job, &call);
        self.hub.state().uploads += std::mem::take(&mut studio.uploads);
        Ok(Some((call, held.map_err(|why| died(job, why))?)))
    }

    /// Job after job until this Studio is of no more use (an error) or not needed any more.
    fn work(&self, studio: &mut Studio) -> Result<(), String> {
        let mut last: Option<(PathBuf, String)> = None; // the place as the job before has left it: it shall lie ready
        let (mut held, mut free, mut took) = (None, Instant::now(), HELD);
        self.is("empty");
        loop {
            self.set(|s| s.held = held);
            if let Some(job) = self.take(|st| st.pick(Some(self.id), win::memory())) {
                free = Instant::now();
                if let Some((call, on)) = self.one(studio, &job)? {
                    held = on.then_some(job.n);
                    let saved = job.path(&call.saved());
                    let its = |w: &Write| Some(&w.to) == call.place.as_ref();
                    let is = job.has("answer.json") && call.saves.iter().any(its) && saved.exists();
                    let file = if is { saved } else { job.path(&call.copy) };
                    last = Some((file.clone(), lies(&call, &file)));
                    (took, free) = (free.elapsed(), Instant::now());
                }
                self.hub.state().over(self.id, held);
                self.is(if held.is_some() { "held" } else { "empty" });
                continue;
            }
            let mut st = self.hub.state();
            let need = st.open().next().is_some();
            // An empty Studio is a guess at the next call. The PC gets short of memory: they go one by one, the last one last. But not at once:
            // it dips for 1 to 6 s when anybody's program starts, and a new Studio was there only after 30.
            let spare = held.is_none() && st.seats.values().filter(|s| s.idle()).count() > 1;
            let (memory, least) =
                (win::memory().0 + st.back().0, line::FLOOR_OF_ONE.min(st.floor()));
            let short = memory < if spare { st.floor() } else { least };
            let patience = if short { SHORT } else { EMPTY };
            let goes = st.closed.is_some() || memory < least / 2.0 || free.elapsed() > patience;
            if held.is_none()
                && last.is_none()
                && st.ahead(Some(self.id), win::memory()).is_some()
                && let Some(g) = st.guess.take()
            {
                (last, free) = (Some((g.file, g.place)), Instant::now());
            }
            if held.is_some() {
                let patience = if need { took.clamp(HELD_IN_NEED, HELD) } else { HELD };
                if goes || free.elapsed() > patience {
                    held = None;
                }
            } else if goes
                || st.too_many()
                || st.in_the_way(self.id, free.elapsed() > IDLE, win::memory())
            {
                st.seats.entry(self.id).and_modify(|s| s.state = "ends"); // at once, so that the next one counts one less
                return Ok(());
            } else if let Some((file, place)) = last.take() {
                drop(st);
                if need || short {
                    // Somebody waits, and there is no room for his job, or for others on this PC: this Studio gives back what it can.
                    self.is("closes");
                    self.set(|s| s.place.clear());
                    studio.close()?;
                    self.is("empty");
                } else if let Ok((quiet, _)) = self.hub.quiet(&file) {
                    // Nobody waits: the next call is mostly about the same place, so it is opened ahead.
                    self.is("opens");
                    self.set(|s| s.place = place); // from now on its jobs are for us
                    studio.open(&quiet)?;
                    self.is("ready");
                }
                continue;
            }
            let pause = Duration::from_millis(if need { 10 } else { 200 });
            drop(self.hub.bell.wait_timeout(st, pause));
        }
    }

    /// Its job, then those that want the same place, too. Each of them saves the start of a Studio.
    fn at_the_window(&self, studio: &mut Studio, mut job: Folder) -> Result<(), String> {
        let began = Instant::now();
        loop {
            self.one(studio, &job)?;
            self.hub.state().over(self.id, None);
            if studio.file().is_none() {
                return Ok(());
            }
            self.is("ready");
            let (long, played) = (began.elapsed().as_secs() > IN_A_ROW, Instant::now());
            let next = loop {
                let (memory, mut short) = (win::memory(), false);
                let pick = |st: &mut State| st.same_again(self.id, long, memory);
                match self.take(|st| pick(st).inspect_err(|e| short = *e).ok()) {
                    Some(next) => break next,
                    None if short && memory.0 >= line::FLOOR_OF_ONE && played.elapsed() < SHORT => {
                        sleep(Duration::from_millis(50));
                    }
                    None => return Ok(()),
                }
            };
            self.is("opens");
            let (quiet, parts) = self.for_window(&next)?;
            let needs = self.hub.state().seats.get(&self.id).map_or(0.0, |s| s.needs);
            window::again(studio, &quiet, &parts, needs)?;
            job = next;
        }
    }

    /// The file that Studio shall open for this job, and all parts that will run there.
    fn for_window(&self, job: &Folder) -> Result<(PathBuf, Vec<Part>), String> {
        let c = job.call()?;
        let (mut parts, own) = self.hub.parts(&c);
        let (quiet, _) = self.hub.quiet(&job.path(&c.copy))?;
        parts.extend(own);
        let changes = |p: &Part| matches!(p.kind, Kind::Edit | Kind::Studio { .. });
        let again = window::game(&parts).0 == 1 && !parts.iter().any(changes);
        self.set(|s| s.again = again);
        Ok((quiet, parts))
    }

    /// The next job for this Studio; from here on it is ours alone.
    fn take(&self, pick: impl FnOnce(&mut State) -> Option<Wait>) -> Option<Folder> {
        let mut st = self.hub.state();
        if st.closed.is_some() {
            return None;
        }
        let w = pick(&mut st)?;
        // The list is some milliseconds old: it may have got its answer since.
        let Some(job) = self.hub.home.waits(w.n) else {
            st.jobs.remove(&w.n);
            return None;
        };
        st.served.insert(w.chat.clone(), now_ms());
        let needs = st.needs(&w);
        st.guess.take_if(|g| g.place == w.place); // this was it
        let s = st.seats.get_mut(&self.id)?;
        (s.job, s.needs, s.most, s.since) = (Some(w), needs, s.gb, now_ms());
        (s.calm, s.was) = (0, 0.0);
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
                let mut died = fs::read_to_string(job.path("died")).unwrap_or_default();
                match unsaid(&died, job.tries()) {
                    0 => (),
                    n => died += &format!("kit itself ended {n}x, see hub.log in kit's folder"),
                }
                format!("Studio failed too often: {}. {files}", died.trim().replace('\n', "; "))
            }
            _ => {
                job.begin().map_err(at(&job.dir))?;
                return Ok(call.ok());
            }
        };
        self.end(job, &Answer::short(Verdict::Broken, why)).map(|_| None)
    }

    fn play(&self, studio: &mut Studio, job: &Folder, call: &Call) -> Result<bool, String> {
        let before = levels(&self.hub.home, call)?;
        let own = own_parts(call, &before.concat())?;
        let is = |of: fn(&Kind) -> bool| move |p: &Part| of(&p.kind);
        let web = is(|k| matches!(k, Kind::Game { web: true, .. }));
        let saves = own
            .iter()
            .any(is(|k| matches!(k, Kind::Save { .. } | Kind::Publish { .. } | Kind::Diff { .. })));
        let mut file = None;
        let place = job.path(&call.copy);
        let fail = |why: String| self.end(job, &Answer::short(Verdict::Fail, why));
        let (quiet, [bare, all]) = match self.hub.quiet(&place) {
            Ok(quiet) => quiet,
            Err(e) => return fail(format!("{} is not shown to Studio: {e}", call.what)),
        };
        if saves && quiet != place && place.extension().is_some_and(|e| e == "rbxlx") {
            return fail(format!(
                "{} is XML and has surfaces with maps: kit can play it, but not save it. Right: save it as .rbxl once",
                call.what
            ));
        }
        let held = self.hub.state().seats.get(&self.id).is_some_and(|s| s.held.is_some());
        if studio.server.is_none() && (!held || saves) {
            self.is("opens");
            self.set(|s| s.place.clear());
            if let Err(why) = studio.open(&quiet) {
                return self.refused(studio, job, call, &quiet, why);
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
                match studio.play(job, call, &parts, job.tries() < 2) {
                    End::Dead(why) => return Err(why),
                    End::Done { answer, .. } if answer.verdict != Verdict::Ok => {
                        let why = answer.why;
                        let why =
                            format!("to go on, kit played j{from} once more, and this time: {why}");
                        return self.end(job, &Answer::short(answer.verdict, why));
                    }
                    End::Done { saved, .. } => file = saved.or(file),
                }
            }
        }
        self.is("plays");
        if let Some(p) = own.iter().find(|p| web(p)) {
            let say = format!("line {}: the game may have changed something on the web\n", p.line);
            job.mark("once", &say).map_err(at(&job.dir))?;
        }
        if job.has("stop") {
            return fail(STOPPED.into());
        }
        let again = job.tries() < 2 && !before.iter().flatten().chain(&own).any(web);
        let (mut answer, saved, held) = match studio.play(job, call, &own, again) {
            End::Dead(why) => return Err(why),
            End::Done { answer, saved, held } => (answer, saved.or(file), held),
        };
        answer.bare(bare, all);
        let edits = before.iter().flatten().chain(&own).any(is(|k| *k == Kind::Edit));
        if !edits {
            self.set(|s| s.place = lies(call, &job.path(&call.copy)));
        }
        let own_name = job.path(&call.saved());
        if let Some(file) = saved.as_ref().filter(|f| **f != own_name) {
            fs::rename(file, &own_name).map_err(at(&own_name))?;
        }
        let saved = saved.map(|_| own_name);
        if let Some(file) = saved.as_ref().filter(|f| quiet != place || surfaces::any(f))
            && let Err(e) = place::ask("put_back", &[file, &quiet, file])
        {
            (answer.verdict, answer.why) = (Verdict::Fail, format!("not saved: {e}"));
        }
        if answer.verdict != Verdict::Ok {
            self.end(job, &answer)?;
        } else if saves && edits && saved.is_none() {
            return Err("all parts passed, but Studio gave no file to save".into());
        } else if own.iter().any(is(takes_time)) {
            saved.map_or(Ok(()), |file| flush(&file).map_err(at(&file)))?;
            note(job, &answer)?;
        } else {
            finish(&self.hub.home, job, call, &own, answer, edits)?;
            self.log(job);
        }
        Ok(held)
    }

    fn refused(
        &self,
        studio: &Studio,
        job: &Folder,
        call: &Call,
        shown: &Path,
        why: String,
    ) -> Result<bool, String> {
        let place = job.path(&call.copy);
        let fail = |more: String| {
            let why = format!("{} does not open. Studio: {why}. {more}", call.what);
            self.end(job, &Answer::short(Verdict::Fail, why))
        };
        if !studio.program.lives() || outside("", &why) {
            return Err(why);
        }
        if let Err(e) = place::ask("read", &[&place]) {
            return fail(format!("kit's own reader: {e}"));
        }
        let died = fs::read_to_string(job.path("died")).unwrap_or_default();
        if shown == place && refused_the_same_way(&died, &why) {
            return fail("A second Studio said the same, so it is the file".into());
        }
        Err(why)
    }

    /// It has its answer, and no game of it is held: `false`.
    fn end(&self, job: &Folder, answer: &Answer) -> Result<bool, String> {
        job.end(answer).map_err(at(&job.dir))?;
        self.log(job);
        Ok(false)
    }
    fn log(&self, job: &Folder) {
        let began = self.hub.state().seats.get(&self.id).map_or(0, |s| s.since);
        self.hub.log(job, began, Some(self.id));
    }
}

/// Does Roblox take connections? All three have to: `apis` answered while a Studio waited 21 s for each of the other two, and could not start.
/// Each is asked twice: on 24 Dec one connection of some hundred got lost, and the next one was there after 70 ms.
fn roblox_answers() -> bool {
    let names = "apis.roblox.com:443 www.roblox.com:443 auth.roblox.com:443";
    let names = std::env::var("KIT_ROBLOX").unwrap_or(names.into());
    let takes = |a| TcpStream::connect_timeout(&a, Duration::from_secs(3)).is_ok();
    let once = |n: &str| n.to_socket_addrs().is_ok_and(|all| all.take(2).any(takes));
    let one = |n: &str| once(n) || once(n);
    std::thread::scope(|threads| {
        let all: Vec<_> = names.split(' ').map(|n| threads.spawn(move || one(n))).collect();
        all.into_iter().all(|t| t.join().unwrap_or(false))
    })
}

/// So many deaths for a reason outside of the job are free. Then they count, too: nothing turns for ever, and it may be the job after all
/// that ends the link helper, and with it all Studios of the hub.
const FREE: usize = 5;

/// A game of the job before that does not end (F301), the link helper that has ended under all Studios (F266), or a start that only takes long
/// (F401): no fault of the job.
/// `died`: its deaths so far, a line each.
fn outside(died: &str, why: &str) -> bool {
    let is = |why: &str| {
        why.starts_with(studio::BEFORE)
            || [crate::link::ENDED, studio::SLOW].iter().any(|w| why.contains(w))
    };
    is(why) && died.lines().filter(|l| is(l)).count() < FREE
}

fn refused_the_same_way(died: &str, why: &str) -> bool {
    let why = why.replace('\n', " ");
    why.contains("Couldn't open the file: ") && died.lines().any(|before| before == why)
}

/// So many of a job's tries have no death in `died`: they were lost with kit itself, whose own end leaves no line there.
fn unsaid(died: &str, tries: usize) -> usize {
    let free = died.lines().filter(|l| outside("", l)).count().min(FREE);
    (tries + free).saturating_sub(died.lines().count())
}

/// Written down for the answer of a job that fails three times. What is no fault of the job, also while Roblox is away, costs it no try.
fn died(job: &Folder, why: String) -> String {
    let why = why.replace('\n', " ");
    let before = fs::read_to_string(job.path("died")).unwrap_or_default();
    if outside(&before, &why) || !roblox_answers() {
        let _ = fs::write(job.path("tries"), "x".repeat(job.tries().saturating_sub(1)));
    }
    let _ = append(&job.path("died"), &format!("{why}\n"));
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
            (p.kind, p.code) = (Kind::Keep, String::new()); // stands for "nothing to play": the part keeps its number, for `R`
        }
    }
    all.push(own);
    Ok(all)
}

fn memory_key(call: &Call, file: &Path, parts: &[Part]) -> MemoryKey {
    let place = call.place.as_ref().map_or(call.what.clone(), |p| p.display().to_string());
    let picture = parts.iter().any(|p| matches!(p.kind, Kind::Shot { .. }));
    (place, world(parts), window::most(parts).into(), picture, weight(file))
}

/// How much memory a place asks for, told in bytes of the towns that `Sizes::need` knows. It goes by the things in it, and a file says at its
/// beginning how many those are: a town of 53.5 MB with 388,859 takes 5.1 GB, chapters of 28 to 51 MB with 3,300, big meshes and scripts,
/// 1.4 to 2.5 (F355). Those above the town's take half as much: a whole world, 44.5 MB with 1,131,635, took 10.0 and not 16.5 (F357).
fn weight(file: &Path) -> u64 {
    let (all, mut head) = (bytes(file), [0; 24]);
    let read = fs::File::open(file).and_then(|mut f| f.read_exact(&mut head));
    if read.is_err() || !head.starts_with(b"<roblox!") {
        return all; // as text: nobody has counted
    }
    const TOWN: u64 = 388_859;
    let things = u32::from_le_bytes([head[20], head[21], head[22], head[23]]).into();
    (138 * TOWN.min(things) + 70 * things.saturating_sub(TOWN)).max(all.min(line::LIGHT))
}

/// The words by which the line knows what lies open: the place's path and its size. A wrong guess costs one opening, `Studio::open` compares.
fn lies(call: &Call, file: &Path) -> String {
    format!("{} {}", call.place.clone().unwrap_or(call.cwd.join(&call.what)).display(), bytes(file))
}

fn bytes(file: &Path) -> u64 {
    fs::metadata(file).map_or(0, |m| m.len())
}

/// What a job needs at least: no Studio, a place, its game, a window.
fn world(parts: &[Part]) -> &'static str {
    let any = |of: fn(&Kind) -> bool| parts.iter().any(|p| of(&p.kind));
    match () {
        () if window::needed(parts) => "window",
        () if any(|k| starts(k) || *k == Kind::NoErrors) => "game",
        () if any(|k| !of_the_hub(k)) => "edit",
        () => "file",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::Made;

    /// Red when a file full of meshes counts as a town: jobs on the owner's chapters waited for 5.7 GB, and took 2.
    #[test]
    fn a_big_file_with_few_things_is_light() {
        let file = std::env::temp_dir().join(format!("kit-weight-{}", std::process::id()));
        let weigh = |magic: &[u8], things: u32| {
            fs::write(&file, [magic, &[0; 6], &things.to_le_bytes()].concat()).unwrap();
            fs::OpenOptions::new().write(true).open(&file).unwrap().set_len(51_000_000).unwrap();
            weight(&file)
        };
        let binary = b"<roblox!\x89\xff\r\n\x1a\n";
        assert_eq!([weigh(binary, 3_359), weigh(binary, 388_859)], [25_000_000, 53_662_542]);
        assert_eq!(weigh(binary, 1_131_635), 105_656_862, "10.9 GB in its game, and it took 10.0");
        assert_eq!(weigh(b"<roblox xmlns:", 3_359), 51_000_000);
        fs::remove_file(&file).unwrap();
        assert_eq!(weight(&file), 0);
    }

    #[test]
    fn the_board_gets_the_version_out_of_what_publish_says() {
        assert_eq!(version("version 41 is live (was 40)"), Some(41));
        assert_eq!(version("saved as version 41, not live (newest before: 40)"), Some(41));
        assert_eq!(version("yes"), None);
    }

    /// Red when a job pays for the end of the link helper, or when that goes on for ever.
    #[test]
    fn what_is_no_fault_of_the_job_costs_no_try() {
        let helper = format!("the open place does not answer: {}", crate::link::ENDED);
        let slow = format!("part 3, {}another Studio has not signed in yet", studio::SLOW);
        for why in [&*helper, "after the job before: Studio hangs", &slow] {
            let line = format!("{why}\n");
            assert!(
                outside("", why) && outside(&("Studio hangs\n".repeat(2) + &line.repeat(4)), why)
            );
            assert!(!outside(&line.repeat(5), why));
        }
        for own in ["Studio has ended", "Studio hangs", "the game has not said a word more"] {
            assert!(!outside("", own));
        }
    }

    /// Red when the first thread looks at the line all the time though nothing happens (200 times a second cost 2 % of a core), also when the bell
    /// stays rung behind its first ring; and when something wakes it only with the look of the next second: a new job (it watches another folder),
    /// or one that its Studio is done with (no bell is handed over, or nobody rings).
    #[test]
    fn the_first_thread_sleeps_until_something_happens() {
        let dir = std::env::temp_dir().join(format!("kit-test-lead-{}", std::process::id()));
        let (state, bell, quiets) = (Mutex::default(), Condvar::new(), Mutex::default());
        let (home, lead) = (Home::at(dir.clone()).unwrap(), win::Bell::new().unwrap());
        let (hub, source) = (Hub { home, state, bell, lead, quiets }, dir.join("kit.exe"));
        fs::write(&source, "old").unwrap();
        hub.lead.ring();
        // A job that waits for the owner's yes: it needs no Studio, and its thread leaves it in the list
        let job = |n: u32| {
            let job = Folder { dir: dir.join("jobs").join(n.to_string()), n };
            fs::create_dir_all(&job.dir).unwrap();
            fs::write(job.path("call.json"), serde_json::to_vec(&Call::default()).unwrap())
                .unwrap();
            fs::write(job.path("job.luau"), "--@ tree").unwrap();
            fs::write(job.path("asks"), "{}").unwrap();
            job
        };
        let known = |n: u32| hub.state().jobs.get(&n).is_some_and(|(_, key)| key.is_none());
        let told = || win::changed(&dir.join("now.json")).ok();
        // ms from what `act` does until the first thread has the job, right behind its look of each second. The best of five: the PC may be full
        let quickest = |first: u32, act: &dyn Fn(&Folder)| {
            let one = |n| {
                let (job, before) = (job(n), told());
                while told() == before {
                    sleep(Duration::from_millis(1));
                }
                sleep(Duration::from_millis(30));
                let began = Instant::now();
                act(&job);
                while !known(n) {
                    sleep(Duration::from_millis(1));
                }
                began.elapsed().as_millis()
            };
            (first..first + 5).map(one).find(|ms| *ms < 400)
        };
        let (before, began) = (win::WAITS.get(), Instant::now());
        let (new, played, goes_on, stands) = std::thread::scope(|threads| {
            let tries = threads.spawn(|| {
                sleep(Duration::from_millis(1500));
                let new = quickest(1, &|job| hub.home.on_the_line(job).unwrap());
                let played = quickest(11, &|job| {
                    let wait = Wait { n: job.n, ..Wait::default() };
                    let key = (String::new(), "game", 1, false, 0);
                    let seat = Seat { state: "plays", job: Some(wait.clone()), ..Seat::default() };
                    let mut st = hub.state();
                    st.jobs.insert(job.n, (wait, Some(key)));
                    st.seats.insert(1, seat);
                    drop(st);
                    hub.home.on_the_line(job).unwrap();
                    sleep(Duration::from_millis(100)); // its name has rung: from here on only its Studio can
                    let chair = Chair { hub: &hub, id: 1 };
                    hub.state().over(1, None);
                    chair.is("empty");
                    std::mem::forget(chair); // it would ring once more
                    while !known(job.n) {
                        sleep(Duration::from_millis(1));
                    }
                    hub.state().seats.clear();
                });
                let plays = Seat { job: Some(Wait::default()), ..Seat::default() };
                fs::remove_file(&source).unwrap(); // the moment between the two renames of an install
                hub.lead.ring();
                sleep(Duration::from_millis(200));
                hub.state().seats.insert(1, plays);
                fs::write(&source, "a new kit").unwrap();
                sleep(Duration::from_millis(1200));
                let goes_on = hub.state().closed.is_none();
                hub.state().over(1, None);
                hub.lead.ring();
                sleep(Duration::from_millis(300));
                let stops = hub.state().closed == Some(NEW_KIT);
                hub.state().over(1, Some(7));
                hub.lead.ring();
                sleep(Duration::from_millis(300));
                let stands = stops && hub.state().closed == Some(NEW_KIT);
                hub.state().seats.clear(); // so it ends
                (new, played, goes_on, stands)
            });
            assert!(std::thread::scope(|threads| hub.lead(threads, &source)));
            tries.join().unwrap()
        });
        assert!(goes_on, "the line stands still for a new kit while a job plays");
        assert!(stands, "a new kit does not take over at once, or the line opens again behind it");
        let looks = win::WAITS.get() - before;
        assert!(
            looks > 0 && u64::from(looks) < 40 + 3 * began.elapsed().as_secs(),
            "{looks} looks"
        );
        assert!(new.is_some(), "a new job waits for the look of the next second");
        assert!(played.is_some(), "a job that has played waits for the look of the next second");
        fs::remove_dir_all(dir).unwrap();
    }

    /// Red when a new kit stops the line while a job plays, a game is held or a Studio starts, or when it never gets its turn on a PC that is never idle.
    #[test]
    fn a_new_kit_takes_over_when_no_job_plays() {
        let seat =
            |s: Seat| BTreeMap::from([(1, Seat { state: "ready", ..Seat::default() }), (2, s)]);
        let free = seat(Seat { state: "empty", ..Seat::default() });
        assert!(hands_over(Duration::ZERO, &free) && hands_over(Duration::ZERO, &BTreeMap::new()));
        for busy in [
            Seat { job: Some(Wait::default()), ..Seat::default() },
            Seat { held: Some(7), ..Seat::default() },
            Seat { state: "starts", ..Seat::default() },
        ] {
            let busy = seat(busy);
            assert!(!hands_over(BESIDE, &busy) && hands_over(BESIDE * 2, &busy));
        }
    }

    #[test]
    fn f405_a_map_that_two_studios_refuse_alike_is_at_fault_and_one_refusal_is_not_enough() {
        let refusal =
            |said: &str| format!("Failed to open the place: Couldn't open the file: {said}");
        let ours = refusal("Invalid id 191/1 while\ndeserializing instances");
        let line = format!("{}\n", ours.replace('\n', " "));
        assert!(refused_the_same_way(&line, &ours));
        assert!(refused_the_same_way(&format!("{line}Studio hangs\n"), &ours));
        assert!(!refused_the_same_way("", &ours));
        assert!(!refused_the_same_way(&line, &refusal("Malformed data")));
        assert!(!refused_the_same_way("Studio hangs\n", "Studio hangs"));
    }

    /// Red when BROKEN names only the link helper, and kit itself had ended three times (job 830 of the night of 24 Dec).
    #[test]
    fn a_try_without_a_death_was_lost_with_kit_itself() {
        let helper = format!("{}\n", crate::link::ENDED);
        let hangs = "Studio hangs\n";
        for (died, tries, own) in [
            ("", 3, 3),
            (&*helper, 3, 3),
            (&*hangs.repeat(3), 3, 0),
            (&*(helper.repeat(5) + hangs), 3, 2),
        ] {
            assert_eq!(unsaid(died, tries), own, "{died}");
        }
        assert_eq!(unsaid(&helper.repeat(8), 3), 0, "only five are free");
    }

    /// Red when a crash of the PC is taken for a fault of his place (42 jobs of 24 Dec), when a job plays three times for it, or when the same call
    /// gets that answer for ever.
    #[test]
    fn what_a_crash_of_the_pc_has_emptied_is_to_be_sent_again() {
        let dir = std::env::temp_dir().join(format!("kit-test-crash-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (state, bell, quiets) = (Mutex::default(), Condvar::new(), Mutex::default());
        let lead = win::Bell::new().unwrap();
        let hub = Hub { home: Home::at(dir).unwrap(), state, bell, lead, quiets };
        let make = |text: String, sent: u64| {
            let job = hub.home.new_folder().unwrap();
            fs::write(job.path("place.rbxl"), "<roblox!").unwrap();
            let call = Call { copy: "place.rbxl".into(), text, sent, ..Call::default() };
            match hub.home.make(&call, &job).unwrap() {
                Made::New(job) => Some(job),
                Made::Same { .. } => None,
            }
        };
        let send = |lost: &str, sent: u64| {
            let text = || format!("--@ edit\nreturn \"{lost} {sent}\"");
            let job = make(text(), sent).unwrap();
            if !lost.is_empty() {
                let size = fs::metadata(job.path(lost)).map_or(9, |m| m.len());
                fs::write(job.path(lost), vec![0; size as usize]).unwrap();
            }
            let plays = hub.look(job.n).is_some();
            (plays, job.answer().map(|a| a.verdict), make(text(), now_ms()).is_some())
        };
        assert_eq!(send("", 0), (true, None, false));
        assert_eq!(send("place.rbxl", now_ms()), (true, None, false), "his own is empty");
        for lost in ["place.rbxl", "job.luau", "call.json"] {
            assert_eq!(send(lost, 0), (false, Some(Verdict::Broken), true), "{lost}");
        }
    }

    #[test]
    fn direct_mark_sends_the_next_start_to_edit() {
        let dir = std::env::temp_dir().join(format!("kit-test-direct-{}", std::process::id()));
        let (state, bell, quiets) = (Mutex::default(), Condvar::new(), Mutex::default());
        let lead = win::Bell::new().unwrap();
        let hub = Hub { home: Home::at(dir.clone()).unwrap(), state, bell, lead, quiets };
        // Skipping a direct start must not restart the five-minute wait after earlier failures.
        let previous = Instant::now().checked_sub(Duration::from_secs(301));
        hub.state().started = Some(Instant::now());
        hub.no_start(window::OLD_LOGIN.into(), previous);
        {
            let st = hub.state();
            assert!(st.trouble.is_none());
            assert_eq!(st.started, previous);
            assert!(st.started.is_none_or(|t| t.elapsed().as_secs() >= st.rest(7)));
        }
        for (copy, expected) in [("a.rbxl", "direct"), ("b.rbxlx", "window")] {
            let job = hub.home.new_folder().unwrap();
            fs::write(job.path(copy), copy).unwrap();
            let call = Call {
                copy: copy.into(),
                what: copy.into(),
                text: "--@ game players=2\n--@ server\nx:AddPlayers(1)".into(),
                sent: now_ms(),
                ..Call::default()
            };
            hub.home.make(&call, &job).unwrap();
            let route = || hub.look(job.n).unwrap().1.unwrap().1;
            assert_eq!(route(), expected);
            assert_eq!(hub.look(job.n).unwrap().1.unwrap().2, 3, "one comes later");
            job.mark("direct", "").unwrap();
            assert_eq!(route(), "window");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    fn waiting(worlds: &[&'static str]) -> State {
        let mut st = State { most: 8, ..State::default() };
        for (n, world) in (1..).zip(worlds) {
            let wait = Wait { n, sent: now_ms(), ..Wait::default() };
            st.jobs.insert(n, (wait, Some((String::new(), world, 1, false, 0))));
        }
        st
    }
    fn waits_long(st: &mut State, n: u32) {
        st.jobs.get_mut(&n).unwrap().0.sent -= PASSED + 1;
    }

    #[test]
    fn a_guess_never_goes_before_a_job() {
        let mut st = State { most: 8, ..State::default() };
        let (file, place) = ("".into(), "Town 5".into());
        st.guess = Some(Guess { file, place, needs: 1.0, since: 0 });
        let memory = (7.5, 40.0);
        assert_eq!(st.ahead(None, memory), Some(1.0));
        assert_eq!(st.ahead(None, (6.5, 40.0)), None, "the 6 GB of the others");
        st.jobs = waiting(&["edit"]).jobs;
        assert_eq!(st.ahead(None, memory), None, "a job waits");
        st.jobs.clear();
        st.seats.insert(1, Seat { state: "ready", gb: 0.8, ..Seat::default() });
        assert_eq!(st.ahead(None, memory), None, "one is idle and can open it");
        let it = [6.1, 6.3].map(|free| st.ahead(Some(1), (free, 40.0)));
        assert_eq!(
            it,
            [None, Some(1.0)],
            "it holds 0.8 already, and the 6 GB stay free for it, too"
        );
        // A window needs 4 GB more than the 3 that stay free, and the idle one holds 0.8.
        st.jobs = waiting(&["window"]).jobs;
        let goes = [6.0, 6.5, 7.5].map(|free| st.in_the_way(1, false, (free, 40.0)));
        assert_eq!(goes, [false, true, false], "only when that makes the room");
        st.seats.insert(2, Seat { state: "ends", gb: 0.8, ..Seat::default() });
        let goes = st.in_the_way(1, false, (6.5, 40.0));
        assert!(!goes, "what the first one held is enough, and comes back");
    }

    #[test]
    fn a_job_is_left_to_the_idle_studio_in_which_its_place_lies() {
        let mut st = waiting(&["edit"]);
        st.jobs.get_mut(&1).unwrap().0.place = "Town 5".into();
        for (id, place) in [(1, "Hill 5"), (2, "Town 5")] {
            st.seats.insert(id, Seat { state: "ready", place: place.into(), ..Seat::default() });
        }
        let memory = (20.0, 40.0);
        assert_eq!(st.pick(Some(1), memory), None);
        assert!(st.pick(Some(2), memory).is_some());
        st.jobs.get_mut(&1).unwrap().0.sent -= 1000;
        assert!(st.pick(Some(1), memory).is_some(), "that one does not come: it waits no longer");
        st.jobs.get_mut(&1).unwrap().0.sent += 1000;
        st.seats.get_mut(&1).unwrap().place = "Town 5".into();
        assert!(st.pick(Some(1), memory).is_some(), "two hold it: neither waits for the other");
        st.seats.get_mut(&1).unwrap().place = "Hill 5".into();
        let (mut second, key) = st.jobs[&1].clone();
        second.n = 2;
        st.jobs.insert(2, (second, key));
        assert_eq!(st.pick(Some(1), memory).map(|w| w.n), Some(2), "it can take only one of them");
    }

    /// Red when a second Studio starts in the memory that an idle one takes next: it would find no room for a job, and go again.
    #[test]
    fn a_new_studio_leaves_the_idle_one_its_memory() {
        let mut st = waiting(&["edit", "edit"]);
        st.seats.insert(1, Seat { state: "empty", gb: 0.4, ..Seat::default() });
        assert!(st.pick(Some(1), (3.5, 40.0)).is_some());
        let new = [7.1, 7.3].map(|free| st.pick(None, (free, 40.0)).is_some());
        assert_eq!(
            new,
            [false, true],
            "0.4 more for the idle one, 0.8 for the new one, 6 stay free"
        );
    }

    /// Red when idle Studios keep the memory that the waiting jobs need, when more go than must, or when the last one goes, too.
    #[test]
    fn idle_studios_go_when_they_hold_the_room_of_a_job() {
        let mut st = waiting(&["game"; 12]);
        (st.given, st.most) = (Some(3.5), 16);
        st.jobs.values_mut().for_each(|(_, key)| key.as_mut().unwrap().3 = true); // a picture: 1.8 GB
        for id in 1..=10 {
            let job = (id < 3).then(|| st.jobs[&(id as u32)].0.clone());
            let (state, gb) = if id < 3 { ("plays", 1.2) } else { ("empty", 0.47) };
            st.seats.insert(id, Seat { state, gb, job, needs: 1.8, ..Seat::default() });
        }
        let memory = (5.2, 40.0);
        assert_eq!(st.pick(Some(3), memory), None, "1.3 GB more, 0.5 to give");
        assert!(!st.in_the_way(3, false, memory), "one of the two may end in a moment");
        let mut gone = 0;
        while st.in_the_way(3 + gone, true, memory) {
            st.seats.get_mut(&(3 + gone)).unwrap().state = "ends";
            gone += 1;
        }
        assert_eq!(gone, 2);
        assert!(st.pick(Some(5), (5.2 + st.back().0, 40.0)).is_some());
        st.seats.retain(|id, _| [1, 2, 10].contains(id));
        assert!(!st.in_the_way(10, true, memory), "nobody would be left to take it");
    }

    /// Red when a game is packed though it still loads, measures, or nobody lacks memory; when one that has just taken its memory back is packed again
    /// and again; and when one that was packed still has a claim on all it held before: the job that waits would never begin.
    #[test]
    fn a_game_gives_back_what_it_does_not_touch_when_memory_is_short() {
        let mut st = waiting(&["game"; 2]); // 1.3 GB each
        let job = Some(st.jobs[&1].0.clone());
        let game =
            |gb, needs| Seat { state: "plays", gb, needs, calm: 3, game: true, ..Seat::default() };
        let plays = || Seat { job: job.clone(), ..game(5.2, 5.8) };
        assert!(plays().packs() && Seat { state: "held", held: Some(1), ..game(5.2, 5.8) }.packs());
        assert!(!Seat { calm: 2, ..plays() }.packs(), "it still loads");
        assert!(!Seat { game: false, ..plays() }.packs(), "a game that starts needs all of Edit");
        let measures = Some(Wait { measures: true, ..Wait::default() });
        assert!(!Seat { job: measures, ..plays() }.packs());
        let packed = |gb| Seat { was: 5.2, calm: 60, job: job.clone(), ..game(gb, 2.1) };
        assert!(!packed(1.8).packs() && packed(2.2).packs(), "once more when it has grown");
        assert!(!Seat { calm: 59, ..packed(2.2) }.packs(), "it touches that much");
        assert!((packed(0.9).lent() - 3.1).abs() < 0.01 && packed(5.3).lent() == 0.0);

        st.seats.insert(1, plays());
        assert!(!st.short((8.0, 40.0)), "0.6 it may still take, 1.3 for the next, 6 stay free");
        assert!(st.short((7.8, 40.0)), "the next one waits");
        st.seats.insert(1, packed(0.4));
        assert!(!st.short((9.1, 40.0)), "it claims 1.7 now, not 5.4");
        assert!(st.short((5.9, 40.0)) && waiting(&[]).short((5.9, 40.0)), "others took memory");
    }

    /// Red when a Studio picks the job once more that it has just played: it closed its place then, though the next job wanted the same.
    #[test]
    fn a_job_that_is_over_is_not_picked_again() {
        let mut st = waiting(&["edit", "edit"]);
        let next = |st: &mut State| st.pick(Some(1), (20.0, 40.0));
        st.seats.insert(1, Seat { state: "plays", ..Seat::default() });
        let job = next(&mut st);
        assert_eq!(job.as_ref().map(|w| w.n), Some(1));
        st.seats.get_mut(&1).unwrap().job = job;
        st.over(1, Some(7));
        assert_eq!((st.seats[&1].held, st.seats[&1].job.is_none()), (Some(7), true));
        st.over(1, None);
        assert_eq!(next(&mut st).map(|w| w.n), Some(2));
    }

    #[test]
    fn a_job_too_big_is_passed_but_not_for_ever() {
        let mut st = waiting(&["edit", "window", "edit"]);
        let one = Seat { job: Some(st.jobs[&1].0.clone()), needs: 0.8, gb: 0.8, ..Seat::default() };
        st.seats.insert(1, one);
        let memory = (8.0, 40.0);
        let new = |st: &mut State, memory| st.pick(None, memory).map(|w| w.n);
        assert_eq!(new(&mut st, memory), Some(3), "the window needs 4 GB, 2 are to give");
        waits_long(&mut st, 2);
        assert_eq!(new(&mut st, memory), None, "beside nobody it fits, so now it waits for that");
        let whys: Vec<String> = st.whys(memory).into_iter().map(|(_, why)| why).collect();
        assert_eq!(
            whys, // red when one says the need of another
            [
                "needs 4.0 GB of memory, 2.0 to give and 6 stay free; 1 at work",
                "j2 has waited longer and needs 4.0 GB: it goes first"
            ]
        );
        assert_eq!(
            st.whys((5.0, 40.0))[0].1,
            "needs 4.0 GB of memory and would find 2.8 even alone: it begins when other programs give some back"
        );
        let (mut young, key) = st.jobs[&2].clone();
        (young.n, young.chat, young.sent) = (4, "another".into(), now_ms());
        st.jobs.insert(4, (young, key));
        assert_eq!(
            new(&mut st, memory),
            None,
            "a young one that is looked at first does not hide it"
        );
        st.jobs.remove(&4);
        st.seats.clear();
        st.jobs.remove(&1);
        assert_eq!(new(&mut st, memory), Some(2));
        assert_eq!(new(&mut st, (4.5, 40.0)), Some(3), "it fits not even alone: it stops nobody");
        // One asks, one works, one is idle and holds what the big game lacks: small ones passed it for ever
        let warm = || Seat { state: "empty", gb: 0.8, ..Seat::default() };
        st.seats = (1..=3).map(|id| (id, warm())).collect();
        st.seats.get_mut(&2).unwrap().job = Some(Wait::default());
        st.jobs.get_mut(&2).unwrap().1.as_mut().unwrap().1 = "game";
        let needs = |st: &mut State, gb: f64| {
            st.sizes.learn(&json!({"world": "game", "gb": gb}));
            st.pick(Some(1), (6.2, 40.0)).map(|w| w.n)
        };
        assert_eq!(needs(&mut st, 5.2), None, "alone it has 6.2 + 1.6 - 3, and 0.8 of its own");
        assert_eq!(needs(&mut st, 5.7), Some(3), "it lacks 0.1 even alone");
    }

    /// Red when the Studios of the owner's hours go on by day, where his own then finds no place, or when more go than must.
    #[test]
    fn when_the_hours_are_over_no_more_stay_than_the_day_allows() {
        let mut st = State { most: 8, ..State::default() };
        let plays = || Seat { state: "plays", ..Seat::default() };
        st.seats = (1..=16).map(|id| (id, plays())).collect();
        for id in 1..=16 {
            if st.too_many() {
                st.seats.get_mut(&id).unwrap().state = "ends"; // as `work` does
            }
        }
        assert_eq!(st.seats.values().filter(|s| s.state == "plays").count(), 8);
        // One too many, and it asks for its next job: only the one that goes on with a game it holds
        st.jobs = waiting(&["edit", "game"]).jobs;
        st.jobs.get_mut(&2).unwrap().0.after = Some(7);
        let holds = Seat { state: "held", held: Some(7), ..Seat::default() };
        st.seats = (1..=9).map(|id| (id, plays())).collect();
        st.seats.insert(9, holds);
        let next = |st: &mut State, id| st.pick(Some(id), (90.0, 90.0)).map(|w| w.n);
        assert_eq!([next(&mut st, 1), next(&mut st, 9)], [None, Some(2)]);
        st.seats.remove(&8);
        assert_eq!(next(&mut st, 1), Some(1));
    }

    /// Red when each screen starts a Studio of its own, when one that plays a changed place is waited for, or when others never get their turn.
    #[test]
    fn a_studio_with_a_window_goes_on_with_the_same_place() {
        let mut st = waiting(&["window", "window", "edit", "window", "window"]);
        st.jobs.values_mut().for_each(|j| j.0.place = "Town 5".into());
        st.jobs.get_mut(&4).unwrap().0.place = "Other 7".into();
        let new = |st: &mut State| st.pick(None, (20.0, 40.0)).map(|w| w.n);
        let next = |st: &mut State, long| st.same_again(1, long, (20.0, 40.0)).ok().map(|w| w.n);
        let (job, since) = (st.pick(None, (20.0, 40.0)), now_ms());
        assert_eq!(job.as_ref().map(|w| w.n), Some(1));
        st.seats.insert(1, Seat { state: "plays", job, since, again: true, ..Seat::default() });
        // Job 2 waits for the Studio of job 1
        assert_eq!(new(&mut st), Some(3));
        st.jobs.remove(&3);
        assert_eq!(new(&mut st), Some(4));
        assert_eq!(next(&mut st, false), None, "it still plays, or left something behind");
        st.seats.get_mut(&1).unwrap().place = "Town 5".into();
        assert_eq!(next(&mut st, false), Some(2));
        assert_eq!(next(&mut st, true), None, "job 4 has waited while it went on and on");
        st.jobs.get_mut(&4).unwrap().1.as_mut().unwrap().1 = "edit";
        assert_eq!(
            next(&mut st, true),
            Some(2),
            "one without a window takes the next empty Studio"
        );
        waits_long(&mut st, 4);
        assert_eq!(next(&mut st, true), None, "but there has been none for two minutes");
        st.jobs.remove(&4);
        assert_eq!(next(&mut st, true), Some(2));
        st.jobs.get_mut(&5).unwrap().0.chat = "another".into();
        st.served.insert(String::new(), 1);
        assert_eq!(next(&mut st, false), Some(5), "each chat in its turn");
        let gb = |st: &mut State, free| st.same_again(1, false, (free, 40.0)) != Err(true);
        st.seats.get_mut(&1).unwrap().gb = 4.0;
        assert!(gb(&mut st, 3.1) && !gb(&mut st, 2.9), "alone it leaves 3 GB free");
        st.seats.insert(2, Seat { state: "starts", ..Seat::default() });
        assert!(gb(&mut st, 6.1) && !gb(&mut st, 5.9), "beside another one 6");
        st.seats.remove(&2);
        assert_eq!(new(&mut st), Some(5), "one more waits: a second Studio");
        st.jobs.remove(&5);
        assert_eq!(new(&mut st), None);
        st.seats.get_mut(&1).unwrap().since -= SOON + 1;
        assert_eq!(new(&mut st), Some(2), "job 1 takes long");
        st.seats.get_mut(&1).unwrap().since = now_ms();
        st.seats.get_mut(&1).unwrap().again = false; // job 1 changes the place, or has two players
        assert_eq!((next(&mut st, false), new(&mut st)), (None, Some(2)));
        st.seats.get_mut(&1).unwrap().again = true;
        st.jobs.get_mut(&2).unwrap().1.as_mut().unwrap().2 = 2;
        assert_eq!(
            (next(&mut st, false), new(&mut st)),
            (None, Some(2)),
            "two players need their own"
        );
    }

    /// Red when two that wait for memory hold each other up, when a new Studio takes what they wait for, or when a job of somebody else waits
    /// for them.
    #[test]
    fn a_studio_that_waits_for_memory_stands_in_nobodys_way() {
        let mut st = waiting(&["window", "edit"]);
        st.jobs.get_mut(&1).unwrap().0.place = "Town 5".into();
        for id in [1, 2] {
            let (place, since) = ("Town 5".into(), now_ms());
            let seat = Seat { state: "ready", again: true, gb: 4.0, ..Seat::default() };
            st.seats.insert(id, Seat { place, since, ..seat });
        }
        assert_eq!(st.pick(Some(1), (3.1, 40.0)).map(|w| w.n), Some(1), "one of them goes on");
        assert!(st.pick(None, (6.5, 40.0)).is_none(), "a new one would take their memory");
        assert_eq!(
            st.pick(None, (20.0, 40.0)).map(|w| w.n),
            Some(2),
            "for this one another starts"
        );
    }

    /// Red when more than one agent with a copy of a big place is let in before anybody has seen it, when the first of them teaches the others
    /// nothing, when what each will keep counts by half, when a small place has to wait like that, or when all wait for a first job that is long.
    #[test]
    fn six_copies_of_a_big_place_are_not_let_in_as_small_ones() {
        let mut st = waiting(&["game"; 6]);
        const SIZE: u64 = 53_500_000;
        for (n, (_, key)) in &mut st.jobs {
            let key = key.as_mut().unwrap();
            (key.0, key.4) = (format!("C:/agent{n}/Big.rbxl"), SIZE);
        }
        // Six warm Studios and 20 GB: how many take a job?
        let take = |st: &mut State| {
            let warm = || Seat { state: "empty", gb: 0.65, ..Seat::default() };
            st.seats = (1..=6).map(|id| (id, warm())).collect();
            for id in 1..=6 {
                let job = st.pick(Some(id), (20.0, 40.0));
                let needs = job.as_ref().map_or(0.0, |w| st.needs(w));
                let s = st.seats.get_mut(&id).unwrap();
                (s.job, s.needs, s.since) = (job, needs, now_ms());
            }
            st.seats.values().filter(|s| s.job.is_some()).count()
        };
        assert_eq!(take(&mut st), 1, "nobody has seen it yet");
        assert!(st.whys((20.0, 40.0)).iter().all(|(_, why)| why == line::FIRST));
        let first = st.seats.get_mut(&1).unwrap();
        (first.since, first.most) = (first.since - SHOWS, 5.5);
        let second = st.pick(Some(2), (20.0, 40.0)).map(|w| st.needs(&w));
        assert_eq!(second, Some(5.5), "after a minute the next one, by what the first one holds");
        let sizes = |st: &mut State, size| {
            st.jobs.values_mut().for_each(|(_, key)| key.as_mut().unwrap().4 = size);
        };
        sizes(&mut st, line::LIGHT);
        assert_eq!(take(&mut st), 6, "one with few things, side by side from the first job on");
        sizes(&mut st, SIZE);
        st.sizes.learn(
            &json!({"place": "C:/agent7/Big.rbxl", "size": SIZE, "world": "game", "gb": 4.65}),
        );
        assert_eq!(take(&mut st), 3, "4 GB more for each, and 6 stay free");
    }

    /// Red when a Studio that never comes up is started every 5 s for ever, when each new job gets it one more start at once, or when jobs wait
    /// longer than before though none was started.
    #[test]
    fn a_studio_that_never_comes_up_is_started_ever_less_often() {
        let mut st = State { trouble: Some(("Studio has ended".into(), 0)), ..State::default() };
        let (mut at, mut tries) = (0, 0);
        while at < 600 {
            tries += 1;
            at += st.rest(tries);
        }
        assert_eq!((tries, st.rest(99)), (7, 300), "in ten minutes, and it were 120");
        st.trouble = None;
        assert_eq!(st.rest(7), 300, "the jobs had gone, and here is a new one");
        assert_eq!(st.rest(0), 0, "all is well");
        st.trouble = Some((AWAY.into(), 0));
        assert_eq!(st.rest(0), 5);
    }

    /// Red when a Studio that starts slowly is named as the reason of a job that has no memory anyway, or Roblox as the one who is slow though
    /// the last start failed for another reason: on 25 Dec nobody was signed in, and kit said that for ever.
    #[test]
    fn a_slow_start_holds_up_only_who_could_begin() {
        let mut st = waiting(&["edit", "window"]);
        let since = now_ms() - 30_500;
        st.seats.insert(1, Seat { state: "starts", since, needs: 0.8, ..Seat::default() });
        let whys = st.whys((8.0, 40.0));
        assert!(whys[0].1.starts_with("its Studio starts since 30 s"), "{whys:?}");
        assert!(whys[1].1.starts_with("needs 4.0 GB of memory, 1.2 to give"), "{whys:?}");
        st.trouble = Some((studio::HIS_TURN.into(), 0));
        assert_eq!(st.whys((8.0, 40.0))[0].1, "its Studio starts again: the last start failed");
    }

    /// Red when a game with two players begins where its last player would be one Studio too many, when more or fewer idle ones go for it than
    /// must, when others take its places before the players are there, or when it is passed for ever.
    #[test]
    fn a_game_with_two_players_finds_four_places() {
        let mut st = waiting(&["window", "edit"]);
        st.jobs.get_mut(&1).unwrap().1.as_mut().unwrap().2 = 2;
        let memory = (90.0, 90.0);
        let ready = || Seat { state: "ready", ..Seat::default() };
        st.seats.extend((1..=8).map(|id| (id, ready())));
        assert_eq!(st.pick(None, memory), None);
        let why = "needs 4 more Studios, 0 to give: at this hour kit opens 8 at most, 8 are open";
        assert_eq!(st.whys(memory)[0], (1, why.into()));
        let mut gone = 0;
        while st.in_the_way(gone + 1, false, memory) {
            gone += 1;
            st.seats.get_mut(&gone).unwrap().state = "ends"; // as `work` does
        }
        assert_eq!(gone, 4);
        assert_eq!(st.pick(None, memory), None, "they are still there");
        st.seats.retain(|id, _| *id > 4);
        let job = st.pick(None, memory);
        assert_eq!(job.as_ref().map(|w| w.n), Some(1));

        let copies = st.copies(job.as_ref().unwrap());
        st.seats.insert(9, Seat { state: "plays", job, copies, ..Seat::default() });
        st.seats.values_mut().for_each(|s| s.state = "plays"); // nobody is idle
        st.seats.values_mut().for_each(|s| s.job = s.job.take().or(Some(Wait::default())));
        assert_eq!(st.pick(None, memory), None, "its players come in a moment");
        st.most = 9;
        assert_eq!(st.pick(None, memory).map(|w| w.n), Some(2), "the owner gives us the PC");

        // Eight work, and one of them asks for its next job
        st.most = 8;
        st.seats = (1..=8).map(|id| (id, ready())).collect();
        st.seats.values_mut().skip(1).for_each(|s| s.job = Some(Wait::default()));
        let warm = |st: &mut State| st.pick(Some(1), memory).map(|w| w.n);
        assert_eq!(warm(&mut st), Some(2), "it is passed");
        waits_long(&mut st, 1);
        assert_eq!(warm(&mut st), None, "not for ever");
        st.most = 3;
        assert_eq!(warm(&mut st), None, "five of the eight are too many, and go");
        st.seats.retain(|id, _| *id <= 3);
        assert_eq!(warm(&mut st), Some(2), "the game fits not even alone: it stops nobody");
    }

    /// Red when a game that waits for the end of another one leaves the rest of the PC empty (130 s on 25 Dec), or when the small ones that pass
    /// it then hold it up: by the memory or the places that it finds at that end, because the one idle Studio in its way takes one more job, or
    /// because the next small one is quicker to the room that is there.
    #[test]
    fn beside_a_big_game_small_jobs_go_on_but_never_hold_up_the_next_one() {
        let mut st = waiting(&["window", "edit", "edit", "edit", "edit", "edit", "edit", "edit"]);
        st.jobs.get_mut(&1).unwrap().1.as_mut().unwrap().2 = 2; // two players: four Studios
        waits_long(&mut st, 1);
        let needs = |st: &State, n: u32| st.needs(&st.jobs[&n].0);
        let (big, small) = (needs(&st, 1), needs(&st, 2));
        let seat = |job: Option<Wait>, gb: f64, copies: usize| {
            let state = if job.is_some() { "plays" } else { "empty" };
            Seat { state, job, needs: gb, gb, copies, ..Seat::default() }
        };
        let plays = |gb, copies| seat(Some(Wait::default()), gb, copies);
        // So many of `idle` Studios, which hold what a small job needs, take one
        let begin = |st: &mut State, at_work: Vec<Seat>, idle: usize, free: f64| {
            let (first, all) = (at_work.len(), at_work.into_iter());
            st.seats = all.chain((0..idle).map(|_| seat(None, small, 0))).enumerate().collect();
            let memory = (free, 90.0);
            (first..first + idle)
                .filter(|id| {
                    let job = st.pick(Some(*id), memory);
                    assert!(st.first == Some(1) && job.as_ref().is_none_or(|w| w.n > 1));
                    let took = job.is_some();
                    st.seats.insert(*id, seat(job, small, 0));
                    took
                })
                .count()
        };
        assert_eq!(begin(&mut st, vec![plays(big, 3)], 4, 6.0), 4, "at its end all is there");
        assert_eq!(st.pick(None, (6.0, 90.0)), None, "a start would hold up the start of the game");
        assert_eq!(begin(&mut st, vec![plays(big, 0)], 6, 6.0), 4, "it needs four of eight places");
        let less = vec![plays(big - 2.5 * small, 0)];
        assert_eq!(begin(&mut st, less, 6, 6.0), 3, "it lacks what two and a half hold");
        let four = (0..4).map(|_| plays(small, 0)).collect();
        assert_eq!(begin(&mut st, four, 1, 6.0 + big - small / 2.0), 0, "this one is in its way");
        let two = vec![plays(big / 2.0, 0), plays(big / 2.0, 0)];
        assert_eq!(begin(&mut st, two, 1, 6.0 + small), 0, "it waits for both of them");
        // Each small one holds less than was booked for it: when one ends, the game has its room, and the next small one would take that again
        let half = |job| Seat { needs: small, ..seat(job, small - 0.3, 0) };
        st.seats = (0..4).map(|n| (n, half((n < 3).then(Wait::default)))).collect();
        let room = |n: u32| (6.0 + f64::from(n) / 100.0, 90.0);
        let just = (0..).find(|n| st.pick(None, room(*n)).is_some_and(|w| w.n == 1)).unwrap();
        assert_eq!(st.pick(Some(3), room(just)), None, "there it is, and has not begun yet");
        assert!(st.pick(Some(3), room(just + 100)).is_some(), "enough for both");
    }

    #[test]
    fn a_job_with_a_window_gets_a_studio_of_its_own() {
        let mut st = waiting(&["window", "edit"]);
        st.seats.insert(1, Seat { state: "ready", gb: 0.8, ..Seat::default() });
        let memory = (20.0, 40.0);
        let warm = |st: &mut State, memory| st.pick(Some(1), memory).map(|w| w.n);
        assert_eq!(warm(&mut st, memory), Some(2), "the empty Studio has no window");
        let new = st.pick(None, memory);
        assert_eq!(new.as_ref().map(|w| w.n), Some(1), "though one is empty");
        st.seats.insert(2, Seat { state: "starts", job: new, needs: 4.0, ..Seat::default() });
        assert_eq!(st.pick(None, memory), None, "the other job has the empty one");
        // It waits for room: small ones pass it, but not for ever, also when a warm Studio looks for its next job.
        st.seats.remove(&2);
        let little = Seat { job: Some(Wait::default()), needs: 3.0, gb: 3.0, ..Seat::default() };
        st.seats.insert(3, little);
        assert_eq!(warm(&mut st, (7.5, 40.0)), Some(2));
        waits_long(&mut st, 1);
        assert_eq!(
            warm(&mut st, (6.9, 40.0)),
            None,
            "it would lack 0.1 at the end of the one at work"
        );
        assert_eq!(warm(&mut st, (7.5, 40.0)), Some(2), "it finds its room then all the same");
        st.seats.remove(&3);
        assert_eq!(
            warm(&mut st, (6.5, 40.0)),
            None,
            "it fits when the empty one goes: so that takes nothing more"
        );
    }

    /// Red when a packed Studio's promised memory (`PrivateUsage`) is forgotten: `sample` drops it, `whys` falsely says
    /// "even alone" for 194 s of 25 Dec's watch, `beside_nobody` loses `first`, or `leaves`, `back` and `in_the_way` miss it.
    #[test]
    fn a_packed_studio_still_counts_what_windows_promised_it() {
        let mut sampled = Seat { state: "plays", ..Seat::default() };
        sampled.sample(1.0, (3.2, 10.8), true, 1.0);
        assert_eq!(sampled.promised(), 10.8, "hub loop stores PrivateUsage on the Seat");
        // Real 25 Dec 15:11:12 state: packed 2p job holds 3.2 GB RAM (was 6.6, needs 3.6) and 10.8 GB promised; idle holds 0.23 / 0.5.
        let mut st = waiting(&["window", "edit"]);
        st.jobs.get_mut(&1).unwrap().1.as_mut().unwrap().2 = 2; // 2p: needs 6.5 GB (or learned 7.2)
        st.sizes.learn(&json!({"world": "window", "players": 2, "gb": 7.2}));
        let packed = Seat {
            state: "plays",
            job: Some(Wait::default()),
            copies: 3,
            gb: 3.2,
            promised: 10.8,
            was: 6.6,
            needs: 3.6,
            ..Seat::default()
        };
        let idle = Seat { state: "empty", gb: 0.23, promised: 0.5, ..Seat::default() };
        st.seats.extend([(1, packed), (2, idle)]);
        let mem = (7.34, 5.58);
        // Alone it finds 7.34 + 3.43 - 3 = 7.77 >= 7.2 and 5.58 + 11.3 - 3 = 13.88 >= 13.2: NOT "even alone"
        let why = &st.whys(mem)[0].1;
        assert!(!why.contains("even alone"), "{why}");
        // When it really does not fit alone (low free RAM or low total promise), "even alone" still shows
        assert!(st.whys((5.5, 5.58))[0].1.contains("even alone"), "genuinely low free RAM");
        // Old 2p job is protected by `first` because `beside_nobody` sees 5.58 + 11.3 = 16.88 GB promise
        waits_long(&mut st, 1);
        assert_eq!(st.pick(None, mem), None);
        assert_eq!(st.first, Some(1), "beside_nobody sees the packed Studio's returning promise");
        // Beside the packed Studio, `leaves` sees 10.8 GB returning when seat 1 ends (with 3.2 GB only, seat 2 would be blocked)
        assert_eq!(st.pick(Some(2), (11.0, 9.6)).map(|w| w.n), Some(2));
        // `in_the_way` sees both idle and ending Studios' promised GB returning when promise is the tight wall
        let mut st2 = waiting(&["window"]); // needs 4.0 GB, and 5.5 promised
        st2.seats.insert(1, Seat { state: "empty", gb: 0.2, promised: 1.5, ..Seat::default() });
        assert!(
            st2.in_the_way(1, false, (20.0, 7.0)),
            "freeing 1.5 GB of promise gives 8.5 - 3 >= 5.5"
        );
        assert!(st2.whys((20.0, 5.0))[0].1.contains("even alone"), "5.0 + 1.5 - 3 = 3.5 < 5.5");
        // `back()` counts the ending Studio's promised GB (2.0), so the idle Studio does not need to leave
        st2.seats.insert(2, Seat { state: "ends", gb: 0.2, promised: 2.0, ..Seat::default() });
        assert!(
            !st2.in_the_way(1, false, (20.0, 6.5)),
            "ending Studio returns 2.0 GB of promise: 6.5 + 2.0 - 3 = 5.5 >= 5.5"
        );
    }

    /// Red when Windows' promise is reckoned by what a job holds: on 27 Dec a game that Edit starts for two players held 4.1 GB and had 9.9
    /// promised; so it began, and Windows refused memory to every program. Or when a job waits though both walls have room.
    #[test]
    fn a_game_with_players_waits_for_what_windows_will_promise_it() {
        let mut st = waiting(&["window", "direct", "edit"]);
        for (n, world) in [(1, "window"), (2, "direct")] {
            st.jobs.get_mut(&n).unwrap().1.as_mut().unwrap().2 = 2;
            let line = json!({"world": world, "players": 2, "gb": 4.1});
            (0..5).for_each(|_| st.sizes.learn(&line));
        }
        let new = |st: &mut State, memory| st.pick(None, memory).map(|w| w.n);
        assert_eq!(new(&mut st, (20.0, 13.2)), Some(1), "4.1, 6 more promised, 3 stay");
        assert_eq!(new(&mut st, (7.2, 40.0)), Some(1), "what it holds has not changed");
        assert_eq!(new(&mut st, (20.0, 13.0)), Some(2), "a direct one is promised 3.6 less");
        assert_eq!(
            st.whys((20.0, 10.1))[0].1,
            "needs 10.1 GB of memory promised by Windows and would find 7.1 even alone: it begins when other programs give some back"
        );
        // It has begun: a small job leaves it what its players will be promised, and nothing once they have it
        let mut seat = Seat {
            state: "plays",
            copies: 3,
            gb: 1.0,
            promised: 2.0,
            needs: 4.1,
            ..Seat::default()
        };
        seat.job = Some(st.jobs[&1].0.clone());
        st.seats.insert(1, seat);
        st.jobs.remove(&2);
        assert_eq!(
            new(&mut st, (20.0, 15.6)),
            None,
            "8.1 for its players, 1.6 for this one, 6 stay"
        );
        assert_eq!(new(&mut st, (20.0, 15.8)), Some(3));
        (st.seats.get_mut(&1).unwrap().gb, st.seats.get_mut(&1).unwrap().promised) = (4.1, 9.9);
        assert_eq!(new(&mut st, (20.0, 7.9)), Some(3));
        // Packed it gives back what it holds, not the promise; and a window between two jobs keeps its own
        let promise = |st: &State| (st.at_work(None)[0].1 * 10.0).round() / 10.0;
        let packed = Seat { was: 4.1, needs: 1.6, gb: 1.0, promised: 5.0, ..Seat::default() };
        st.seats.insert(1, Seat { state: "plays", job: Some(st.jobs[&1].0.clone()), ..packed });
        assert_eq!(promise(&st), 5.1);
        let between = Seat { again: true, needs: 4.0, gb: 3.0, promised: 4.0, ..Seat::default() };
        st.seats.insert(1, Seat { state: "ready", ..between });
        assert_eq!(promise(&st), 1.5);
    }
}
