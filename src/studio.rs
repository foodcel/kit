//! One Studio without a window. It is started once, signs in, and then takes a fresh copy of one place after the other (F222, F234).
//! The hub starts, opens, closes and ends it; `play.rs` plays a job in the open place; `shot.rs` asks it through `tool`.
//!
//! The one idea: Studio's own log says what has happened, 0.35 s before the link does, and it names things nobody else can know.
//! So a number on the link is ours when OUR log names the file we asked that number for.

use crate::folder::{Home, alike};
use crate::link::{self, Link, Trip};
use crate::log::{Line, Log};
use crate::win::{self, Lock, Program};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

/// Roblox's own switches, in our copy of Studio's folder only. 60 frames a second, as players have them; else the owner's own Studio
/// setting counts, and an open place burns 18 % of a core instead of 9 (F272). And when Roblox refuses the web call that Studio's assistant
/// makes in each new place, Studio's web client does not rest for 5 s before the place answers (F278): one rule more behind Roblox's own.
/// The log tells of each message from the link, for `whose`.
fn switches() -> String {
    // Studio keeps what Roblox sends it in this file, so a new version brings its own rules (F286)
    let file = local().join("Roblox").join("ClientSettings").join("StudioAppSettings.json");
    let theirs: Value =
        fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    // The picture's level: this Windows user's Studios stand on 1, where glow and smooth edges are missing, with a window too
    let mut all = json!({"DFIntDebugFRMQualityLevelOverride": "21", "DFIntTaskSchedulerTargetFps": "60", "FFlagGameBasicSettingsFramerateCap5": "False", "DFLogWebSocketTrace": "7"});
    for name in ["DFStringHttpRetryOverridesDsv2", "FStringHttpRetryOverridesDsv2Static"] {
        let theirs = theirs["applicationSettings"][name].as_str().or(theirs[name].as_str());
        let rules = theirs.filter(|t| !t.is_empty()).into_iter().chain([NO_REST]);
        all[name] = rules.collect::<Vec<_>>().join("|").into();
    }
    all.to_string()
}
const NO_REST: &str = "429:GET:apis.roblox.com:/studio-assistant/v1/skills/assets:none::";
/// The other half of `was` in play.luau.
const TIDY: &str = r#"
local was = shared.KIT
if not was then return true end
for _, s in was.ours do s:Destroy() end
was.ours, was.n = {}, nil
game:GetService("HttpService").HttpEnabled = was.web
return #was.all() == was.before"#;
const STUDIO: &str = "RobloxStudioBeta.exe";
/// What one Studio may take at most, so that a job that eats memory ends itself and not the PC.
pub const MOST_GB: f64 = 8.0;

pub struct Studio {
    link: Arc<Link>,
    /// Its own, and in a test with more players those of all copies (window.rs).
    logs: Vec<Log>,
    /// The hub's first thread measures it while a job is played.
    pub program: Arc<Program>,
    /// The number of the empty Studio on the link: it opens places. Empty when it has a window.
    host: String,
    dir: PathBuf,
    opened: u32,
    place: Option<Place>,
    /// Lines of the log that nobody has taken yet.
    lines: VecDeque<Line>,
    /// How often this Studio has tried to send something to the owner's account by itself (F271).
    pub uploads: u32,
    /// Code of a job never gives Studio back: nothing helps but to end it.
    pub hangs: bool,
}

struct Place {
    /// Its own number on the link while it is open.
    id: String,
    /// Our private copy; a save lands here.
    file: PathBuf,
    plays: bool,
    /// A job has had it since it was opened or tidied.
    used: bool,
    /// Edit is no longer what the file holds.
    changed: bool,
    /// Its server runs without a player.
    alone: bool,
}

/// What comes in while we wait.
pub enum Heard {
    Log(Line),
    Link(Value),
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

impl Studio {
    /// Empty, signed in, ours.
    pub fn start(home: &Home) -> Result<Studio, String> {
        let (mut studio, others) = Studio::launch(home, None, MOST_GB)?;
        studio.host = studio.our_number(&others)?;
        Ok(studio)
    }

    /// Signed in, and ours; and the numbers that stood on the link before. With a `place`, a copy that belongs to us, it has a window and
    /// keeps that place for life (F265).
    pub fn launch(
        home: &Home,
        place: Option<PathBuf>,
        gb: f64,
    ) -> Result<(Studio, Vec<String>), String> {
        few_aside()?;
        let one = lock()?;
        let folder = folder(home)?;
        let dir = home.dir.join("open");
        let no = |e: std::io::Error| format!("Studio does not start: {e}");
        fs::create_dir_all(&dir).map_err(no)?;
        let link = link::shared(&folder)?;
        all_signed_in(secs(90))?;
        let others = numbers(&link)?;
        let path = place.as_ref().map(|p| p.to_string_lossy());
        let args = path.as_ref().map_or(vec!["--headless"], |p| vec!["-localPlaceFile", p]);
        let program: Arc<Program> =
            Program::start(&folder.join(STUDIO), &args, &dir, gb).map_err(no)?.into();
        let (pid, born) = (program.pid, SystemTime::now());
        let (seen, left) = (program.clone(), program.clone());
        let aside = || aside(pid, born, move || seen.lives(), move || left.end());
        let Some(log) = our_log(&program, born) else {
            if program.lives() {
                aside();
            }
            return Err("login: the new Studio did not come as far as its sign-in: most likely Roblox does not answer this PC".into());
        };
        let mut studio = Studio {
            link,
            logs: vec![Log::follow(&log)?],
            program,
            host: String::new(),
            dir,
            opened: 0,
            place: place.map(|file| Place {
                id: String::new(),
                file,
                plays: false,
                used: false,
                changed: false,
                alone: false,
            }),
            lines: VecDeque::new(),
            uploads: 0,
            hangs: false,
        };
        let line = |h| matches!(h, Heard::Log(Line::SignedIn)).then_some(());
        if studio.wait(secs(180), None, line)?.is_none() {
            aside();
            return Err("login: the new Studio has not signed in for 3 minutes. Is the owner signed in to Roblox Studio on this PC?".into());
        }
        drop(one);
        studio.program.ends_with_us().map_err(no)?;
        Ok((studio, others))
    }

    fn our_number(&mut self, others: &[String]) -> Result<String, String> {
        let end = Instant::now() + secs(60);
        while Instant::now() < end && self.program.lives() {
            if let Some(id) = whose(&self.link, &mut self.logs[0], others)? {
                return Ok(id);
            }
        }
        Err("the new Studio does not show up on Studio's own link".into())
    }

    /// With a window: is it on the link's list by now? Ours is the one that names our copy, whose name nobody else has (F29).
    pub fn is_listed(&mut self) -> Result<bool, String> {
        let Some(place) = &mut self.place else { return Ok(false) };
        let name = place.file.file_stem().unwrap_or_default().to_string_lossy();
        let ours = list(&self.link)?.into_iter().find(|s| s.to_string().contains(&*name));
        place.id = ours.and_then(|s| Some(s["id"].as_str()?.to_string())).unwrap_or_default();
        Ok(!place.id.is_empty())
    }

    pub fn has_window(&self) -> bool {
        self.host.is_empty()
    }

    /// `from` lies open as it is on the disk, no game runs. The place of the job before is used again if it is the same and that job had
    /// no edit parts (F288); else a copy of `from` is opened. A missing file would open as an empty place (F2), so the copy is made here.
    pub fn open(&mut self, from: &Path) -> Result<(), String> {
        let same = |p: &Place| !p.changed && alike(from, &p.file).unwrap_or(false);
        let same = self.place.as_ref().is_some_and(same);
        if same && (self.place.as_ref().is_some_and(|p| !p.used) || self.tidy() == Ok(true)) {
            return Ok(());
        }
        self.close()?;
        self.opened += 1;
        let name = format!("{}-{}", self.program.pid, self.opened);
        let file = self.dir.join(name).with_extension(from.extension().unwrap_or("rbxl".as_ref()));
        fs::copy(from, &file).map_err(|e| format!("{} can not be copied: {e}", from.display()))?;
        let ours = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        // What Studio had open before (at the start: our question for its number) takes a moment to go
        let id = self
            .again(secs(15), &["already has a place open"], |s| {
                let to = json!({"studio_id": s.host, "file_path": file});
                let mut trip = s.link.send("open_place", to)?;
                let opened = |h: Heard| match h {
                    Heard::Log(Line::Opened { file, id }) if file.ends_with(&ours) => Some(Ok(id)),
                    Heard::Link(v) => {
                        let text = link::text(&v);
                        let id = serde_json::from_str::<Value>(&text)
                            .ok()
                            .and_then(|v| Some(v["studio_id"].as_str()?.to_string()));
                        Some(id.ok_or(text))
                    }
                    Heard::Log(_) => None,
                };
                s.wait(secs(120), Some(&mut trip), opened)?
                    .ok_or("the place was not open after 2 minutes")?
            })
            .inspect_err(|_| away(&file))?;
        self.place =
            Some(Place { id, file, plays: false, used: false, changed: false, alone: false });
        // The link learns of the new number a moment later
        self.again(secs(60), &["not connected"], |s| s.luau("Edit", "return 42", secs(60)))
            .map_err(|e| format!("the open place does not answer: {e}"))?;
        Ok(())
    }

    /// Asks again while Studio refuses for a reason that passes: a refused trip has done nothing.
    fn again<T>(
        &mut self,
        limit: Duration,
        passing: &[&str],
        mut ask: impl FnMut(&mut Studio) -> Result<T, String>,
    ) -> Result<T, String> {
        let end = Instant::now() + limit;
        loop {
            match ask(self) {
                Err(_) if !self.program.lives() => return Err("Studio has ended".into()),
                Err(e) if Instant::now() < end && passing.iter().any(|p| e.contains(p)) => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                said => return said,
            }
        }
    }

    /// Stops the game and takes our scripts out of Edit. Does it then hold as many things as before our first trip?
    fn tidy(&mut self) -> Result<bool, String> {
        self.stop()?;
        let clean = self.luau("Edit", TIDY, secs(30))? == "true";
        if let Some(p) = &mut self.place {
            p.used = !clean;
        }
        Ok(clean)
    }

    /// Ends the game, if there is one.
    pub fn stop(&mut self) -> Result<(), String> {
        if self.plays() {
            self.ends("start_stop_play", json!({"is_start": false}), Line::Stopped)?;
            if let Some(p) = &mut self.place {
                p.plays = false;
            }
        }
        Ok(())
    }

    /// Ends a game, or the place with it. Studio refuses while a game is still coming up (F90). One whose player was thrown out may take 60 s
    /// to end (F301): a new Studio is there sooner.
    fn ends(&mut self, tool: &str, args: Value, line: Line) -> Result<(), String> {
        const NOT_YET: [&str; 2] = ["hasn't finished yet", "is busy"];
        let mb = self.file().and_then(|f| f.metadata().ok()).map_or(0, |m| m.len() >> 20);
        let said = self.again(secs(20 + mb / 4), &NOT_YET, |s| {
            let trip = s.send(tool, args.clone())?;
            s.over(trip, line.clone())
        });
        self.hangs |= said.as_ref().is_err_and(|e| NOT_YET.iter().any(|no| e.contains(no)));
        said
    }

    /// The trip has done its work: the log says so with this line, or the link does.
    fn over(&mut self, mut trip: Trip, line: Line) -> Result<(), String> {
        let over = |h: Heard| match h {
            Heard::Log(l) => (l == line).then_some(Ok(())),
            Heard::Link(v) if v["isError"] == true => Some(Err(link::text(&v))),
            Heard::Link(_) => Some(Ok(())),
        };
        self.wait(secs(30), Some(&mut trip), over)?.ok_or("Studio does not say that it is done")?
    }

    pub fn plays(&self) -> bool {
        self.place.as_ref().is_some_and(|p| p.plays)
    }

    /// Asks for the game. Its scripts speak in the log long before this trip is answered.
    pub fn start_game(&mut self) -> Result<Trip, String> {
        let trip = self.send("start_stop_play", json!({"is_start": true}))?;
        if let Some(p) = &mut self.place {
            p.plays = true;
        }
        Ok(trip)
    }

    /// The open place itself runs, without a player (`RunService:Run()`): nothing puts it back, so it is closed after this job (F81).
    pub fn runs_alone(&mut self) {
        self.changed();
        if let Some(p) = &mut self.place {
            p.alone = true;
        }
    }

    pub fn is_alone(&self) -> bool {
        self.place.as_ref().is_some_and(|p| p.alone)
    }

    /// The next job can not have this place.
    pub fn changed(&mut self) {
        if let Some(p) = &mut self.place {
            p.changed = true;
        }
    }

    /// Back to an empty Studio. Refused while a game still starts, so it is asked again. An error: this Studio is of no use any more.
    pub fn close(&mut self) -> Result<(), String> {
        if self.has_window() {
            return Err("a Studio with a window keeps its place for life: end it".into()); // F265
        }
        if self.hangs {
            return Err("Studio hangs".into());
        }
        let Some(id) = self.place.as_ref().map(|p| p.id.clone()) else {
            return Ok(());
        };
        // A game that still runs is not stopped first: Studio takes no stop for a second after the game is up, but it closes at once (F306)
        self.ends("close_place", json!({}), Line::Closed(id))
            .map_err(|e| format!("the place does not close: {e}"))?;
        if let Some(place) = self.place.take() {
            away(&place.file);
        }
        Ok(())
    }

    /// Waits for an answer. A game may compute for a minute and say nothing: that burns a core. A Studio that is silent for 20 s and burns
    /// next to nothing (idle 0.12 of a core, F64) has hung: nobody waits longer for it.
    fn patient(&self, mut trip: Trip, limit: Duration) -> Result<Value, String> {
        let end = Instant::now() + limit;
        loop {
            let cpu = self.program.cpu();
            match trip.wait(secs(20).min(end.saturating_duration_since(Instant::now()))) {
                Err(e)
                    if e.starts_with(link::SILENT)
                        && Instant::now() < end
                        && self.program.cpu() - cpu > 4.0 => {}
                said => return said,
            }
        }
    }

    /// Any tool of Studio's link, in the open place: the `result` of the call.
    pub fn tool(&self, name: &str, args: Value) -> Result<Value, String> {
        self.patient(self.send(name, args)?, secs(60))
    }

    pub fn send(&self, name: &str, mut args: Value) -> Result<Trip, String> {
        let place = self.place.as_ref().ok_or("no place is open in this Studio")?;
        args["studio_id"] = json!(place.id);
        self.link.send(name, args)
    }

    /// Luau in one world of the open place: `Edit`, `Server` or `Client`. The link's own limit is as long as it gets, because it would
    /// also end what the code has started (F275).
    pub fn luau(&self, world: &str, code: &str, limit: Duration) -> Result<String, String> {
        let args = json!({"datamodel_type": world, "code": code, "timeout": 900});
        Ok(link::text(&self.patient(self.send("execute_luau", args)?, limit)?))
    }

    /// Listens to the log, and to the trip if there is one, until `f` has what it waits for; what comes behind that stays for the next
    /// call. What the log said before an answer of the link comes before it. `None`: nothing within `limit`. An error: Studio has ended.
    pub fn wait<T>(
        &mut self,
        limit: Duration,
        trip: Option<&mut Trip>,
        mut f: impl FnMut(Heard) -> Option<T>,
    ) -> Result<Option<T>, String> {
        let end = Instant::now() + limit;
        let mut trip = trip;
        let mut answered = false;
        loop {
            while let Some(line) = self.lines.pop_front() {
                if line == Line::Upload {
                    self.uploads += 1;
                }
                if let Some(t) = f(Heard::Log(line)) {
                    return Ok(Some(t));
                }
            }
            if answered
                && let Some(t) = trip.take().and_then(|t| t.take()).and_then(|v| f(Heard::Link(v)))
            {
                return Ok(Some(t));
            }
            if Instant::now() > end {
                return Ok(None);
            }
            answered = trip.as_mut().map_or(Ok(false), |t| t.is_there())?;
            self.lines.extend(self.logs.iter_mut().flat_map(Log::more));
            if self.lines.is_empty() && !answered {
                if !self.program.lives() {
                    return Err("Studio has ended".into());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    /// A job begins: what was said until now belongs to nobody.
    pub fn begin(&mut self) {
        if let Some(p) = &mut self.place {
            p.used = true;
        }
        for log in &mut self.logs {
            self.lines.extend(log.more());
            log.cut();
        }
        let _ = self.wait(Duration::ZERO, None, |_| None::<()>);
    }

    /// From now on it listens to these logs, too. `lines`: what they have said already.
    pub fn hears(&mut self, logs: Vec<Log>, lines: Vec<Line>) {
        self.logs.extend(logs);
        self.lines.extend(lines);
    }

    pub fn file(&self) -> Option<&Path> {
        self.place.as_ref().map(|p| p.file.as_path())
    }

    pub fn end(&mut self) {
        self.program.end();
        if let Some(place) = self.place.take() {
            away(&place.file);
        }
    }
}

/// Only one Studio of the PC starts at a time, and only when every young one, the owner's too, has signed in (`all_signed_in`): they share
/// one login, and two that renew it at once sign the whole PC out (F20 to F22).
pub fn lock() -> Result<Lock, String> {
    Lock::take(win::START, secs(180))
        .map_err(|e| format!("another Studio has been starting for 3 minutes: {e}"))
}

/// Which of the new numbers has the Studio that writes this log? Nothing says it (F250), and those of strangers must not be harmed: one that
/// is told to open a file that does not exist loses its number (F297). So each gets many small questions at once. The log of the asked
/// one has them all within a millisecond, any other only what goes to everybody: one message for each list that somebody asks for (F300).
fn whose(link: &Link, log: &mut Log, others: &[String]) -> Result<Option<String>, String> {
    const MANY: usize = 20;
    let new: Vec<_> = numbers(link)?.into_iter().filter(|id| !others.contains(id)).collect();
    // Another kit that asks for our number at this moment would be counted, too
    let _one =
        Lock::take(win::WHOSE, secs(30)).map_err(|e| format!("another kit is asking: {e}"))?;
    for id in new {
        log.more();
        for _ in 0..MANY {
            link.send("get_studio_state", json!({"studio_id": id}))?;
        }
        let (mut heard, end) = (0, Instant::now() + Duration::from_millis(300));
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
            heard += log.more().iter().filter(|l| **l == Line::Message).count();
            if heard >= MANY {
                return Ok(Some(id));
            }
        }
    }
    Ok(None)
}

/// All Studios on the link, all of the PC.
fn list(link: &Link) -> Result<Vec<Value>, String> {
    let ask = || {
        let mut trip = link.send("list_roblox_studios", json!({}))?;
        trip.wait(secs(20)).map(|v| link::text(&v))
    };
    let mut text = ask()?;
    for _ in 0..5 {
        if text.contains("Request timeout") {
            text = ask()?; // any Studio of the PC that is busy for 5 s makes the link give up the whole list (F303)
        }
    }
    if text.contains("No Roblox Studio instances") {
        return Ok(vec![]);
    }
    let v: Value = serde_json::from_str(&text)
        .map_err(|_| format!("the list of Studios can not be read: {text}"))?;
    Ok(v["studios"].as_array().or(v.as_array()).cloned().unwrap_or_default())
}

/// The empty ones among them. A place that is open has a number of its own.
fn numbers(link: &Link) -> Result<Vec<String>, String> {
    let all = list(link)?;
    let empty =
        |s: &&Value| s["headless"] == true && s.to_string().to_lowercase().contains("not open");
    Ok(all.iter().filter(empty).filter_map(|s| Some(s["id"].as_str()?.to_string())).collect())
}

fn logs() -> PathBuf {
    local().join("Roblox").join("logs")
}

pub fn local() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default()
}

/// Studio's logs that were born after `since`.
pub fn logs_since(since: SystemTime) -> impl Iterator<Item = PathBuf> {
    let files = fs::read_dir(logs()).into_iter().flatten().flatten();
    let young =
        move |f: &fs::DirEntry| f.metadata().and_then(|m| m.created()).is_ok_and(|t| t >= since);
    files
        .filter(|f| f.file_name().to_string_lossy().contains("Studio"))
        .filter(young)
        .map(|f| f.path())
}

pub fn head(path: &Path) -> String {
    let mut b = vec![];
    let _ = fs::File::open(path).and_then(|f| f.take(1 << 21).read_to_end(&mut b));
    String::from_utf8_lossy(&b).into_owned()
}

const SIGNED_IN: &str = "Login ready to enter User scope";
/// So long after its birth a Studio no longer signs in, whatever its log says.
const SIGN_IN: Duration = Duration::from_secs(15 * 60);

/// Studio writes its own number into its log, a second after it was born.
pub fn is_of(log: &str, pid: u32) -> bool {
    log.contains(&format!("for process '{pid}'"))
}

/// The log of the Studio that we have just started. When Roblox is slow, it names itself only after 64 s and signs in the second after.
fn our_log(program: &Program, born: SystemTime) -> Option<PathBuf> {
    let end = Instant::now() + secs(80);
    while Instant::now() < end && program.lives() {
        if let Some(log) = logs_since(born - secs(1)).find(|l| is_of(&head(l), program.pid)) {
            return Some(log);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

fn age(born: SystemTime) -> Duration {
    born.elapsed().unwrap_or_default()
}

/// Nobody ends a Studio that signs in: the login of the whole PC could go with it (F24). So this one waits, alone and in no list, until
/// its line is there or it is too old for that.
fn aside(
    pid: u32,
    born: SystemTime,
    lives: impl Fn() -> bool + Send + 'static,
    end: impl FnOnce() + Send + 'static,
) {
    ASIDE.fetch_add(1, Ordering::Relaxed);
    let signed_in = move || {
        logs_since(born - secs(1))
            .map(|l| head(&l))
            .any(|l| is_of(&l, pid) && l.contains(SIGNED_IN))
    };
    std::thread::spawn(move || {
        while lives() && age(born) < SIGN_IN && !signed_in() {
            std::thread::sleep(secs(1));
        }
        end();
        ASIDE.fetch_sub(1, Ordering::Relaxed);
    });
}

static ASIDE: AtomicUsize = AtomicUsize::new(0);

/// Each start leaves one more Studio aside while Roblox does not answer, and nobody may end them: at three it is enough.
fn few_aside() -> Result<(), String> {
    match ASIDE.load(Ordering::Relaxed) {
        0..3 => Ok(()),
        n => Err(format!(
            "login: {n} Studios are stuck in their sign-in, so Roblox may be out of reach; no other starts until one is through"
        )),
    }
}

/// Is one of these Studios in the middle of its sign-in: a young one whose log has not the line, or that has no log yet?
/// When Roblox does not answer, a Studio says its number only after 64 s, and signs in the second after (4 of 4 on 23 Dec).
fn signs_in(studios: &[(u32, SystemTime)], logs: &[(SystemTime, String)]) -> bool {
    studios.iter().filter(|(_, born)| age(*born) < SIGN_IN).any(|(pid, born)| {
        // Windows gives a number out again: a log from before its birth is another one's
        let log = logs.iter().find(|(made, l)| *made + secs(1) >= *born && is_of(l, *pid));
        log.map_or(age(*born) < secs(90), |(_, l)| !l.contains(SIGNED_IN))
    })
}

/// Waits until no Studio of this PC signs in.
pub fn all_signed_in(limit: Duration) -> Result<(), String> {
    let end = Instant::now() + limit;
    let studios = || -> Vec<(u32, SystemTime)> {
        let all = programs("RobloxStudioBeta").into_iter();
        all.filter_map(|(pid, _)| Some((pid, win::born(pid)?))).collect()
    };
    let logs = || -> Vec<(SystemTime, String)> {
        let all = logs_since(SystemTime::now() - SIGN_IN);
        all.filter_map(|l| Some((l.metadata().ok()?.created().ok()?, head(&l)))).collect()
    };
    while signs_in(&studios(), &logs()) {
        if Instant::now() > end {
            return Err(format!(
                "login: a Studio on this PC has been signing in for more than {} s, so no other may start",
                limit.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn programs(name: &str) -> Vec<(u32, PathBuf)> {
    let is = |p: &Path| p.file_stem().is_some_and(|n| n.eq_ignore_ascii_case(name));
    win::programs().into_iter().filter(|(_, p)| is(p)).collect()
}

/// Our copy of a place, and the lock that Studio lays beside it.
pub fn away(file: &Path) {
    let _ = fs::remove_file(file);
    let _ = fs::remove_file(format!("{}.lock", file.display()));
}

/// Our own folder of the newest Studio on this PC: hard links, so it takes no space, and what runs from here is ours.
pub fn folder(home: &Home) -> Result<PathBuf, String> {
    let versions =
        fs::read_dir(local().join("Roblox").join("Versions")).into_iter().flatten().flatten();
    let age = |d: &fs::DirEntry| d.path().join(STUDIO).metadata().and_then(|m| m.modified()).ok();
    let newest = versions.filter_map(|d| Some((age(&d)?, d))).max_by_key(|(age, _)| *age);
    let from = newest.ok_or("Roblox Studio is not installed on this PC")?.1;
    let to = home.dir.join("studio").join(from.file_name());
    let no = |e: std::io::Error| format!("{} can not be made: {e}", to.display());
    let file = to.join("ClientSettings").join("ClientAppSettings.json");
    let switches = switches();
    if !to.join("ready").exists() || fs::read_to_string(&file).ok().as_ref() != Some(&switches) {
        mirror(&from.path(), &to).map_err(no)?;
        fs::create_dir_all(to.join("ClientSettings"))
            .and_then(|()| fs::write(&file, &switches))
            .map_err(no)?;
        fs::write(to.join("ready"), "").map_err(no)?;
    }
    Ok(to)
}

/// 23,000 links: eight at a time took 4 to 6 s where one after the other took 8 to 20, and the first job of a new Studio waits for them.
fn mirror(from: &Path, to: &Path) -> std::io::Result<()> {
    let (mut links, mut folders) = (vec![], vec![(from.to_path_buf(), to.to_path_buf())]);
    while let Some((from, to)) = folders.pop() {
        fs::create_dir_all(&to)?;
        for f in fs::read_dir(from)? {
            let f = f?;
            let goal = to.join(f.file_name());
            if !f.file_type()?.is_dir() {
                links.push((f.path(), goal));
            } else if f.file_name() != "ClientSettings" {
                // Not the owner's own switches: a link to that file would change it for his Studio, too.
                folders.push((f.path(), goal));
            }
        }
    }
    let link =
        |(from, to): &(PathBuf, PathBuf)| match to.exists() || fs::hard_link(from, to).is_ok() {
            true => Ok(()),
            false => fs::copy(from, to).map(drop),
        };
    std::thread::scope(|s| {
        let some = links.chunks(links.len() / 8 + 1);
        let all: Vec<_> = some.map(|l| s.spawn(move || l.iter().try_for_each(link))).collect();
        all.into_iter().try_for_each(|t| t.join().expect("a link does not panic"))
    })
}

/// Our folders of older Studios: their hard links would keep the 1 to 2 GB of a version that Roblox has long taken away.
pub fn old_versions(home: &Home) {
    let Ok(newest) = folder(home) else { return };
    let runs = win::programs();
    for dir in fs::read_dir(home.dir.join("studio")).into_iter().flatten().flatten() {
        let dir = dir.path();
        if dir != newest && !runs.iter().any(|(_, p)| p.starts_with(&dir)) {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

/// When a hub starts, before it has a Studio or a link: what one before us has left behind. Only what runs from our own folder is ours.
/// Nearly always there is no Studio: Windows ends it with its hub, except in the middle of its sign-in. All Studios of the PC hang on the
/// one link helper that listens (F254, F266): if that is ours, it ends only when no Studio at all is there.
pub fn clean(home: &Home) {
    let ours = fs::canonicalize(home.dir.join("studio")).ok();
    let ours = |(_, p): &&(u32, PathBuf)| {
        ours.as_ref().is_some_and(|o| fs::canonicalize(p).is_ok_and(|p| p.starts_with(o)))
    };
    let studios = programs("RobloxStudioBeta");
    for (pid, _) in studios.iter().filter(ours) {
        if let (Some(left), Some(born)) = (win::Left::hold(*pid), win::born(*pid)) {
            let left = Arc::new(left);
            let seen = left.clone();
            aside(*pid, born, move || seen.lives(), move || left.end());
        }
    }
    let (host, helpers) = (win::listener(13469), programs("StudioMCP"));
    let idle = |h: &&(u32, PathBuf)| studios.is_empty() || host.is_some_and(|host| host != h.0);
    let old = helpers.iter().filter(ours).filter(idle);
    old.filter_map(|h| win::Left::hold(h.0)).for_each(|h| h.end());
    let _ = fs::remove_dir_all(home.dir.join("open"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Red when a stranger's Studio gets more than the harmless question, or when a message that goes to all is taken for ours.
    #[test]
    fn our_number_is_found_and_no_stranger_is_harmed() {
        let path = std::env::temp_dir().join(format!("kit-test-whose-{}", std::process::id()));
        let ours = fs::File::create(&path).unwrap();
        let mut log = Log::follow(&path).unwrap();
        let (tell, asked) = std::sync::mpsc::channel();
        let busy = std::cell::Cell::new(true);
        let link = Link::stand_in(move |tool, args| {
            if busy.replace(false) {
                return "the link refuses: Request timeout".into(); // some Studio was slow: that is nobody's end
            }
            let id = args["studio_id"].as_str().unwrap_or_default().to_string();
            if id.is_empty() || id == "ours" {
                writeln!(&ours, "2026-12-23T15:41:36.372Z,0.372715,647c,7 [DFLog::WebSocketTrace] ws: 1 received type: 2").unwrap();
            }
            tell.send((id, tool.to_string())).unwrap();
            let one = |id| json!({"id": id, "headless": true, "state": "Place is not open"});
            json!({"studios": (["old", "stranger", "ours"].map(one))}).to_string()
        });
        assert_eq!(whose(&link, &mut log, &["old".into()]), Ok(Some("ours".into())));
        assert_eq!(whose(&link, &mut log, &["old".into(), "ours".into()]), Ok(None));
        let asked: Vec<_> = asked.try_iter().filter(|(id, _)| !id.is_empty()).collect();
        assert!(asked.iter().all(|(id, tool)| id != "old" && tool == "get_studio_state"));
        assert!(asked.iter().any(|(id, _)| id == "stranger"));
        let _ = fs::remove_file(path);
    }

    /// Red when a Studio could be started or ended while another, or it itself, signs in: that signs the whole PC out.
    #[test]
    fn a_sign_in_is_never_cut_short() {
        let ago = |s: u64| SystemTime::now() - secs(s);
        let log = |pid: u32, more: &str| format!("Notifier for process '{pid}' with id\n{more}\n");
        let (signs, signed) = ((ago(2), log(7, "")), (ago(2), log(7, SIGNED_IN)));
        assert!(signs_in(&[(7, ago(300))], &[(ago(2), log(77, SIGNED_IN)), signs.clone()]));
        assert!(signs_in(&[(7, ago(3))], &[(ago(99), log(7, SIGNED_IN))]), "another one's old log");
        assert!(signs_in(&[(7, ago(3))], &[]), "it is too young to have a log");
        assert!(signs_in(&[(7, ago(64))], &[]), "Roblox does not answer it: it signs in later");
        assert!(!signs_in(&[(7, ago(100))], &[]), "no log for so long: not one that signs in");
        assert!(!signs_in(&[(7, ago(3))], std::slice::from_ref(&signed)));
        assert!(!signs_in(&[(7, ago(16 * 60))], std::slice::from_ref(&signs)));

        // The same for the end: nothing until the line is there
        let dir = std::env::temp_dir().join(format!("kit-test-aside-{}", std::process::id()));
        let logs = dir.join("Roblox").join("logs");
        fs::create_dir_all(&logs).unwrap();
        unsafe { std::env::set_var("LOCALAPPDATA", &dir) }; // nobody else reads it in the tests
        let (tell, ended) = std::sync::mpsc::channel();
        assert!(few_aside().is_ok());
        aside(8, ago(14 * 60), || true, || ());
        aside(9, ago(14 * 60), || true, || ());
        assert!(few_aside().is_ok(), "one hung Studio, or two, stop nobody");
        aside(6, SystemTime::now(), || false, || ());
        std::thread::sleep(Duration::from_millis(200));
        assert!(few_aside().is_ok(), "one that has ended by itself does not count");
        aside(7, SystemTime::now(), || true, move || tell.send(()).unwrap());
        assert!(few_aside().unwrap_err().starts_with("login"));
        fs::write(logs.join("1_Studio_last.log"), signs.1).unwrap();
        assert!(ended.recv_timeout(Duration::from_millis(1500)).is_err(), "ended in its sign-in");
        fs::write(logs.join("1_Studio_last.log"), signed.1).unwrap();
        assert!(ended.recv_timeout(secs(5)).is_ok());
        std::thread::sleep(Duration::from_millis(50));
        assert!(few_aside().is_ok(), "one is through");
        let _ = fs::remove_dir_all(dir);
    }
}

/// With a real Studio: `python -I lab/short/real.py studio`.
#[cfg(test)]
mod real {
    use super::*;

    /// Started twice at the same moment, from two homes: four Studios, and each kit must open its places in its own two.
    #[test]
    #[ignore = "starts two real Studios"]
    fn two_at_once() {
        let home = Home::open().unwrap();
        let place = PathBuf::from(std::env::var_os("KIT_PLACE").unwrap());
        std::thread::scope(|s| {
            for n in 1..=2 {
                let (home, place) = (&home, &place);
                s.spawn(move || {
                    let began = Instant::now();
                    let mut studio = Studio::start(home).unwrap();
                    let (number, up) = (studio.host.clone(), began.elapsed().as_secs_f64());
                    studio.open(place).unwrap();
                    let said = studio.luau("Edit", "return #workspace:GetChildren()", secs(9));
                    let all = began.elapsed().as_secs_f64();
                    println!(
                        "Studio {n}: {number} after {up:.1} s, open after {all:.1} s, says {said:?}"
                    );
                    std::thread::sleep(secs(5)); // so that all four are there together
                    studio.end();
                });
            }
        });
    }

    #[test]
    #[ignore = "starts a real Studio"]
    fn ten_places_one_after_the_other() {
        let home = Home::open().unwrap();
        let place = PathBuf::from(std::env::var_os("KIT_PLACE").unwrap());
        let mut last = Instant::now();
        let mut lap = |what: String| {
            println!("{:7.3} s  {what}", last.elapsed().as_secs_f64());
            last = Instant::now();
        };
        folder(&home).unwrap();
        lap("our folder is there".into());
        let mut studio = Studio::start(&home).unwrap();
        lap(format!("started: {}, {:.2} GB", studio.host, studio.program.gb()));
        for n in 1..=10 {
            studio.open(&place).unwrap();
            lap(format!("open {n}"));
            let said = studio.luau("Edit", "return #workspace:GetChildren()", secs(9)).unwrap();
            lap(format!("asked: {said}"));
            studio.close().unwrap();
            lap(format!(
                "closed, {:.2} GB, {:.1} core-s",
                studio.program.gb(),
                studio.program.cpu()
            ));
        }
        studio.end();
        lap("ended".into());
        assert!(!studio.program.lives());
        assert_eq!(fs::read_dir(home.dir.join("open")).unwrap().count(), 0, "copies left behind");
    }
}
