//! The few jobs that need a Studio with a window, on a desktop nobody sees: true light in a picture, a phone's screen, more players.
//! The hub asks `needed`, then `start` (in place of `Studio::start` and `open`), plays the job as in any other Studio, and calls `end`.
//!
//! The one idea: such a Studio takes one place in its life (F265), so it starts with the place and goes with the job. A test with more
//! players runs in copies of Studio that the link does not reach (F98). There the job travels in the place as always, and its words come
//! out of the logs of the copies. For a click, a key, a picture our script in the player's copy says where, `Players` does it from
//! outside, and the script sees it arrive.

use crate::folder::Home;
use crate::job::{Kind, Part, Target};
use crate::log::{Line, Log};
use crate::play::{quoted, starts};
use crate::studio::{self, Heard, MOST_GB, Studio};
use crate::win::{self, Message};
use std::collections::HashMap;
use std::fs;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// How many players, and the screen's size when it is not Studio's own.
fn game(parts: &[Part]) -> (u8, Option<(u32, u32)>) {
    let game = parts.iter().find_map(|p| match p.kind {
        Kind::Game { players, size, .. } => Some((players, size)),
        _ => None,
    });
    game.unwrap_or((1, None))
}

pub fn players(parts: &[Part]) -> u8 {
    game(parts).0
}

pub fn needed(parts: &[Part]) -> bool {
    game(parts) != (1, None)
        || parts.iter().any(|p| matches!(p.kind, Kind::Shot { light: true, .. }))
}

/// What a game with more players can not do: the line, and what is right.
pub fn misfit(parts: &[Part]) -> Option<(usize, &'static str)> {
    let (players, size) = game(parts);
    let wrong = |p: &Part| match &p.kind {
        Kind::Game { .. } if size.is_some() => {
            "`players=` and `size=` do not go together. Right: a job for each of them"
        }
        Kind::Keep => "a game with more players can not be held. Right: all its parts in this job",
        Kind::Type { .. } => {
            "`type` does not reach a game with more players. Right: --@ client player=2, and set the text there"
        }
        Kind::Studio { .. } => {
            "Studio's tools do not reach a game with more players. Right: server, client, key, click, shot"
        }
        Kind::Shot { of, .. } if !of.is_empty() => {
            "no `of=` with more players. Right: turn the camera in a client part, then --@ shot player=2"
        }
        Kind::Click { target: Target::Path(path), .. } if !path.starts_with("PlayerGui.") => {
            "with more players a click takes only what stands in PlayerGui"
        }
        Kind::Key { key, .. } if number(key).is_none() => {
            "this key does not reach a game with more players. Right: a letter, a digit, Space, Return, Tab, Escape, Backspace, LeftShift, LeftControl or an arrow"
        }
        _ => "",
    };
    let game = parts.iter().skip_while(|p| players > 1 && !starts(&p.kind));
    game.filter(|_| players > 1).map(|p| (p.line, wrong(p))).find(|(_, why)| !why.is_empty())
}

// ------------------------------------------------------------------------------------------------ one Studio with a window

/// Silent, with a copy of `from` open, the phone's screen set: ready for `play`.
pub fn start(home: &Home, from: &Path, parts: &[Part]) -> Result<Studio, String> {
    let (players, size) = game(parts);
    let dir = home.dir.join("open");
    let name = format!("window-{:016x}", RandomState::new().build_hasher().finish());
    let file = dir.join(name).with_extension(from.extension().unwrap_or("rbxl".as_ref()));
    fs::create_dir_all(&dir)
        .and_then(|()| fs::copy(from, &file))
        .map_err(|e| format!("{} can not be copied: {e}", from.display()))?;
    // Two players and the server took 10.2 GB at the peak (F256)
    let gb = MOST_GB + 5.0 * f64::from(players - 1);
    let launched = Studio::launch(home, Some(file.clone()), gb);
    let mut studio = launched.inspect_err(|_| drop(fs::remove_file(&file)))?.0;
    let ready = ready(&mut studio).and_then(|()| match size {
        Some((w, h)) => phone(home, &studio, w, h),
        None => Ok(()),
    });
    ready.inspect_err(|_| studio.end()).map(|()| studio)
}

/// Luau of our own in Edit. It says 42 when all went well, else what did not.
fn edit(studio: &Studio, code: &str) -> Result<(), String> {
    match studio.luau("Edit", code, Duration::from_secs(30))?.trim() {
        "42" => Ok(()),
        e => Err(e.into()),
    }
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

/// How the picture is scaled belongs to all Studios of this Windows user (`ViewportScalingMode` in the registry), the owner's too.
/// Before we change it his way is written down here, and `end` gives it back: after this job, or after the first one behind a crash.
fn borrowed(home: &Home) -> PathBuf {
    home.dir.join("scaling")
}

fn phone(home: &Home, studio: &Studio, w: u32, h: u32) -> Result<(), String> {
    const HIS: &str =
        r#"return game:GetService("StudioDeviceSimulatorService"):GetScalingModeAsync().Name"#;
    // A device first: only then the game sees touch. Without the last one the picture shrinks to fit Studio's window (F263)
    const SET: &str = r#"
local s, pick = game:GetService("StudioDeviceSimulatorService"), nil
for _, d in s:GetDeviceListAsync() do pick = pick or string.find(string.lower(d), "iphone") and d end
if not pick then return "it knows no iPhone" end
s:SetDeviceAsync(pick)
s:SetOrientationAsync(if W < H then Enum.ScreenOrientation.Portrait else Enum.ScreenOrientation.LandscapeRight)
s:SetResolutionAsync(W, H)
s:SetScalingModeAsync(Enum.DeviceSimulatorScalingMode.ActualResolution)
local began, v = os.clock(), nil
repeat task.wait() v = workspace.CurrentCamera.ViewportSize until v.X == W and v.Y == H or os.clock() - began > 10
return if v.X == W and v.Y == H then "42" else `the screen is {v.X}x{v.Y}`"#;
    let no =
        |e: String| format!("Studio's device simulator does not give a screen of {w}x{h}: {e}");
    if !borrowed(home).exists() {
        let his = studio.luau("Edit", HIS, Duration::from_secs(30)).map_err(no)?;
        fs::write(borrowed(home), his.trim()).map_err(|e| no(e.to_string()))?;
    }
    edit(studio, &format!("local W, H = {w}, {h}{SET}")).map_err(no)
}

pub fn end(home: &Home, studio: &mut Studio) {
    if let Ok(his) = fs::read_to_string(borrowed(home)) {
        let back = format!(
            r#"local s = game:GetService("StudioDeviceSimulatorService")
s:SetScalingModeAsync(Enum.DeviceSimulatorScalingMode[{}]) s:StopSimulationAsync() return 42"#,
            quoted(&his)
        );
        let _ = studio.tidy(); // no game runs any more
        if edit(studio, &back).is_ok() {
            let _ = fs::remove_file(borrowed(home));
        }
    }
    studio.end();
}

// ------------------------------------------------------------------------------------------------ more players: inside

/// play.luau plays for the first player. Here `player()` becomes the one of the part that runs, and before the first part it waits for the
/// last one to come.
/// shortcut: changes two words of play.luau on their way, until its writer takes them into the file.
pub fn for_more(inside: &str, count: u8) -> String {
    let of_the_part =
        format!("Players:FindFirstChild(\"Player\" .. (if p then p.player else {count}))");
    inside.replace("player()", "player(p)").replace("Players:GetPlayers()[1]", &of_the_part)
}

/// A click, a key or a picture as a part that the server runs itself.
pub fn hand(n: usize, part: &Part) -> String {
    let (kind, more) = match &part.kind {
        Kind::Key { key, hold } => {
            ("key", format!("key={}, hold={}", quoted(key), hold.as_secs_f64()))
        }
        Kind::Click { target, hover } => {
            let target = match target {
                Target::Words(words) => format!("words={}", quoted(words)),
                Target::Path(path) => format!("path={}", quoted(path)),
            };
            (if *hover { "hover" } else { "click" }, format!("{target}, hold=0"))
        }
        _ => ("picture", "hold=0".into()),
    };
    format!("return KIT.hand({n}, {{kind=\"{kind}\", player={}, {more}}})", part.player)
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
-- All desktops share one mouse pointer, and this copy may not have the guard of the Studio that started it (win.rs): never hold it
game:GetService("RunService"):BindToRenderStep("NAME", 9999, function() Input.MouseBehavior = Enum.MouseBehavior.Default end)
local now, came = nil, false -- what this player waits for, and is it over?
for _, event in { Input.InputEnded, Input.InputChanged } do
	event:Connect(function(i)
		local mouse = now and Enum.UserInputType[if now.kind == "hover" then "MouseMovement" else "MouseButton1"]
		if now and (if now.kind == "key" then i.KeyCode.Name == now.key else i.UserInputType == mouse) then came = true end
	end)
end
local function shown(b)
	while b ~= me do
		if b:IsA("GuiObject") and not b.Visible or b:IsA("LayerCollector") and not b.Enabled then return false end
		b = b.Parent
	end
	return true
end
local function button(what)
	local at, like = me, nil
	if what.path then
		for name in string.gmatch(what.path, "[^.]+") do at = at and at:FindFirstChild(name) end
		return at and at:IsA("GuiObject") and shown(at) and at
	end
	local words = string.lower(what.words)
	for _, t in me.PlayerGui:GetDescendants() do
		local text = (t:IsA("TextButton") or t:IsA("TextLabel")) and string.lower(t.Text)
		local b = text and string.find(text, words, 1, true) and (if t:IsA("GuiButton") then t else t:FindFirstAncestorWhichIsA("GuiButton"))
		if b and shown(b) then
			if text == words then return b end
			like = like or b
		end
	end
	return like
end
script.Parent:WaitForChild("NAMEhand").OnClientInvoke = function(step, what)
	local began = os.clock()
	if step == "came" then
		while not came and os.clock() - began < now.hold + 5 do task.wait() end
		return came
	end
	local view
	repeat -- 1 x 1 in the first 2 to 7 s (F257)
		task.wait()
		view = workspace.CurrentCamera.ViewportSize
	until view.X > 100 and view.Y > 100 or os.clock() - began > 20
	now, came = what, what.kind == "picture"
	local x, y = 0, 0
	if came then
		local done
		game:GetService("CaptureService"):TakeScreenshotCaptureAsync(function(c) done = c end, { UICaptureMode = Enum.UICaptureMode.All })
		while not done and os.clock() - began < 25 do task.wait() end
		if not done then return `player {what.player}'s picture did not come` end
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

// ------------------------------------------------------------------------------------------------ more players: outside

/// The copies of Studio in which the players of one test play, by the player's name.
pub struct Players {
    pids: HashMap<String, u32>,
    since: SystemTime,
}

impl Players {
    /// The scripts are planted. Starts the game and comes back when the server and every player have said the word of this try; from then on
    /// `studio` hears all of their logs. All tests of a PC go through one file, `server.rbxl` (F99), and two that start within seconds load
    /// each other's place (F260): so until then we hold the lock that all starts of kit share.
    pub fn start(studio: &mut Studio, name: &str, count: u8) -> Result<Players, String> {
        let _one = studio::turn()?;
        // The players' copies start in one second (158 of 203 tests), 7 to 15 s behind us. A login that grows 14 minutes old in between is
        // renewed by both, and the PC is signed out (F20). Older is fine: then the server's copy renews it alone.
        while login_age().is_some_and(|s| (780.0..846.0).contains(&s)) {
            std::thread::sleep(Duration::from_secs(1));
        }
        put_aside()?;
        let since = SystemTime::now();
        let pids = come(studio, name, count, since);
        give_back();
        Ok(Players { pids: pids?, since })
    }

    /// Does what the script in the player's copy asks for: `at` is try, x, y, width and height of the view. A picture lands in `to`.
    pub fn act(&self, part: &Part, at: &str, to: &Path) -> Result<Option<PathBuf>, String> {
        let at: Vec<i32> = at.split(' ').filter_map(|n| n.parse().ok()).collect();
        let (&[nth, x, y, w, h], Some(pid)) =
            (&at[..], self.pids.get(&format!("Player{}", part.player)))
        else {
            return Err(format!("player {} says a strange place: {at:?}", part.player));
        };
        let messages = match &part.kind {
            Kind::Shot { .. } => return picture(*pid, self.since, to).map(Some),
            Kind::Key { key, hold } => press(number(key).unwrap_or(0), *hold).to_vec(),
            Kind::Click { hover: true, .. } => mouse(x, y)[..1].to_vec(),
            _ => mouse(x, y).to_vec(),
        };
        win::post(*pid, (w, h), nth as usize - 1, &messages)
            .map_err(|e| format!("the window of player {} takes nothing: {e}", part.player))?;
        Ok(None)
    }
}

impl Drop for Players {
    /// What the game itself has photographed stays behind otherwise, too.
    fn drop(&mut self) {
        for file in self.pids.values().flat_map(|pid| pictures(*pid, self.since)) {
            let _ = fs::remove_file(file);
        }
    }
}

/// Waits for the server and all players: a new log is ours when its program is one of ours.
fn come(
    studio: &mut Studio,
    name: &str,
    count: u8,
    since: SystemTime,
) -> Result<HashMap<String, u32>, String> {
    // shortcut: the link ends what it has started after 15 minutes (F275), this test too; when a job needs longer, a plugin has to start it
    let code = format!(
        r#"task.spawn(function()
	local good, e = pcall(function() game:GetService("StudioTestService"):ExecuteMultiplayerTestAsync({count}, {{}}) end)
	print("{name}|over|" .. (if good then "it is over already" else tostring(e)))
end) return 42"#
    );
    edit(studio, &code)?;
    let mb = studio.file().and_then(|f| f.metadata().ok()).map_or(0, |m| m.len() >> 20);
    let end = Instant::now() + Duration::from_secs(60 + mb);
    let over = format!("{name}|over|");
    let (mut seen, mut logs, mut lines) = (vec![], vec![], vec![]);
    let (mut server, mut pids) = (false, HashMap::new());
    while !server || pids.len() < count.into() {
        for path in studio::logs_since(since).filter(|p| !seen.contains(p)).collect::<Vec<_>>() {
            // No thread yet: its first line is still to come
            let Some(pid) = first_thread(&studio::head(&path)).and_then(win::program_of) else {
                continue;
            };
            if studio.pids().contains(&pid) {
                logs.push((pid, Log::follow(&path, true)?));
            }
            seen.push(path);
        }
        for (pid, log) in &mut logs {
            for line in log.more() {
                match hello(&line) {
                    Some((whose, _)) if whose != name => {
                        return Err("the players have loaded the place of another test".into());
                    }
                    Some((_, "")) => server = true,
                    Some((_, player)) => drop(pids.insert(player.to_string(), *pid)),
                    None => lines.push(line),
                }
            }
        }
        let refused = |h: Heard| match h {
            Heard::Log(Line::Print(t)) => t.strip_prefix(&over).map(String::from),
            _ => None,
        };
        if let Some(why) = studio.wait(Duration::from_millis(50), None, refused)? {
            return Err(format!("Studio does not play with {count} players: {why}"));
        }
        if Instant::now() > end {
            let here = if server { "" } else { ", and the server has not loaded our place" };
            return Err(format!("only {} of {count} players came in time{here}", pids.len()));
        }
    }
    studio.hears(logs.into_iter().map(|(_, log)| log).collect(), lines);
    Ok(pids)
}

/// What our scripts say first: whose try it is, and which player, nobody on the server.
fn hello(line: &Line) -> Option<(&str, &str)> {
    let Line::Print(t) = line else { return None };
    t.split_once("|hello|").filter(|(name, _)| name.starts_with("KIT"))
}

/// The thread that wrote a log's first stamped line; it lives as long as its Studio (F16).
fn first_thread(log: &str) -> Option<u32> {
    log.lines().find_map(|l| {
        let mut field = l.split(',');
        field.next().filter(|day| day.len() == 24 && day.ends_with('Z'))?;
        u32::from_str_radix(field.nth(1)?, 16).ok()
    })
}

/// Seconds since a Studio of this PC has renewed the login that all of them share.
fn login_age() -> Option<f64> {
    let now = SystemTime::now();
    let age = |path: PathBuf| {
        let file = fs::File::open(&path).ok()?.metadata().ok()?; // the folder's own list is late (F17)
        let quiet = now.duration_since(file.modified().ok()?).unwrap_or_default();
        let log = (quiet.as_secs() < 900).then(|| fs::read(&path).ok())??;
        let born = now.duration_since(file.created().ok()?).ok()?.as_secs_f64();
        Some(born - last_renewal(&String::from_utf8_lossy(&log))?)
    };
    let day = Duration::from_secs(24 * 3600);
    studio::logs_since(now - day).filter_map(age).min_by(f64::total_cmp)
}

/// So many seconds after the log's birth.
fn last_renewal(log: &str) -> Option<f64> {
    let line = log.lines().rfind(|l| l.contains("Retrieved new access token"))?;
    line.split(',').nth(1)?.parse().ok()
}

/// The owner's own `server.rbxl`, from his last test, and where it lies while we need the name (F99).
fn server_file() -> (PathBuf, PathBuf) {
    let file = studio::local().join("Roblox").join("server.rbxl");
    (file.clone(), file.with_extension("rbxl.kit"))
}

/// Somebody who does not know our lock starts a test, too: his file is young, and his Studio reads it within seconds.
fn put_aside() -> Result<(), String> {
    give_back(); // what a killed run has left
    let (file, aside) = server_file();
    let age = || file.metadata().ok()?.modified().ok()?.elapsed().ok();
    while age().is_some_and(|age| age < Duration::from_secs(20)) {
        std::thread::sleep(Duration::from_millis(200));
    }
    if file.exists() {
        fs::rename(&file, &aside)
            .map_err(|e| format!("another test with players holds {}: {e}", file.display()))?;
    }
    Ok(())
}

fn give_back() {
    let (file, aside) = server_file();
    let end = Instant::now() + Duration::from_secs(5);
    while aside.exists() && fs::rename(&aside, &file).is_err() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50)); // a server still reads it
    }
}

/// Takes the player's new picture out of Roblox's folder as soon as it is whole.
fn picture(pid: u32, since: SystemTime, to: &Path) -> Result<PathBuf, String> {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        for file in pictures(pid, since) {
            let png = fs::read(&file).unwrap_or_default();
            if png.ends_with(b"IEND\xAE\x42\x60\x82") {
                fs::write(to, png).map_err(|e| format!("{}: {e}", to.display()))?;
                let _ = fs::remove_file(file);
                return Ok(to.into());
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err("the player's picture has not come onto the disk".into())
}

/// The pictures of one of our copies. An older one is of a program that had the number before: not ours to touch.
fn pictures(pid: u32, since: SystemTime) -> Vec<PathBuf> {
    let dir = studio::local().join("Roblox").join("tmp-capture-storage");
    let files = fs::read_dir(dir).into_iter().flatten().flatten();
    let young = |f: &fs::DirEntry| f.metadata().and_then(|m| m.created()).is_ok_and(|t| t >= since);
    files
        .filter(|f| is_of(&f.file_name().to_string_lossy(), pid) && young(f))
        .map(|f| f.path())
        .collect()
}

/// `wob-<process><6 digits>` (F258): 1234 is not the beginning of 12345.
fn is_of(file: &str, pid: u32) -> bool {
    let rest = file.strip_prefix(&format!("wob-{pid}"));
    rest.is_some_and(|r| r.len() == 6 && r.bytes().all(|b| b.is_ascii_digit()))
}

/// A key's number in Windows, from its name in `Enum.KeyCode`.
fn number(key: &str) -> Option<usize> {
    const DIGITS: [&str; 10] =
        ["Zero", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine"];
    Some(match key {
        "Backspace" => 8,
        "Tab" => 9,
        "Return" => 13,
        "LeftShift" => 16,
        "LeftControl" => 17,
        "Escape" => 27,
        "Space" => 32,
        "Left" => 37,
        "Up" => 38,
        "Right" => 39,
        "Down" => 40,
        _ => match key.as_bytes() {
            [c @ b'A'..=b'Z'] => (*c).into(),
            _ => 48 + DIGITS.iter().position(|d| *d == key)?,
        },
    })
}

const SHORT: Duration = Duration::from_millis(50);

/// WM_KEYDOWN and WM_KEYUP: the key's number, and in one word how often, where it sits, is it an arrow, was it down, does it go up.
fn press(key: usize, hold: Duration) -> [Message; 2] {
    let arrow = usize::from((37..=40).contains(&key)) << 24;
    let down = 1 | win::scan_code(key) << 16 | arrow;
    [(0x100, key, down as isize, hold), (0x101, key, (down | 0xC000_0000) as isize, SHORT)]
}

/// WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP at a point of the view.
fn mouse(x: i32, y: i32) -> [Message; 3] {
    let at = (y << 16 | x) as isize;
    [(0x200, 0, at, SHORT), (0x201, 1, at, SHORT), (0x202, 0, at, SHORT)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(text: &str) -> Vec<Part> {
        crate::job::read(text).unwrap().remove(0).parts
    }

    /// Red when a job that needs a window gets a Studio without one, or when a part that can not work with more players starts four Studios.
    #[test]
    fn which_jobs_need_a_window_and_which_can_not_work() {
        for (text, window) in [
            ("--@ shot", false),
            ("--@ game web", false),
            ("--@ shot light", true),
            ("--@ game size=844x390", true),
            ("--@ game players=2", true),
        ] {
            assert_eq!(needed(&parts(text)), window, "{text}");
        }
        let two = |more: &str| misfit(&parts(&format!("--@ game players=2\n{more}")));
        for fine in ["--@ key W 1s player=2", "--@ click Buy", "--@ shot player=2", "--@ wait 1s"] {
            assert_eq!(two(fine), None, "{fine}");
        }
        for bad in [
            "--@ key F5",
            "--@ click Workspace.Door",
            "--@ shot of=Workspace.Door",
            "--@ type hello",
            "--@ keep",
            "--@ studio screen_capture",
        ] {
            assert_eq!(two(bad).map(|(line, _)| line), Some(2), "{bad}");
            assert_eq!(misfit(&parts(&format!("--@ server\n--{bad}"))), None);
        }
        assert!(misfit(&parts("--@ game players=2 size=844x390")).is_some());
        let before = "--@ shot of=Workspace.Door\n--@ game players=2";
        assert_eq!(misfit(&parts(before)), None, "a picture of Edit is one of a single Studio");
    }

    /// Red when another test's server could pass for ours (F260), or when a log is given to the wrong copy.
    #[test]
    fn whose_log_is_it() {
        let say = |t: &str| Line::Print(t.into());
        assert_eq!(hello(&say("KITab|hello|")), Some(("KITab", "")));
        assert_eq!(hello(&say("KITcd|hello|Player2")), Some(("KITcd", "Player2")));
        assert_eq!(hello(&say("a game says |hello|")), None);
        assert_eq!(hello(&Line::Error("KITab|hello|".into())), None);
        let log = "[FLog::Output] a law, and, commas\n\nCommand line:\nC:\\x.exe -port 1\n\n\
            2026-12-23T05:44:12.317Z,0.317038,01e8,6 [FLog::Output] a\n\
            2026-12-23T05:44:13.317Z,1.317038,ffff,6 [AuthToken] Retrieved new access token\n\
            2026-12-23T05:58:13.317Z,841.5,ffff,6 [AuthToken] Retrieved new access token\n";
        assert_eq!(first_thread(log), Some(0x1e8));
        assert_eq!(first_thread("Command line:\nC:\\x.exe"), None, "its first line is to come");
        assert_eq!(last_renewal(log), Some(841.5));
        assert_eq!(last_renewal("nothing"), None);
    }

    /// Red when we could take or delete a picture of somebody else's Studio.
    #[test]
    fn whose_picture_is_it() {
        assert!(is_of("wob-1234567890", 1234));
        for (file, pid) in
            [("wob-12345678901", 1234), ("wob-1234567890", 123), ("wob-1234.png", 1234)]
        {
            assert!(!is_of(file, pid), "{file} {pid}");
        }
    }

    /// The numbers that worked in lab/two (F257). Red when one bit moves.
    #[test]
    fn a_key_and_a_click_as_window_messages() {
        let long = Duration::from_secs(1);
        assert_eq!(number("Seven"), Some(0x37));
        assert_eq!(number("W"), Some(0x57));
        let [down, up] =
            press(0x57, long).map(|(message, key, l, wait)| (message, key, l as u32, wait));
        let scan = if cfg!(windows) { 0x11_0000 } else { 0 };
        assert_eq!(down, (0x100, 0x57, scan | 1, long));
        assert_eq!(up, (0x101, 0x57, scan | 0xC000_0001, SHORT));
        assert_eq!(press(38, long)[0].2 >> 24, 1, "an arrow is not a key of the number pad");
        assert_eq!(mouse(55, 77).map(|m| (m.0, m.1)), [(0x200, 0), (0x201, 1), (0x202, 0)]);
        assert!(mouse(55, 77).iter().all(|m| m.2 == 0x4D_0037));
    }

    /// Red when play.luau has changed and a part of player 2 would play for player 1.
    #[test]
    fn play_luau_plays_for_the_player_of_the_part() {
        let text = for_more(include_str!("play.luau"), 3);
        let has = |line: &str| assert_eq!(text.matches(line).count(), 1, "{line}");
        has(
            "local function player(p) return Players:FindFirstChild(\"Player\" .. (if p then p.player else 3)) end",
        );
        has("ask.InvokeClient, ask, player(p), p.n");
        has("local me = player(p) return me");
        has("wait(30, player)");
        assert!(!text.contains("player()"));
    }
}

/// With a real Studio, at night: `python -I -X utf8 lab/two/window.py`.
#[cfg(test)]
mod real {
    use super::*;
    use crate::answer::{Answer, Shown, Verdict, text};
    use crate::folder::Folder;
    use crate::play::End;
    use serde_json::json;

    const SCENE: &str = r#"--@ edit
local g = Instance.new("ScreenGui") g.Name = "Shop" g.Parent = game:GetService("StarterGui")
local b = Instance.new("TextButton") b.Name = "Buy" b.Text = "Buy" b.Size = UDim2.fromOffset(160, 60) b.Position = UDim2.new(1, -180, 1, -90) b.Parent = g
local s = Instance.new("LocalScript") s.Source = "local b = script.Parent.Buy local n = 0 b.Activated:Connect(function() n += 1 b.Text = 'Bought ' .. n end) b.MouseEnter:Connect(function() b.Name = 'Hot' end)" s.Parent = g
local L = game:GetService("Lighting") L.ClockTime = 0
local bloom = Instance.new("BloomEffect") bloom.Intensity = 1 bloom.Size = 56 bloom.Threshold = .8 bloom.Parent = L
local n = Instance.new("Part") n.Shape = Enum.PartType.Ball n.Anchored = true n.Size = Vector3.one * 4 n.Material = Enum.Material.Neon n.Color = Color3.fromRGB(255, 60, 60) n.Position = Vector3.new(0, 220, -6) n.Parent = workspace
"#;

    fn play(name: &str, job: &str, first: impl Fn(&Studio, &Folder)) -> (Answer, Folder) {
        let home = Home::open().unwrap();
        let place = PathBuf::from(std::env::var_os("KIT_PLACE").unwrap());
        let folder = Folder { dir: home.dir.join("jobs").join(name), n: 1 };
        let _ = fs::remove_dir_all(&folder.dir);
        fs::create_dir_all(&folder.dir).unwrap();
        let words = format!("{SCENE}{job}");
        fs::write(folder.path("job.luau"), &words).unwrap();
        let parts = crate::job::read(&words).unwrap().remove(0).parts;
        let began = Instant::now();
        let mut studio = start(&home, &place, &parts).unwrap();
        println!("{name}: ready after {:.1} s", began.elapsed().as_secs_f64());
        first(&studio, &folder);
        folder.begin().unwrap();
        let answer = match studio.play(&folder, &parts) {
            End::Done { answer, .. } => answer,
            End::Dead(why) => panic!("DEAD {why}"),
        };
        println!("over after {:.1} s, {:.1} core-s", began.elapsed().as_secs_f64(), studio.cpu());
        assert!(studio.close().is_err());
        end(&home, &mut studio);
        assert!(studio.pids().is_empty() && !borrowed(&home).exists());
        assert_eq!(fs::read_dir(home.dir.join("open")).unwrap().count(), 0, "a copy is left");
        let file = folder.path("answer.json");
        println!(
            "{}",
            text(&[Shown { n: 1, title: name.into(), answer: answer.clone(), file }], "")
        );
        assert_eq!(answer.verdict, Verdict::Ok, "{}", answer.why);
        (answer, folder)
    }

    #[test]
    #[ignore = "starts a real Studio with a window"]
    fn a_phone_with_true_light() {
        let job = r#"--@ game size=844x390
--@ client
local v = workspace.CurrentCamera.ViewportSize
return `{v.X}x{v.Y} {game:GetService("UserInputService").TouchEnabled}`
--@ studio user_mouse_input {"datamodel_type": "Client", "actions": [{"action": "moveTo", "instance_path": "LocalPlayer.PlayerGui.Shop.Buy"}, {"action": "mouseButtonClick", "mouse_button": "left"}]}
--@ client until game.Players.LocalPlayer.PlayerGui.Shop:FindFirstChildOfClass("TextButton").Text == "Bought 1"
"#;
        let light = |studio: &Studio, folder: &Folder| {
            let from = json!({"datamodel_type": "Edit", "capture_id": "light",
                "camera_position": [0, 220, 14], "look_at_position": [0, 220, -6]});
            let v = studio.tool("screen_capture", from).unwrap();
            let picture = v["content"].as_array().unwrap().iter().find_map(|c| c["data"].as_str());
            fs::write(folder.path("light.b64"), picture.unwrap()).unwrap();
        };
        let (answer, _) = play("phone", job, light);
        assert!(answer.parts.iter().any(|p| p.value.as_deref() == Some("844x390 true")));
    }

    #[test]
    #[ignore = "starts four real Studios with a window"]
    fn two_players() {
        let job = r#"--@ game players=2
--@ server
return #game.Players:GetPlayers()
--@ client player=2
return game.Players.LocalPlayer.Name
--@ click "Buy" player=2
--@ client player=2 until game.Players.LocalPlayer.PlayerGui.Shop:FindFirstChildOfClass("TextButton").Text == "Bought 1"
--@ client
return game.Players.LocalPlayer.PlayerGui.Shop:FindFirstChildOfClass("TextButton").Text
--@ hover "Buy"
--@ client until game.Players.LocalPlayer.PlayerGui.Shop:FindFirstChild("Hot")
--@ client
return game.Players.LocalPlayer.Character:GetPivot().Position
--@ key W 1s
--@ client
assert((game.Players.LocalPlayer.Character:GetPivot().Position - R[9]).Magnitude > 8, "it stands still")
--@ shot
--@ shot player=2
--@ server
for _, p in game.Players:GetPlayers() do p.CameraMode = Enum.CameraMode.LockFirstPerson end
--@ wait 3s
"#;
        let (answer, folder) = play("players", job, |_, _| {});
        let said = |n: usize| answer.parts.iter().find(|p| p.n == n).unwrap().value.as_deref();
        assert_eq!((said(3), said(4), said(7)), (Some("2"), Some("Player2"), Some("Buy")));
        let [one, two] = [13, 14].map(|n| fs::read(folder.path(&format!("shot{n}.png"))).unwrap());
        assert_ne!(one, two);
    }
}
