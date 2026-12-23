//! The few jobs that need a Studio with a window, on a desktop nobody sees: true light in a picture, a phone's screen, more players.
//! The hub asks `needed`, then `start` (in place of `Studio::start` and `open`), plays the job as in any other Studio, and calls `end`.
//!
//! Such a Studio takes one place in its life (F265), so it starts with the place and goes with the job. A test with more players runs in
//! copies of Studio that the link does not reach (F98): the job travels in the place, and its words come out of the logs of the copies.
//! For a click, a key, a picture our script in the player's copy says where, `Players` does it from outside, the script sees it arrive.

use crate::folder::Home;
use crate::job::{Kind, Part, Target};
use crate::log::{Line, Log};
use crate::play::{quoted, starts};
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
        Kind::Type { .. } => "`type` with more players. Right: set the text in a client part",
        Kind::Studio { .. } => "Studio's tools do not reach a game with more players",
        Kind::Shot { of, .. } if !of.is_empty() => "`of=` with more players: aim in a client part",
        Kind::Click { target: Target::Path(p), .. } if !p.starts_with("PlayerGui.") => {
            "with more players a click takes only what stands in PlayerGui"
        }
        Kind::Key { key, .. } if win::key(key).is_none() => win::KEYS,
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
        let _ = studio.tidy(); // no game runs any more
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

/// play.luau plays for the first player. Here `player()` is the one of the part that runs, and before the first part the last one to come.
/// shortcut: changes two words of play.luau on their way, until its writer takes them into the file.
pub fn for_more(inside: &str, count: u8) -> String {
    let of_the_part =
        format!("Players:FindFirstChild(\"Player\" .. (if p then p.player else {count}))");
    inside.replace("player()", "player(p)").replace("Players:GetPlayers()[1]", &of_the_part)
}

/// A click, a key or a picture as a part that the server runs itself.
pub fn hand(n: usize, part: &Part) -> String {
    let (kind, by, what, hold) = match &part.kind {
        Kind::Key { key, hold } => ("key", "key", key.as_str(), hold.as_secs_f64()),
        Kind::Click { target, hover } => {
            let (Target::Words(what) | Target::Path(what)) = target;
            let by = if matches!(target, Target::Path(_)) { "path" } else { "words" };
            (if *hover { "hover" } else { "click" }, by, what.as_str(), 0.0)
        }
        _ => ("picture", "words", "", 0.0),
    };
    let (player, what) = (part.player, quoted(what));
    format!("return KIT.hand({n}, {{player={player}, kind=\"{kind}\", {by}={what}, hold={hold}}})")
}

/// Our own end of the script on each side. NAME is the word of this try: a server that says another one has loaded somebody else's place.
pub fn tail(side: &str, name: &str) -> String {
    (if side == "Server" { SERVER } else { CLIENT }).replace("NAME", name)
}

const SERVER: &str = r#"
local Players, hand = game:GetService("Players"), Instance.new("RemoteFunction")
hand.Name, hand.Parent = "NAMEhand", script.Parent
KIT.log("NAME|hello|")
function KIT.hand(n, what)
	for try = 1, 3 do -- one that got lost has done nothing
		local who = Players:FindFirstChild("Player" .. what.player)
		local at = if who then hand:InvokeClient(who, "where", what) else `player {what.player} is not in the game`
		if type(at) == "string" then error(at, 0) end
		KIT.log(`NAME|{n}|there|1|1|{try} {table.concat(at, " ")}`)
		if hand:InvokeClient(who, "came") then return end
	end
	error(`the {what.kind} did not reach player {what.player}, three times`, 0)
end"#;

const CLIENT: &str = r#"
local Input, me = game:GetService("UserInputService"), game:GetService("Players").LocalPlayer
KIT.log("NAME|hello|" .. me.Name)
-- All desktops share one mouse pointer, and Studio may start this copy without our guard (win.rs, F169): never hold it
game:GetService("RunService"):BindToRenderStep("NAME", 9999, function() Input.MouseBehavior = Enum.MouseBehavior.Default end)
local now, came = nil, false -- what this player waits for, and is it over?
local function over(i)
	local mouse = Enum.UserInputType[if now and now.kind == "hover" then "MouseMovement" else "MouseButton1"]
	if now and (if now.kind == "key" then i.KeyCode.Name == now.key else i.UserInputType == mouse) then came = true end
end
Input.InputEnded:Connect(over) Input.InputChanged:Connect(over)
local function shown(b)
	return b == me or not (b:IsA("GuiObject") and not b.Visible or b:IsA("LayerCollector") and not b.Enabled) and shown(b.Parent)
end
local function button(what) -- by its path, or by its words: those alone, else among others
	local at, like, words = me, nil, string.lower(what.words or "")
	for name in string.gmatch(what.path or "", "[^.]+") do at = at and at:FindFirstChild(name) end
	if what.path then return at and at:IsA("GuiObject") and shown(at) and at end
	for _, t in me.PlayerGui:GetDescendants() do
		local text = (t:IsA("TextButton") or t:IsA("TextLabel")) and string.lower(t.Text) or ""
		local b = if t:IsA("GuiButton") then t else t:FindFirstAncestorWhichIsA("GuiButton")
		if b and text == words and shown(b) then return b end
		like = like or b and string.find(text, words, 1, true) and shown(b) and b
	end
	return like
end
local function wait(seconds, f)
	local began = os.clock()
	while not f() and os.clock() - began < seconds do task.wait() end
	return f()
end
script.Parent:WaitForChild("NAMEhand").OnClientInvoke = function(step, what)
	if step == "came" then return wait(now.hold + 5, function() return came end) end
	local x, y, view = 0, 0, nil
	wait(20, function() view = workspace.CurrentCamera.ViewportSize return view.X > 100 and view.Y > 100 end) -- 1 x 1 for 2 to 7 s (F257)
	now, came = what, false
	if what.kind == "picture" then
		game:GetService("CaptureService"):TakeScreenshotCaptureAsync(function() came = true end, { UICaptureMode = Enum.UICaptureMode.All })
		if not wait(10, function() return came end) then return `player {what.player}'s picture did not come` end
	elseif what.kind ~= "key" then
		local b = button(what)
		if not b then return `player {what.player} sees no button {what.path or what.words}` end
		-- AbsolutePosition counts from below the top bar, a click from the top of the window
		local at = b.AbsolutePosition + b.AbsoluteSize / 2 + game:GetService("GuiService"):GetGuiInset()
		x, y = math.floor(at.X), math.floor(at.Y)
		if x < 0 or y < 0 or x >= view.X or y >= view.Y then return `{b:GetFullName()} lies outside of player {what.player}'s screen` end
	end
	return { x, y, view.X, view.Y }
end"#;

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
        let _one = studio::turn()?;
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

    /// Does what the script in the player's copy asks for: `at` is try, x, y, width and height of the view. A picture lands in `to`.
    pub fn act(&self, part: &Part, at: &str, to: &Path) -> Result<Option<PathBuf>, String> {
        let at: Vec<i32> = at.split(' ').filter_map(|n| n.parse().ok()).collect();
        let pid = self.pids.get(&format!("Player{}", part.player));
        let (&[nth @ 1..=3, x, y, w, h], Some(pid)) = (&at[..], pid) else {
            return Err(format!("player {} says a strange place: {at:?}", part.player));
        };
        let messages = match &part.kind {
            Kind::Shot { .. } => return picture(*pid, self.since, to).map(Some),
            Kind::Key { key, hold } => win::press(win::key(key).unwrap_or(0), *hold),
            Kind::Click { hover, .. } => win::mouse(x, y, !hover),
            _ => vec![],
        };
        win::post(*pid, (w, h), nth as usize - 1, &messages)
            .map_err(|e| format!("the window of player {} takes nothing: {e}", part.player))?;
        Ok(None)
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
            let thread = first_thread(&studio::head(&path)); // none yet: its first line is still to come
            let Some(pid) = thread.and_then(win::program_of) else { continue };
            if studio.pids().contains(&pid) {
                logs.push((pid, Log::follow(&path, true)?));
            }
            seen.push(path);
        }
        for (pid, log) in &mut logs {
            for line in log.more() {
                match hello(&line) {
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
fn hello(line: &Line) -> Option<(&str, &str)> {
    let Line::Print(t) = line else { return None };
    t.split_once("|hello|").filter(|(name, _)| name.starts_with("KIT"))
}

/// The thread that wrote a log's first stamped line; it lives as long as its Studio (F16).
fn first_thread(log: &str) -> Option<u32> {
    let mut lines = log.lines().map(|l| l.split(',').collect::<Vec<_>>());
    let first = lines.find(|l| l[0].len() == 24 && l[0].ends_with('Z'))?;
    u32::from_str_radix(first.get(2)?, 16).ok()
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

/// Takes the player's new picture out of Roblox's folder as soon as it is whole.
fn picture(pid: u32, since: SystemTime, to: &Path) -> Result<PathBuf, String> {
    let whole = |f: &PathBuf| fs::read(f).is_ok_and(|png| png.ends_with(b"IEND\xAE\x42\x60\x82"));
    for _ in 0..200 {
        if let Some(file) = pictures(pid, since).into_iter().find(whole) {
            fs::copy(&file, to).map_err(|e| format!("{}: {e}", to.display()))?;
            let _ = fs::remove_file(file);
            return Ok(to.into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err("the player's picture did not come onto the disk within 10 s".into())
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
        assert!(!need("--@ shot") && !need("--@ game web"));
        assert!(need("--@ shot light") && need("--@ game size=9x9") && need("--@ game players=2"));
        let two = |more: &str| misfit(&parts(&format!("--@ game players=2\n--@ {more}")));
        for fine in ["key W 1s player=2", "click Buy", "shot player=2", "wait 1s"] {
            assert_eq!(two(fine), None, "{fine}");
        }
        for bad in "key F5,click Workspace.A,shot of=Workspace.A,type a,keep,studio a".split(',') {
            assert_eq!(two(bad).map(|(line, _)| line), Some(2), "{bad}");
            assert_eq!(misfit(&parts(&format!("--@ server\n--@ {bad}"))), None, "{bad}");
        }
        assert!(misfit(&parts("--@ game players=2 size=9x9")).is_some());
        assert_eq!(misfit(&parts("--@ shot of=Workspace.A\n--@ game players=2")), None);
    }

    /// Red when another test's server could pass for ours (F260), a stranger's log for one of our copies, or his picture for our player's.
    #[test]
    fn whose_is_it() {
        assert_eq!(hello(&Line::Print("KITab|hello|".into())), Some(("KITab", "")));
        assert_eq!(hello(&Line::Print("KITcd|hello|Player2".into())), Some(("KITcd", "Player2")));
        assert_eq!(hello(&Line::Print("a game says |hello|".into())), None);
        let log = "[FLog::Output] a law, and, more\n2026-12-23T05:44:12.317Z,0.317038,01e8,6 a";
        assert_eq!(first_thread(log), Some(0x1e8));
        assert_eq!(first_thread("a law, and, more"), None, "its first line is still to come");
        assert!(is_of("wob-1234567890", 1234));
        assert!(!is_of("wob-12345678901", 1234) && !is_of("wob-1234567890", 123));
    }

    /// Red when play.luau has changed and a part of player 2 would play for player 1.
    #[test]
    fn play_luau_plays_for_the_player_of_the_part() {
        let text = for_more(include_str!("play.luau"), 3);
        let whom =
            "(p) return Players:FindFirstChild(\"Player\" .. (if p then p.player else 3)) end";
        for line in [whom, "ask, player(p), p.n", "me = player(p) return", "wait(30, player)"] {
            assert_eq!(text.matches(line).count(), 1, "{line}");
        }
    }
}
