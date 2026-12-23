//! One Studio without a window. It is started once, signs in, and then takes a fresh copy of one place after the other (F222, F234).
//! The hub starts, opens, closes and ends it; `play.rs` plays a job in the open place; `shot.rs` and `input.rs` ask it through `tool`.
//!
//! The one idea: Studio's own log says what has happened, 0.35 s before the link does, and it names things nobody else can know.
//! So a number on the link is ours when OUR log names the file we asked that number for.

use crate::folder::{Home, alike};
use crate::link::{self, Link, Trip};
use crate::log::{Line, Log};
use crate::win::{self, Program, StartLock};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

/// Roblox's own switches, in our copy of Studio's folder only. 60 frames a second, as players have them; else the owner's own Studio
/// setting counts, and an open place burns 18 % of a core instead of 9 (F272). And when Roblox refuses the web call that Studio's assistant
/// makes in each new place, Studio's web client does not rest for 5 s before the place answers (F278). Roblox's own list holds only rules for joining a live game there.
const SWITCHES: &str = r#"{
  "DFIntTaskSchedulerTargetFps": "60",
  "FFlagGameBasicSettingsFramerateCap5": "False",
  "DFStringHttpRetryOverridesDsv2": "429:GET:apis.roblox.com:/studio-assistant/v1/skills/assets:none::"
}"#;
/// The other half of `was` in play.luau.
const TIDY: &str = r#"
local was = _G.KIT
if not was then return true end
for _, s in was.ours do s:Destroy() end
was.ours, was.n = {}, nil
game:GetService("HttpService").HttpEnabled = was.web
return #game:GetDescendants() == was.count"#;
const STUDIO: &str = "RobloxStudioBeta.exe";
/// What one Studio may take at most, so that a job that eats memory ends itself and not the PC.
pub const MOST_GB: f64 = 8.0;

pub struct Studio {
    link: Arc<Link>,
    /// Its own, and in a test with more players those of all copies (window.rs).
    logs: Vec<Log>,
    program: Program,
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
    /// Edit is no longer what the file holds.
    changed: bool,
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
        let (mut studio, others, _one) = Studio::launch(home, None, MOST_GB)?;
        studio.host = studio.our_number(&others)?;
        Ok(studio)
    }

    /// Signed in, and ours. With a `place`, a copy that belongs to us, it has a window and keeps that place for life (F265). The lock comes
    /// back with the numbers that stood on the link before: who has to tell ours from a new one keeps it until then.
    pub fn launch(
        home: &Home,
        place: Option<PathBuf>,
        gb: f64,
    ) -> Result<(Studio, Vec<String>, StartLock), String> {
        let folder = folder(home)?;
        let dir = home.dir.join("open");
        let no = |e: std::io::Error| format!("Studio does not start: {e}");
        fs::create_dir_all(&dir).map_err(no)?;
        let link = link::shared(&folder)?;
        let one = turn()?;
        let others = numbers(&link)?;
        let began = SystemTime::now();
        let path = place.as_ref().map(|p| p.to_string_lossy());
        let args = path.as_ref().map_or(vec!["--headless"], |p| vec!["-localPlaceFile", p]);
        let program = Program::start(&folder.join(STUDIO), &args, &dir, gb).map_err(no)?;
        let log = our_log(&folder, began, &program)?;
        let mut studio = Studio {
            link,
            logs: vec![log],
            program,
            host: String::new(),
            dir,
            opened: 0,
            place: place.map(|file| Place {
                id: String::new(),
                file,
                plays: false,
                changed: false,
            }),
            lines: VecDeque::new(),
            uploads: 0,
            hangs: false,
        };
        // Three minutes: it may hang, but it must not be ended in the middle of a sign-in (F24).
        let signed_in =
            studio.wait(secs(180), None, |h| matches!(h, Heard::Log(Line::SignedIn)).then_some(()));
        if signed_in?.is_some() {
            studio.program.ends_with_us().map_err(no)?;
            return Ok((studio, others, one));
        }
        studio.end();
        Err("Studio did not sign in within 3 minutes. Is the owner signed in to Roblox Studio on this PC?".into())
    }

    /// Which of the new numbers on the link is this Studio? Each is asked for a file in a folder that does not exist. Studio refuses, and
    /// says so in its own log with the name of the file. A stranger's empty Studio only refuses.
    fn our_number(&mut self, others: &[String]) -> Result<String, String> {
        let end = Instant::now() + secs(60);
        let mut asked = vec![];
        while Instant::now() < end {
            for id in numbers(&self.link)? {
                if !others.contains(&id) && !asked.contains(&id) {
                    let nowhere = self.dir.join("nowhere").join(format!(
                        "{}-{}.rbxl",
                        self.program.pid,
                        asked.len()
                    ));
                    self.link.send("open_place", json!({"studio_id": id, "file_path": nowhere}))?;
                    asked.push(id);
                }
            }
            let pid = self.program.pid;
            let ours = |h: Heard| match h {
                Heard::Log(Line::Refused(why)) => {
                    (0..asked.len()).find(|n| why.contains(&format!("{pid}-{n}.rbxl")))
                }
                _ => None,
            };
            if let Some(n) = self.wait(secs(1), None, ours)? {
                return Ok(asked.swap_remove(n));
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

    /// `from` lies open as it is on the disk, no game runs. The place of the job before is used again if it is the same and that job had
    /// no edit parts (F288); else a copy of `from` is opened. A missing file would open as an empty place (F2), so the copy is made here.
    pub fn open(&mut self, from: &Path) -> Result<(), String> {
        let same = |p: &Place| !p.changed && alike(from, &p.file).unwrap_or(false);
        if self.place.as_ref().is_some_and(same) && self.tidy()? {
            return Ok(());
        }
        self.close()?;
        self.opened += 1;
        let name = format!("{}-{}", self.program.pid, self.opened);
        let file = self.dir.join(name).with_extension(from.extension().unwrap_or("rbxl".as_ref()));
        fs::copy(from, &file).map_err(|e| format!("{} can not be copied: {e}", from.display()))?;
        let mut trip =
            self.link.send("open_place", json!({"studio_id": self.host, "file_path": file}))?;
        let ours = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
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
        let id = self
            .wait(secs(120), Some(&mut trip), opened)?
            .ok_or("the place was not open after 2 minutes")??;
        self.place = Some(Place { id, file, plays: false, changed: false });
        // The link learns of the new number a moment later. Until then it refuses, and a refused trip has done nothing.
        while let Err(e) = self.luau("Edit", "return 42", secs(60)) {
            if !e.contains("not connected") {
                return Err(format!("the open place does not answer: {e}"));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    /// Stops the game and takes our scripts out of Edit. Does it then hold as many things as before our first trip?
    pub fn tidy(&mut self) -> Result<bool, String> {
        if self.plays() {
            self.tool("start_stop_play", json!({"is_start": false}))?;
        }
        if let Some(p) = &mut self.place {
            p.plays = false;
        }
        Ok(self.luau("Edit", TIDY, secs(30))? == "true")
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

    /// The next job can not have this place.
    pub fn changed(&mut self) {
        if let Some(p) = &mut self.place {
            p.changed = true;
        }
    }

    /// Back to an empty Studio. Refused while a game still starts, so it is asked again. An error: this Studio is of no use any more.
    pub fn close(&mut self) -> Result<(), String> {
        if self.host.is_empty() {
            return Err("a Studio with a window keeps its place for life: end it".into()); // F265
        }
        let Some(place) = self.place.take() else {
            return Ok(());
        };
        if self.hangs {
            return Err("Studio hangs".into());
        }
        let end = Instant::now() + secs(60);
        loop {
            let mut trip = self.link.send("close_place", json!({"studio_id": place.id}))?;
            let closed = |h: Heard| match h {
                Heard::Log(Line::Closed(id)) if id == place.id => Some(Ok(())),
                Heard::Link(v) if v["isError"] != true => Some(Ok(())),
                Heard::Link(v) => Some(Err(link::text(&v))),
                Heard::Log(_) => None,
            };
            match self
                .wait(secs(60), Some(&mut trip), closed)?
                .ok_or("Studio does not say that the place is closed")?
            {
                Ok(()) => break,
                Err(e) if Instant::now() > end => {
                    return Err(format!("the place does not close: {e}"));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
        }
        let _ = fs::remove_file(place.file);
        Ok(())
    }

    /// Any tool of Studio's link, in the open place: the `result` of the call.
    pub fn tool(&self, name: &str, args: Value) -> Result<Value, String> {
        self.send(name, args)?.wait(secs(60))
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
        Ok(link::text(&self.send("execute_luau", args)?.wait(limit)?))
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

    /// What was said until now belongs to nobody.
    pub fn forget(&mut self) {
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

    pub fn pid(&self) -> u32 {
        self.program.pid
    }

    /// Itself and all it has started.
    pub fn pids(&self) -> Vec<u32> {
        self.program.pids()
    }

    pub fn gb(&self) -> f64 {
        self.program.gb()
    }

    /// Seconds of one core since it was started.
    pub fn cpu(&self) -> f64 {
        self.program.cpu()
    }

    pub fn end(&mut self) {
        self.program.end();
        if let Some(place) = self.place.take() {
            let _ = fs::remove_file(place.file);
        }
    }
}

/// Only one Studio of the PC starts at a time, and only when every young one, the owner's too, has signed in: they share one login, and
/// two that renew it at once sign the whole PC out (F20 to F22).
pub fn turn() -> Result<StartLock, String> {
    let one = StartLock::take(secs(180))
        .map_err(|e| format!("another Studio has been starting for 3 minutes: {e}"))?;
    all_signed_in(secs(90))?;
    Ok(one)
}

/// All Studios on the link, all of the PC.
fn list(link: &Link) -> Result<Vec<Value>, String> {
    let text = link::text(&link.send("list_roblox_studios", json!({}))?.wait(secs(20))?);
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

/// The log of the Studio we have just started: the only new one that names our folder, because we hold the start lock.
fn our_log(folder: &Path, began: SystemTime, program: &Program) -> Result<Log, String> {
    let plain = |s: &str| s.replace('\\', "/").to_lowercase();
    let ours = format!("setassetfolder {}/content", plain(&folder.to_string_lossy()));
    let end = Instant::now() + secs(30);
    while Instant::now() < end && program.lives() {
        if let Some(log) = logs_since(began).find(|l| plain(&head(l)).contains(&ours)) {
            return Log::follow(&log, true);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err("the new Studio has written no log".into())
}

/// Waits until no Studio of this PC is in the middle of its sign-in: one whose log is young, held open and without the line.
fn all_signed_in(limit: Duration) -> Result<(), String> {
    let end = Instant::now() + limit;
    let held = |l: &PathBuf| win::open_unwritten(l).is_err_and(|e| win::is_held(&e));
    let signing_in = |l: PathBuf| held(&l) && !head(&l).contains("Login ready to enter User scope");
    while logs_since(SystemTime::now() - secs(180)).any(signing_in) {
        if Instant::now() > end {
            return Err(format!(
                "a Studio on this PC has been signing in for {limit:?}, so no other may start"
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

/// Our own folder of the newest Studio on this PC: hard links, so it takes no space, and what runs from here is ours.
fn folder(home: &Home) -> Result<PathBuf, String> {
    let versions =
        fs::read_dir(local().join("Roblox").join("Versions")).into_iter().flatten().flatten();
    let age = |d: &fs::DirEntry| d.path().join(STUDIO).metadata().and_then(|m| m.modified()).ok();
    let newest = versions.filter_map(|d| Some((age(&d)?, d))).max_by_key(|(age, _)| *age);
    let from = newest.ok_or("Roblox Studio is not installed on this PC")?.1;
    let to = home.dir.join("studio").join(from.file_name());
    let no = |e: std::io::Error| format!("{} can not be made: {e}", to.display());
    let switches = to.join("ClientSettings").join("ClientAppSettings.json");
    if !to.join("ready").exists() || fs::read_to_string(&switches).ok().as_deref() != Some(SWITCHES)
    {
        mirror(&from.path(), &to).map_err(no)?;
        fs::create_dir_all(to.join("ClientSettings"))
            .and_then(|()| fs::write(&switches, SWITCHES))
            .map_err(no)?;
        fs::write(to.join("ready"), "").map_err(no)?;
    }
    Ok(to)
}

fn mirror(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for f in fs::read_dir(from)? {
        let f = f?;
        let goal = to.join(f.file_name());
        if f.file_type()?.is_dir() {
            // Not the owner's own switches: a link to that file would change it for his Studio, too.
            if f.file_name() != "ClientSettings" {
                mirror(&f.path(), &goal)?;
            }
        } else if !goal.exists() && fs::hard_link(f.path(), &goal).is_err() {
            fs::copy(f.path(), &goal)?;
        }
    }
    Ok(())
}

/// When a hub starts: what one before us has left behind. Only what runs from our own folder is ours. Our old link helpers end only
/// when no Studio at all is there that could hang on them (F254, F266).
pub fn clean(home: &Home) -> Result<(), String> {
    let _one = StartLock::take(secs(180))
        .map_err(|e| format!("a Studio has been starting for 3 minutes: {e}"))?;
    all_signed_in(secs(180))?;
    let root = fs::canonicalize(home.dir.join("studio")).map_err(|e| e.to_string())?;
    let is = |p: &Path, name: &str| p.file_stem().is_some_and(|n| n.eq_ignore_ascii_case(name));
    let ours = |p: &Path| fs::canonicalize(p).is_ok_and(|p| p.starts_with(&root));
    for (pid, path) in win::programs() {
        if is(&path, "RobloxStudioBeta") && ours(&path) {
            win::end(pid);
        }
    }
    let all = win::programs();
    if !all.iter().any(|(_, p)| is(p, "RobloxStudioBeta")) {
        for (pid, _) in all.iter().filter(|(_, p)| is(p, "StudioMCP") && ours(p)) {
            win::end(*pid);
        }
    }
    let _ = fs::remove_dir_all(home.dir.join("open"));
    Ok(())
}

/// With a real Studio: `python -I lab/short/real.py studio`.
#[cfg(test)]
mod real {
    use super::*;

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
        lap(format!("started: {}, {:.2} GB", studio.host, studio.gb()));
        for n in 1..=10 {
            studio.open(&place).unwrap();
            lap(format!("open {n}"));
            let said = studio.luau("Edit", "return #workspace:GetChildren()", secs(9)).unwrap();
            lap(format!("asked: {said}"));
            studio.close().unwrap();
            lap(format!("closed, {:.2} GB, {:.1} core-s", studio.gb(), studio.cpu()));
        }
        studio.end();
        lap("ended".into());
        assert!(!studio.program.lives());
        assert_eq!(fs::read_dir(home.dir.join("open")).unwrap().count(), 0, "copies left behind");
    }
}
