//! The few jobs that need a Studio with a window, on a desktop nobody sees: true light in a picture, a phone's screen, more players.
//! The hub asks `needed`, then `start` (in place of `Studio::start` and `open`), plays the job as in any other Studio, and calls `end`.
//!
//! Such a Studio takes one place in its life (F265), so it starts with the place and goes with the job. A test with more players runs in
//! copies of Studio that the link does not reach (F98): the job travels in the place, and its words come out of the logs of the copies.
//! Only a player's picture needs us: his copy lays it into a folder of Roblox.

use crate::folder::Home;
use crate::input;
use crate::job::{Kind, Part, starts};
use crate::log::{Line, Log};
use crate::play::quoted;
use crate::studio::{self, Heard, MOST_GB, Studio};
use crate::win;
use std::collections::HashMap;
use std::fs;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// How many players, and the screen's size when it is not Studio's own.
pub fn game(parts: &[Part]) -> (u8, Option<(u32, u32)>) {
    let game = parts.iter().find_map(|p| match p.kind {
        Kind::Game { players, size, .. } => Some((players, size)),
        _ => None,
    });
    game.unwrap_or((1, None))
}

pub fn needed(parts: &[Part]) -> bool {
    let (players, size) = game(parts);
    let light = |p: &Part| matches!(p.kind, Kind::Shot { light: true, .. });
    players > 1 || size.is_some() || parts.iter().any(light)
}

/// What a game with more players can not do: the line, and why.
pub fn misfit(parts: &[Part]) -> Option<(usize, &'static str)> {
    let (players, size) = game(parts);
    let why = |p: &Part| match &p.kind {
        Kind::Game { .. } if size.is_some() => "`players=` with `size=`. Right: a job for each",
        Kind::Keep => "`keep` with more players. Right: all parts in this job",
        Kind::Studio { .. } => "Studio's tools do not reach a game with more players",
        Kind::Shot { of, .. } if !of.is_empty() => "`of=` with more players: aim in a client part",
        _ => "",
    };
    let mut game = parts.iter().skip_while(|p| players < 2 || !starts(&p.kind));
    game.find(|p| !why(p).is_empty()).map(|p| (p.line, why(p)))
}

// ------------------------------------------------------------------------------------------------ one Studio with a window

/// Silent, a copy of `from` open, the phone's screen set: ready for `play`.
pub fn start(home: &Home, from: &Path, parts: &[Part]) -> Result<Studio, String> {
    let (players, size) = game(parts);
    let dir = home.dir.join("open");
    let name = format!("window-{:016x}", RandomState::new().build_hasher().finish());
    let file = dir.join(name).with_extension(from.extension().unwrap_or("rbxl".as_ref()));
    fs::create_dir_all(&dir)
        .and_then(|()| fs::copy(from, &file))
        .map_err(|e| format!("{} can not be copied: {e}", from.display()))?;
    let gb = MOST_GB + 5.0 * f64::from(players.max(1) - 1); // two and the server took 10.2 at the peak (F256)
    let launched = Studio::launch(home, Some(file.clone()), gb);
    let mut studio = launched.inspect_err(|_| drop(fs::remove_file(&file)))?.0;
    let screen = |s: &Studio| size.map_or(Ok(()), |(w, h)| phone(home, s, w, h));
    let ready = ready(&mut studio).and_then(|()| screen(&studio));
    ready.inspect_err(|_| studio.end()).map(|()| studio)
}

/// Luau of our own in Edit. It says 42 when all went well, else what did not.
fn edit(studio: &Studio, code: &str) -> Result<(), String> {
    let said = studio.luau("Edit", code, Duration::from_secs(30))?;
    if said.trim() == "42" { Ok(()) } else { Err(said) }
}

fn ready(studio: &mut Studio) -> Result<(), String> {
    let end = Instant::now() + Duration::from_secs(120);
    loop {
        let missing = if !studio.is_listed()? {
            "does not show up on Studio's own link"
        } else if !win::silence(studio.pid()) {
            "can not be switched silent in Windows' mixer, and nobody wants to hear its games"
        } else if edit(studio, "return 42").is_err() {
            "does not answer"
        } else {
            return Ok(());
        };
        if Instant::now() > end {
            return Err(format!("for 2 minutes the Studio with a window {missing}"));
        }
        studio.wait(Duration::from_millis(100), None, |_| None::<()>)?; // hears of its end
    }
}

/// How a picture is scaled counts for all Studios of this Windows user (`ViewportScalingMode` in the registry), the owner's too. Before we
/// change it, his way is written down in `scaling`. `end` gives it back: after this job, or after the first one behind a crash.
fn phone(home: &Home, studio: &Studio, w: u32, h: u32) -> Result<(), String> {
    // Without a device no touch, without the last line a picture that shrinks to fit Studio's window (F263)
    const SET: &str = r#"
local s, pick = game:GetService("StudioDeviceSimulatorService"), nil
for _, d in s:GetDeviceListAsync() do pick = pick or string.find(string.lower(d), "iphone") and d end
s:SetDeviceAsync(pick or error("it knows no iPhone", 0))
s:SetOrientationAsync(if W < H then Enum.ScreenOrientation.Portrait else Enum.ScreenOrientation.LandscapeRight)
s:SetResolutionAsync(W, H)
s:SetScalingModeAsync(Enum.DeviceSimulatorScalingMode.ActualResolution)
local began, v = os.clock(), nil
repeat task.wait() v = workspace.CurrentCamera.ViewportSize until v == Vector2.new(W, H) or os.clock() - began > 10
return if v == Vector2.new(W, H) then 42 else `the screen is {v}`"#;
    const HIS: &str =
        r#"return game:GetService("StudioDeviceSimulatorService"):GetScalingModeAsync().Name"#;
    let no = |e| format!("Studio's device simulator does not give a screen of {w}x{h}: {e}");
    let file = home.dir.join("scaling");
    if !file.exists() {
        let his = studio.luau("Edit", HIS, Duration::from_secs(30)).map_err(no)?;
        fs::write(file, his.trim()).map_err(|e| no(e.to_string()))?;
    }
    edit(studio, &format!("local W, H = {w}, {h}{SET}")).map_err(no)
}

pub fn end(home: &Home, studio: &mut Studio) {
    let file = home.dir.join("scaling");
    if let Ok(his) = fs::read_to_string(&file) {
        let _ = studio.stop();
        let back = format!(
            r#"local s = game:GetService("StudioDeviceSimulatorService")
s:SetScalingModeAsync(Enum.DeviceSimulatorScalingMode[{}]) s:StopSimulationAsync() return 42"#,
            quoted(&his)
        );
        if edit(studio, &back).is_ok() {
            let _ = fs::remove_file(file);
        }
    }
    studio.end();
}

// ------------------------------------------------------------------------------------------------ more players

/// play.luau plays for the first player. Here `player()` is the one of the part that runs, and before the first part the last one to come,
/// up to 15 s behind the server.
/// shortcut: changes four words of play.luau on their way, until its writer takes them into the file.
pub fn for_more(inside: &str, count: u8) -> String {
    let of_the_part =
        format!("Players:FindFirstChild(\"Player\" .. (if p then p.player else {count}))");
    let inside = inside.replace("wait(START, player)", "wait(START + 60, player)");
    inside.replace("player()", "player(p)").replace("Players:GetPlayers()[1]", &of_the_part)
}

/// What the player's own script does for a part. With more players he takes the picture, too.
pub fn code(part: &Part, players: u8) -> Option<String> {
    const SHOT: &str = r#"local done = false game:GetService("CaptureService"):TakeScreenshotCaptureAsync(function() done = true end, { UICaptureMode = Enum.UICaptureMode.All }) while not done do task.wait() end return """#;
    let shot = players > 1 && matches!(part.kind, Kind::Shot { .. });
    input::code(part).or(shot.then(|| SHOT.into()))
}

/// The first words of our script on each side, in one line. `name` is the word of this try: a server that says another one has loaded
/// somebody else's place. A player says his name once he has a picture: it is 1 x 1 for 2 to 7 s (F257). All desktops share one mouse
/// pointer, and Studio may start his copy without our guard (win.rs, F169), so his game never holds it.
pub fn hello(side: &str, name: &str) -> String {
    const PLAYER: &str = r#"repeat task.wait() until workspace.CurrentCamera and workspace.CurrentCamera.ViewportSize.X > 100 game:GetService("RunService"):BindToRenderStep("NAME", 9999, function() game:GetService("UserInputService").MouseBehavior = Enum.MouseBehavior.Default end) print("NAME|hello|" .. game:GetService("Players").LocalPlayer.Name) "#;
    (if side == "Server" { "print(\"NAME|hello|\") " } else { PLAYER }).replace("NAME", name)
}

/// The programs of one test by the player's name; the server's has none.
type Pids = HashMap<String, u32>;
pub struct Players {
    pids: Pids,
    since: SystemTime,
}

impl Players {
    /// The scripts are planted. Starts the game and comes back when the server and every player have said the word of this try; from then on
    /// `studio` hears all of their logs. All tests of a PC go through one file, `server.rbxl` (F99), and two that start within seconds load
    /// each other's place (F260): so until then we hold the lock that all starts of kit share.
    pub fn start(studio: &mut Studio, name: &str, count: u8) -> Result<Players, String> {
        let _one = studio::lock()?;
        studio::all_signed_in(Duration::from_secs(90))?;
        while login_gets_old() {
            std::thread::sleep(Duration::from_secs(1));
        }
        // The owner's own file, from his last test, is put aside. The first line: what a killed run of ours has left (F261)
        let file = studio::local().join("Roblox").join("server.rbxl");
        let his = file.with_extension("rbxl.kit");
        let _ = fs::rename(&his, &file);
        // A young one is of somebody who does not know our lock, and his Studio still reads it
        let age = || file.metadata().ok()?.modified().ok()?.elapsed().ok();
        while age().is_some_and(|age| age < Duration::from_secs(20)) {
            std::thread::sleep(Duration::from_millis(200));
        }
        let _ = fs::rename(&file, &his);
        let since = SystemTime::now();
        let pids = come(studio, name, count, since);
        if fs::rename(&his, &file).is_err() && pids.is_ok() {
            let _ = fs::remove_file(&file); // he had none: this one is ours
        }
        Ok(Players { pids: pids?, since })
    }

    /// The picture that a player has just taken, as a file of ours; gives the line for the answer.
    pub fn picture(&self, player: u8, to: &Path) -> Result<String, String> {
        let pid = self.pids.get(&format!("Player{player}")).ok_or("nobody has this name")?;
        let whole =
            |f: &PathBuf| fs::read(f).is_ok_and(|png| png.ends_with(b"IEND\xAE\x42\x60\x82"));
        for _ in 0..200 {
            if let Some(file) = pictures(*pid, self.since).into_iter().find(whole) {
                let made = win::picture(&file, None, 1280.0, to); // as wide as those of shot.rs (F108)
                let _ = fs::remove_file(file);
                return made.map(|(wide, high, _)| format!("{wide} x {high}"));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Err(format!("the picture of player {player} did not come onto the disk within 10 s"))
    }
}

/// Takes the pictures away, also those the game itself has made.
impl Drop for Players {
    fn drop(&mut self) {
        for file in self.pids.values().flat_map(|pid| pictures(*pid, self.since)) {
            let _ = fs::remove_file(file);
        }
    }
}

/// Waits for the server and all players: a new log is ours when its program is one of ours.
fn come(studio: &mut Studio, name: &str, count: u8, since: SystemTime) -> Result<Pids, String> {
    // shortcut: the link ends what it has started after 15 minutes (F275), this test too; when a job needs longer, a plugin has to start it
    let code = format!(
        r#"task.spawn(function()
	local good, e = pcall(function() game:GetService("StudioTestService"):ExecuteMultiplayerTestAsync({count}, {{}}) end)
	print("{name}|over|" .. (if good then "it is over already" else tostring(e)))
end) return 42"#
    );
    edit(studio, &code)?;
    let end = Instant::now() + Duration::from_secs(90); // 22 to 32 s is usual (F101)
    let (mut seen, mut logs, mut lines, mut here) = (vec![], vec![], vec![], HashMap::new());
    while here.len() <= count.into() {
        for path in studio::logs_since(since).filter(|p| !seen.contains(p)).collect::<Vec<_>>() {
            let head = studio::head(&path);
            if let Some(pid) = studio.program.pids().iter().find(|pid| studio::is_of(&head, **pid))
            {
                logs.push((*pid, Log::follow(&path, true)?));
            }
            // It names its program a second after it was born
            if head.contains("for process '") {
                seen.push(path);
            }
        }
        for (pid, log) in &mut logs {
            for line in log.more() {
                match greets(&line) {
                    Some((whose, who)) if whose == name => drop(here.insert(who.into(), *pid)),
                    Some(_) => return Err("the test has loaded the place of another one".into()),
                    None => lines.push(line),
                }
            }
        }
        let refused = |h: Heard| {
            let Heard::Log(Line::Print(t)) = h else { return None };
            Some(t.strip_prefix(name)?.strip_prefix("|over|")?.to_string())
        };
        if let Some(why) = studio.wait(Duration::from_millis(50), None, refused)? {
            return Err(format!("Studio does not play with {count} players: {why}"));
        }
        if Instant::now() > end {
            let who = here.keys();
            return Err(format!("of the server and {count} players came within 90 s only {who:?}"));
        }
    }
    studio.hears(logs.into_iter().map(|(_, log)| log).collect(), lines);
    Ok(here)
}

/// What our scripts say first: whose try it is, and which player, nobody on the server.
fn greets(line: &Line) -> Option<(&str, &str)> {
    let Line::Print(t) = line else { return None };
    t.split_once("|hello|").filter(|(name, _)| name.starts_with("KIT"))
}

/// The players' copies start in the same second (158 of 203 tests), up to 15 s behind us. Is the login 14 minutes old by then, both renew
/// it, and the PC is signed out (F20). Older is fine: the server's copy comes first and renews it alone. All 67 renewals in the logs of
/// 23 Dec came within 3 s of a start, at a login of 14 minutes, so the birth of that log tells its age.
fn login_gets_old() -> bool {
    let renewed = |ago| {
        let mut logs = studio::logs_since(SystemTime::now() - Duration::from_secs(ago));
        logs.any(|l| studio::head(&l).contains("Retrieved new access token"))
    };
    renewed(850) && !renewed(780)
}

/// The pictures of one of our copies. An older one is of a program that had the number before: not ours to touch.
fn pictures(pid: u32, since: SystemTime) -> Vec<PathBuf> {
    let files = fs::read_dir(studio::local().join("Roblox").join("tmp-capture-storage"));
    let ours = |f: &fs::DirEntry| {
        let born = f.metadata().and_then(|m| m.created());
        is_of(&f.file_name().to_string_lossy(), pid) && born.is_ok_and(|t| t >= since)
    };
    files.into_iter().flatten().flatten().filter(ours).map(|f| f.path()).collect()
}

/// `wob-<process><6 digits>` (F258): 1234 is not the beginning of 12345.
fn is_of(file: &str, pid: u32) -> bool {
    let rest = file.strip_prefix(&format!("wob-{pid}"));
    rest.is_some_and(|r| r.len() == 6 && r.bytes().all(|b| b.is_ascii_digit()))
}

/// With a real Studio, at night: `python -I -X utf8 lab/two/window.py`.
#[cfg(test)]
#[path = "../lab/two/window.rs"]
mod real;

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(text: &str) -> Vec<Part> {
        crate::job::read(text).unwrap().remove(0).parts
    }

    /// Red when a job that needs a window gets none, or when a part that can not work starts four Studios first.
    #[test]
    fn which_jobs_need_a_window_and_which_can_not_work() {
        let need = |text: &str| needed(&parts(text));
        assert!(!need("--@ shot") && !need("--@ game web") && !need("--@ game players=0"));
        assert!(need("--@ shot light") && need("--@ game size=9x9") && need("--@ game players=2"));
        let two = |more: &str| misfit(&parts(&format!("--@ game players=2\n--@ {more}")));
        for fine in ["key W 1s player=2", "click Buy", "shot player=2", "wait 1s", "type a"] {
            assert_eq!(two(fine), None, "{fine}");
        }
        for bad in ["shot of=Workspace.A", "keep", "studio a"] {
            assert_eq!(two(bad).map(|(line, _)| line), Some(2), "{bad}");
            assert_eq!(misfit(&parts(&format!("--@ server\n--@ {bad}"))), None, "{bad}");
        }
        assert!(misfit(&parts("--@ game players=2 size=9x9")).is_some());
        assert_eq!(misfit(&parts("--@ shot of=Workspace.A\n--@ game players=2")), None);
    }

    /// Red when another test's server could pass for ours (F260), or a stranger's picture for our player's.
    #[test]
    fn whose_is_it() {
        assert_eq!(greets(&Line::Print("KITab|hello|".into())), Some(("KITab", "")));
        assert_eq!(greets(&Line::Print("KITcd|hello|Player2".into())), Some(("KITcd", "Player2")));
        assert_eq!(greets(&Line::Print("a game says |hello|".into())), None);
        assert!(is_of("wob-1234567890", 1234));
        assert!(!is_of("wob-12345678901", 1234) && !is_of("wob-1234567890", 123));
    }

    /// Red when play.luau has changed and a part of player 2 would play for player 1.
    #[test]
    fn play_luau_plays_for_the_player_of_the_part() {
        let text = for_more(include_str!("play.luau"), 3);
        let whom =
            "(p) return Players:FindFirstChild(\"Player\" .. (if p then p.player else 3)) end";
        let me = "local me = player(p) return";
        for line in [whom, "ask, player(p), p.n", me, "wait(START + 60, player)"] {
            assert_eq!(text.matches(line).count(), 1, "{line}");
        }
    }
}
