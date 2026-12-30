//! The few jobs that need a Studio with a window, on a desktop nobody sees: a phone's screen, more players. It takes one place in its life
//! (F265), so it goes with the job, or with the last one that wants the same place. More players run in copies of Studio that the link does not
//! reach (F98): the job travels in the place, its words come out of the logs of the copies, and a player's picture out of a folder of Roblox.

use crate::folder::{Folder, Home, at};
use crate::job::{Kind, Part};
use crate::link::{self, SILENT};
use crate::log::{Line, Log, SIGNED_IN, SIGNED_OUT, is_head};
use crate::play::{as_player, session};
use crate::studio::{self, Heard, MOST_GB, Studio};
use crate::win::{self, Program};
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant, SystemTime};

/// How many players, and the screen's size when it is not Studio's own.
pub fn game<'a>(parts: impl IntoIterator<Item = &'a Part>) -> (u8, Option<(u32, u32)>) {
    let game = parts.into_iter().find_map(|p| match p.kind {
        Kind::Game { players, size, .. } => Some((players, size)),
        _ => None,
    });
    game.unwrap_or((1, None))
}

/// Its players and those it lets in later by itself, `StudioTestService:AddPlayers(1)`: each is one Studio more (F399).
/// shortcut: a call counts as often as it is written, so one in a loop counts once; count the living Studios when a job does that.
pub fn most(parts: &[Part]) -> u8 {
    let calls = parts.iter().flat_map(|p| p.code.split("AddPlayers(").skip(1));
    let many = |rest: &str| rest.split(')').next().and_then(|n| n.trim().parse().ok()).unwrap_or(1);
    match game(parts).0 {
        few @ (0 | 1) => few,
        first => calls.map(many).fold(first, u8::saturating_add),
    }
}

pub fn needed(parts: &[Part]) -> bool {
    matches!(game(parts), (2.., _) | (_, Some(_)))
}

pub fn direct(parts: &[Part], tries: usize, after: Option<u32>) -> bool {
    use Kind::*;
    let allowed = |p: &Part| match p.kind {
        Game { players: 2.., size: None, web: false } | NoErrors | Shot { .. } => true,
        Game { .. } => false,
        _ => crate::job::starts(&p.kind),
    };
    let first = tries == 0 && after.is_none() && game(parts).0 > 1;
    first && parts.iter().all(allowed) && crate::play::steps(parts, false).0.is_empty()
}

pub const SPELLING: &str = "check spelling in Edit";
pub const OLD_LOGIN: &str =
    "a slow start: the login needs renewing before the players start, so Edit starts alone first";

pub struct Server<'a> {
    args: &'a [&'a str],
    from: &'a Path,
    file: &'a Path,
}

impl<'a> Server<'a> {
    pub fn place(self, old: impl Fn() -> bool) -> Result<&'a [&'a str], String> {
        wait_for_login(true, old)?;
        fs::rename(self.from, self.file).map_err(at(self.file))?;
        Ok(self.args)
    }
}

pub fn server(home: &Home, from: &Path, parts: &[Part], job: &Folder) -> Result<Studio, String> {
    let (count, path) = (game(parts).0, job.path("server.rbxl"));
    let name = crate::play::plant(parts, from, &path)?;
    let extra = studio::MORE_GB * crate::line::bigger(from.metadata().map_err(at(from))?.len());
    let gb = MOST_GB + 5.0 * f64::from(most(parts) - 1) + extra;
    let (parent, play) = (session(), session());
    let words = format!(
        "-placeVersion 0 -creatorId 0 -task StartServer -localProjectFile server.rbxl \
        -placeId 0 -universeId 0 -studiotestservicemode -port 0 -creatorType 0 -numTestServerPlayersUponStartup {count} \
        -parentSessionGuid {parent} -baseUrl https://www.roblox.com -playTestSessionGuid {play}"
    );
    let args = words.split_whitespace().collect::<Vec<_>>();
    locked(true, |file, since| {
        let server = Server { args: &args, from: &path, file };
        let mut studio = Studio::launch(home, true, gb, Some(server))?;
        let players = come(&mut studio, &name, count, since).inspect_err(|_| studio.end())?;
        studio.server = Some((name, players));
        Ok(studio)
    })
}

/// Silent, a copy of `from` open, the phone's screen set: ready for `play`.
/// `needs`: GB that such jobs have held before.
pub fn start(home: &Home, from: &Path, parts: &[Part], needs: f64) -> Result<Studio, String> {
    let gb = gives(from, parts, needs)?;
    let mut studio = Studio::launch(home, true, gb, None)?;
    std::thread::sleep(Duration::from_millis(300)); // it refuses right after our questions, and each refusal brings the next one (F294)
    let ready = studio.open(from).and_then(|()| silent(&mut studio));
    let ready = ready.and_then(|()| screen(&mut studio, parts));
    ready.inspect_err(|_| studio.end()).map(|()| studio)
}

fn gives(from: &Path, parts: &[Part], needs: f64) -> Result<f64, String> {
    let extra = studio::MORE_GB * crate::line::bigger(from.metadata().map_err(at(from))?.len());
    Ok(limit(most(parts), needs, extra))
}

/// GB for a Studio with a window, without the `extra` for a big place that `open` adds.
fn limit(players: u8, needs: f64, extra: f64) -> f64 {
    // Four Studios for two players: an empty map took 10.2 (F256), Cars's was refused more at 13 and crashed (F398)
    let usual = MOST_GB + if players > 1 { 5.0 * f64::from(players) } else { 0.0 };
    // Windows promises 1.5 more than is held (F397), and a job may ask for more than those before: 3 (a guess). A map that holds 5.9 died at 8 (F404)
    usual.max(needs + 4.5 - extra)
}

/// The same place once more, as it was, on the screen of these parts. An error: it is not as it was, and another it does not take (F265).
pub fn again(studio: &mut Studio, from: &Path, parts: &[Part], needs: f64) -> Result<(), String> {
    studio.usual = studio.usual.max(gives(from, parts, needs)?); // this job may need more than the one before
    studio.open(from)?;
    screen(studio, parts)
}

fn screen(studio: &mut Studio, parts: &[Part]) -> Result<(), String> {
    game(parts).1.map_or(Ok(()), |(w, h)| phone(studio, w, h))
}

/// Windows' mixer knows it a moment after its place is open, and no game runs before.
fn silent(studio: &mut Studio) -> Result<(), String> {
    for _ in 0..600 {
        if win::silence(studio.program.pid) {
            return Ok(());
        }
        studio.wait(Duration::from_millis(100), None, |_| None::<()>)?; // hears of its end
    }
    Err("the Studio with a window can not be switched silent".into())
}

/// Gone with this Studio. Studio draws a phone in its real inches on this PC's screen and rounds, 844 x 390 became 843 x 388.
/// Only at the density of the screen itself a point stays a point, in the game and in the picture (F263). Nothing names that density, so it is
/// looked for once: 110 first, as on the PC where this was made.
fn phone(studio: &mut Studio, w: u32, h: u32) -> Result<(), String> {
    static DENSITY: AtomicU32 = AtomicU32::new(0);
    // Without a device the game sees no touch. The window follows each order a moment later, on a full PC a second later (F322)
    const SET: &str = r#"
local s, pick = game:GetService("StudioDeviceSimulatorService"), nil
local function becomes(w, h, patience)
    local began, right = os.clock(), nil
    repeat task.wait() right = workspace.CurrentCamera.ViewportSize == Vector2.new(w, h) until right or os.clock() - began > patience
    return right
end
for _, d in s:GetDeviceListAsync() do pick = pick or string.find(string.lower(d), "iphone") and d end
local render = settings().Rendering
local level = render.EditQualityLevel
s:SetDeviceAsync(pick or error("it knows no iPhone", 0))
if DENSITY == 0 then
    s:SetOrientationAsync(Enum.ScreenOrientation.LandscapeRight)
    s:SetResolutionAsync(499, 491) -- two primes: exact at the right density only
    for i = 71, 400 do
        DENSITY = if i == 71 then 110 else i
        s:SetPixelDensityAsync(DENSITY)
        if becomes(499, 491, if i == 71 then 5 else 0.2) then break end
    end
end
s:SetPixelDensityAsync(DENSITY)
s:SetOrientationAsync(if W < H then Enum.ScreenOrientation.Portrait else Enum.ScreenOrientation.LandscapeRight)
s:SetResolutionAsync(math.max(W, H), math.min(W, H)) -- as it lies on its side, also when it stands upright
local fits = becomes(W, H, 10)
-- Should Roblox take our switch away (studio.rs), this Studio ends here, before it writes the phone's weak picture into the owner's settings
if render.EditQualityLevel ~= level then error("it changes the picture settings of every Studio on this PC (F342): kit needs a new switch", 0) end
return if fits then `42 {DENSITY}` else `the screen is {workspace.CurrentCamera.ViewportSize}`"#;
    // How it is held Studio writes down at once, for all Studios of this user, and reads only at its start (F314)
    let (key, held) = (r"Software\Roblox\RobloxStudio", "rbxEmulationDeviceOrientationMode");
    let done = win::keeps(key, held, || {
        let known = DENSITY.load(Ordering::Relaxed);
        let code = format!("local W, H, DENSITY = {w}, {h}, {known}{SET}");
        let args = json!({"datamodel_type": "Edit", "code": code, "timeout": 900});
        // On another screen the search takes a minute and burns nothing, and `Studio::luau` calls that hung
        let limit = Duration::from_secs(if known == 0 { 120 } else { 30 });
        let mut trip = studio.send("execute_luau", args)?;
        let answer = |heard| if let Heard::Link(said) = heard { Some(said) } else { None };
        let said = link::text(&studio.wait(limit, Some(&mut trip), answer)?.ok_or(SILENT)?);
        let density = said.trim().strip_prefix("42 ").and_then(|density| density.parse().ok());
        DENSITY.store(density.ok_or(said)?, Ordering::Relaxed);
        Ok(())
    });
    done.map_err(|e: String| {
        format!("Studio's device simulator does not give a screen of {w}x{h}: {e}")
    })
}

/// What the player's own script does for a part. With more players he takes the picture, too.
pub fn code(part: &Part, players: u8) -> Option<String> {
    const SHOT: &str = r#"local done = false game:GetService("CaptureService"):TakeScreenshotCaptureAsync(function() done = true end, { UICaptureMode = Enum.UICaptureMode.All }) while not done do task.wait() end return """#;
    let shot = players > 1 && matches!(part.kind, Kind::Shot { .. });
    as_player(part).or(shot.then(|| SHOT.into()))
}

/// The first words of our script on each side, in one line. `name` is the word of this try: a server that says another one has loaded
/// somebody else's place. A player says his name once he has a picture: it is 1 x 1 for 2 to 7 s (F257). All desktops share one mouse
/// pointer, and Studio may start his copy without our guard (win.rs, F169), so his game never holds it.
pub fn hello(side: &str, name: &str) -> String {
    const PLAYER: &str = r#"game:GetService("RunService"):BindToRenderStep("NAME", 9999, function() game:GetService("UserInputService").MouseBehavior = Enum.MouseBehavior.Default end) repeat task.wait() until workspace.CurrentCamera and workspace.CurrentCamera.ViewportSize.X > 100 print("NAME|hello|" .. game:GetService("Players").LocalPlayer.Name) "#;
    (if side == "Server" { "print(\"NAME|hello|\") " } else { PLAYER }).replace("NAME", name)
}

/// By the player's name; the server's has none.
type Pids = HashMap<String, u32>;
pub struct Players {
    pids: Pids,
    since: SystemTime,
    /// When the part that plays began: a picture the game took before is not the one we asked for.
    pub part: SystemTime,
    /// The Studio that asked for the test.
    asked: Option<Arc<Program>>,
}

impl Players {
    /// The scripts are planted. Starts the game and comes back when the server and every player have said the word of this try; from then on
    /// `studio` hears all of their logs. All tests of a PC go through one file, `server.rbxl` (F99), and two that start within seconds load
    /// each other's place (F260): so until then we hold the lock that all starts of kit share.
    pub fn start(studio: &mut Studio, name: &str, count: u8) -> Result<Players, String> {
        locked(false, |_, since| {
            if all_at_once(studio::TOOK.load(Ordering::Relaxed), renewed) {
                // The next try has a new Studio: it starts alone, and renews the login
                return Err(format!(
                    "{}the PC is very full, and the login has to be renewed before several Studios start at once: a new one does that first",
                    studio::SLOW
                ));
            }
            studio.program.holds(studio.most, false).map_err(|e| e.to_string())?;
            come(studio, name, count, since)
        })
    }

    /// The picture that a player has just taken, as a file of ours; gives the line for the answer. `raw`: where it is safe until then, as any
    /// game that starts on this PC empties Studio's folder for them (F313). A lost one is Studio's fault: the hub plays the job again.
    pub fn picture(&self, player: u8, raw: &Path, wide: f64, to: &Path) -> Result<String, String> {
        let pid = self.pids.get(&format!("Player{player}")).ok_or("nobody has this name")?;
        let whole = |f: &PathBuf| fs::read(f).is_ok_and(|b| b.ends_with(b"IEND\xAE\x42\x60\x82"));
        for _ in 0..1000 {
            let file = pictures(*pid, self.part).into_iter().find(whole);
            // A copy when kit's folder is on another drive; `drop` takes the first one away
            if file.is_some_and(|f| {
                fs::rename(&f, raw).or_else(|_| fs::copy(&f, raw).map(drop)).is_ok()
            }) {
                let made = win::picture(raw, None, wide, 0.0, to);
                let _ = fs::remove_file(raw);
                return made.map(|(wide, high, _)| format!("{wide} x {high}"));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err(format!(
            "{SILENT}: the picture of player {player} did not come onto the disk within 10 s"
        ))
    }
}

/// Takes the pictures away, also those the game itself has made.
impl Drop for Players {
    fn drop(&mut self) {
        self.asked.iter().for_each(|s| s.rests(false));
        for file in self.pids.values().flat_map(|pid| pictures(*pid, self.since)) {
            let _ = fs::remove_file(file);
        }
    }
}

fn locked<T>(
    direct: bool,
    run: impl FnOnce(&Path, SystemTime) -> Result<T, String>,
) -> Result<T, String> {
    let file = studio::local().join("Roblox/server.rbxl");
    let lock = || {
        let one = studio::lock()?;
        studio::all_signed_in(Duration::from_secs(90))?;
        // A young one is of somebody who does not know our lock, and his Studio still reads it
        let age = || file.metadata().ok()?.modified().ok()?.elapsed().ok();
        while age().is_some_and(|age| age < Duration::from_secs(20)) {
            std::thread::sleep(Duration::from_millis(200));
        }
        Ok(one)
    };
    let _one = turn(|| wait_for_login(direct, login_old_soon), lock, login_old_soon)?;
    shared(&file, |since| run(&file, since))
}

/// The lock of all starts, at a login that is not old soon. `wait` takes up to 6 minutes on a full PC and the others wait 3 at most for the lock,
/// so never with it: has the login come to that age meanwhile, the lock goes back first.
fn turn<T>(
    mut wait: impl FnMut() -> Result<(), String>,
    mut lock: impl FnMut() -> Result<T, String>,
    old: impl Fn() -> bool,
) -> Result<T, String> {
    loop {
        wait()?;
        let one = lock()?;
        if !old() {
            return Ok(one);
        }
    }
}

fn shared<T>(file: &Path, run: impl FnOnce(SystemTime) -> Result<T, String>) -> Result<T, String> {
    give_back(file); // what a killed run of ours has left (F261)
    // The owner's own file, from his last test, goes aside, with the second in its name. Nothing returns before it is back
    let (since, had) = (SystemTime::now(), file.exists());
    let second = since.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if had {
        fs::rename(file, file.with_extension(format!("rbxl.kit-{second}")))
            .map_err(|e| format!("{} can not be put aside: {e}", file.display()))?;
    }
    let result = run(since);
    if had {
        give_back(file)
    } else if result.is_ok() {
        let _ = fs::remove_file(file);
    }
    result
}

/// Puts the owner's `server.rbxl` back. Studio writes over it at every test. So when the one there now came more than 2 minutes after ours
/// began, he has tested since: it stays, and the old one, which his Studio would have written over, goes.
fn give_back(file: &Path) {
    for old in file.parent().and_then(|d| fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        let (name, old) = (old.file_name(), old.path());
        let second = name.to_str().and_then(|n| n.strip_prefix("server.rbxl.kit-")?.parse().ok());
        let Some(second) = second.map(Duration::from_secs) else { continue };
        let ours_ends = SystemTime::UNIX_EPOCH + second + Duration::from_secs(120);
        let newer = file.metadata().and_then(|m| m.modified()).is_ok_and(|t| t > ours_ends);
        let _ = if newer { fs::remove_file(old) } else { fs::rename(old, file) };
    }
}

/// Waits for the server and all players: a new log is ours when its program is one of ours.
fn come(studio: &mut Studio, name: &str, count: u8, since: SystemTime) -> Result<Players, String> {
    let asked = studio.file().is_some().then(|| studio.program.clone());
    let pids = gather(studio, name, count, since);
    if pids.is_err() {
        studio::all_through(&studio.program); // its copies end now, and none of them in its sign-in
    }
    studio.program.holds(studio.most, true).map_err(|e| e.to_string())?;
    Ok(Players { pids: pids?, since, part: since, asked })
}

fn gather(studio: &mut Studio, name: &str, count: u8, since: SystemTime) -> Result<Pids, String> {
    let direct = studio.file().is_none();
    if direct {
        silent(studio)?
    } else {
        // shortcut: the link ends what it has started after 15 minutes (F275), this test too; when a job needs longer, a plugin has to start it
        let code = format!(
            r#"task.spawn(function()
	local good, e = pcall(function() game:GetService("StudioTestService"):ExecuteMultiplayerTestAsync({count}, {{}}) end)
	print("{name}|over|" .. (if good then "it is over already" else tostring(e)))
end) return 42"#
        );
        let said = studio.luau("Edit", &code, Duration::from_secs(30))?;
        if said.trim() != "42" {
            return Err(said);
        }
    }
    let end = Instant::now() + Duration::from_secs(90); // 22 to 32 s is usual (F101)
    let (mut seen, mut logs, mut lines, mut here) = (vec![], vec![], vec![], HashMap::new());
    while here.len() <= count.into() {
        for path in studio::logs_since(since).filter(|l| !seen.contains(l)).collect::<Vec<_>>() {
            let head = studio::head(&path); // up to 2 MB: read again only until it names its program, a second after its birth
            if let Some(pid) = studio.program.pids().into_iter().find(|p| studio::is_of(&head, *p))
            {
                if !direct {
                    studio.program.rests(true)
                } // its copies play now, and need the memory
                logs.push((pid, Log::follow(&path, pid)?));
            }
            if head.contains("for process '") {
                seen.push(path);
            }
        }
        for (pid, log) in &mut logs {
            for line in log.more() {
                match greets(&line) {
                    Some((whose, who)) if whose == name => {
                        if direct && who.is_empty() {
                            give_back(&studio::local().join("Roblox/server.rbxl")); // the players read from the server (F376)
                        }
                        here.insert(who.into(), *pid);
                    }
                    Some(_) => return Err("the test has loaded the place of another one".into()),
                    None if direct && !here.values().any(|p| p == pid) && spelling(&line, name) => {
                        return Err(SPELLING.into());
                    }
                    None if line == Line::SignedOut => return Err(studio::nobody()),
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
            return Err(format!("only {:?} of the server and {count} players came", here.keys()));
        }
    }
    studio.hears(logs.into_iter().map(|(_, log)| log).collect(), lines);
    Ok(here)
}

fn spelling(line: &Line, name: &str) -> bool {
    matches!(line, Line::Error(text) if text.split_once(name).is_some_and(|(_, tail)| tail.starts_with("Server:") || tail.starts_with("Client:")))
}

/// What our scripts say first: whose try it is, and which player, nobody on the server.
fn greets(line: &Line) -> Option<(&str, &str)> {
    let Line::Print(t) = line else { return None };
    t.split_once("|hello|").filter(|(name, _)| name.starts_with("KIT"))
}

/// The players' copies start in the same second (158 of 203 tests), up to 15 s behind us. Is the login 14 minutes old by then, both renew
/// it, and the PC is signed out (F20). Older is fine: the server's copy comes first and renews it alone. All 67 renewals in the logs of
/// 23 Dec came within 3 s of a start, at a login of 14 minutes; on a full PC up to 506 s after it (27 Dec), so the line itself tells its age.
/// The players may need as long there as our last start did, and the login grows older meanwhile (F401).
fn wait_for_login(direct: bool, old: impl Fn() -> bool) -> Result<(), String> {
    while old() {
        // A direct server still holds the hub's only start slot. Its next try goes through Edit.
        if direct {
            return Err(OLD_LOGIN.into());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Ok(())
}

pub fn login_old_soon() -> bool {
    old_soon(studio::TOOK.load(Ordering::Relaxed), renewed)
}

/// Has a Studio renewed the login in the last so many seconds, or has the owner signed in there by hand?
fn renewed(ago: u64) -> bool {
    let since = SystemTime::now() - Duration::from_secs(ago);
    let at = |l: PathBuf| renews(&studio::head(&l));
    studio::logs_since(since - studio::SIGN_IN).filter_map(at).any(|at| at >= since)
}

/// When this log says that the login is new. A line begins with its time: `2026-12-23T15:41:36.372Z,0.372715,647c,6 ...`. That clock is ahead by
/// the seconds in its first such line: on a full PC by 246 (F401), and the login would seem so much younger.
fn renews(log: &str) -> Option<SystemTime> {
    let by_hand = log.contains(SIGNED_OUT);
    let is =
        |l: &&str| l.contains("Retrieved new access token") || (by_hand && l.contains(SIGNED_IN));
    let line = log.lines().rfind(is)?;
    let n = |from: usize, to: usize| line.get(from..to)?.parse::<u64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    // The year begins in March, so the leap day is its last. 719,468 days lie between the year 0 and 1970
    let (y, m) = if m < 3 { (y.checked_sub(1)?, m + 9) } else { (y, m - 3) };
    let days = y * 365 + y / 4 - y / 100 + y / 400 + (m * 153 + 2) / 5 + d;
    let secs =
        days.checked_sub(719_469)? * 86_400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?;
    let ahead = log.lines().find(|l| is_head(l))?.split(',').nth(1)?.parse().ok()?;
    let ahead = Duration::try_from_secs_f64(ahead).ok()?;
    SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(secs).checked_sub(ahead)?)
}

/// `took`: so many seconds our last start needed until it was signed in.
fn old_soon(took: u64, renewed: impl Fn(u64) -> bool) -> bool {
    renewed(850) && !renewed(780 - took.min(300))
}

/// Edit starts the server and the players at once. On a full PC they may all wake in the same second, and no server renews it before them.
fn all_at_once(took: u64, renewed: impl Fn(u64) -> bool) -> bool {
    took > 30 && !renewed(850)
}

fn pictures(pid: u32, since: SystemTime) -> Vec<PathBuf> {
    made(&studio::local().join("Roblox/tmp-capture-storage"), pid, since)
}

/// What one of our Studios has filmed: whole on the disk as soon as it has this name, each in a folder of its own (F356).
pub fn films(pid: u32, since: SystemTime) -> Vec<PathBuf> {
    let all = fs::read_dir(studio::local().join("Roblox/tmp-capture-storage/mcp"));
    let ours = all.into_iter().flatten().flatten().flat_map(|d| made(&d.path(), pid, since));
    ours.filter(|f| f.extension().is_some()).collect() // while Studio still films it has none
}

/// The pictures or films of one of our copies in this folder. An older one is of a program that had the number before, or of the job itself.
fn made(folder: &Path, pid: u32, since: SystemTime) -> Vec<PathBuf> {
    let ours = |f: &fs::DirEntry| {
        let born = f.metadata().and_then(|m| m.created());
        let name = f.file_name().to_string_lossy().into_owned();
        is_of(name.trim_end_matches(".mp4"), pid) && born.is_ok_and(|t| t >= since)
    };
    let files = fs::read_dir(folder);
    files.into_iter().flatten().flatten().filter(ours).map(|f| f.path()).collect()
}

/// `wob-<process><6 digits>` (F258): 1234 is not the beginning of 12345.
fn is_of(file: &str, pid: u32) -> bool {
    let rest = file.strip_prefix(&format!("wob-{pid}"));
    rest.is_some_and(|r| r.len() == 6 && r.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a map that has held 5.9 GB in a window gets the bare 8 again (F404), or a big place its extra twice.
    #[test]
    fn a_window_gets_more_than_such_jobs_have_held() {
        assert!((limit(1, 5.9, 0.0) - 10.4).abs() < 0.01);
        assert_eq!((limit(1, 2.0, 0.0), limit(2, 8.2, 0.0)), (8.0, 18.0));
        assert_eq!(limit(1, 7.7, 7.0), 8.0, "`open` adds the 7");
    }

    /// Red when the copies of a game come while the login gets too old, on a full PC also when that is minutes away: all renew it at once.
    #[test]
    fn no_players_when_the_login_is_old_soon() {
        let soon = |took, age| old_soon(took, |ago| age < ago);
        assert!(!soon(2, 700) && soon(2, 800) && !soon(2, 900));
        assert!(soon(100, 700) && !soon(100, 600) && soon(9999, 500));
        // A slow Studio renews it minutes after its birth: so much younger is the login then
        let says = |at: &str, words: &str| format!("{at}.488Z,0.0,1c,6,Info [FLog::X] {words}\r\n");
        let new = says("2026-12-28T00:15:24", "AuthTokenRefresh, Retrieved new access token for");
        let (page, come) =
            (says("2028-02-29T23:59:59", SIGNED_OUT), says("2028-03-01T00:00:01", SIGNED_IN));
        let at = |log: String| {
            Some(renews(&log)?.duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs())
        };
        assert_eq!(at(says("2026-12-28T00:09:52", "first") + &new + &come), Some(1_798_416_924));
        assert_eq!(
            (at(page + &come), at(come)),
            (Some(1_835_481_601), None),
            "by hand, or as ever"
        );
        // The log that signed the PC out on 27 Dec: it came 245.7 s after the start, and its clock was so much ahead (F401)
        let late = "[FLog::Output] All use of Roblox services,0,Privacy\r\n2026-12-28T00:09:52.488Z,245.7,1c,6,Info [FLog::X] first\r\n";
        assert_eq!(at(late.to_string() + &new), Some(1_798_416_924 - 246));
        let once = |took, age| all_at_once(took, |ago| age < ago);
        assert!(once(100, 900) && !once(100, 400) && !once(2, 900));
    }

    #[test]
    fn a_direct_server_gives_up_its_turn_if_setup_takes_too_long() {
        use std::cell::Cell;
        let age = Cell::new(479);
        let old = || old_soon(300, |ago| age.get() < ago);
        turn(|| wait_for_login(true, old), || Ok(()), old).unwrap();
        age.set(481); // two seconds setting up Studio, 369 more to wait
        let checked = Cell::new(false);
        let dir = std::env::temp_dir().join(format!("kit-test-late-server-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (from, file) = (dir.join("job.rbxl"), dir.join("server.rbxl"));
        fs::write(&from, "ours").unwrap();
        let server = Server { args: &["-task", "StartServer"], from: &from, file: &file };
        let why = server
            .place(|| {
                assert!(!checked.replace(true), "a direct server waited with the start lock");
                old()
            })
            .unwrap_err();
        assert_eq!(why, OLD_LOGIN);
        assert!(studio::no_jobs_fault(&why));
        assert!(from.exists() && !file.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    /// Red when a game with players waits for the login while it holds the lock of all starts: on a full PC the others gave up after 3 minutes.
    #[test]
    fn nobody_waits_for_the_login_with_the_lock() {
        use std::cell::Cell;
        struct Held<'a>(&'a Cell<bool>);
        impl Drop for Held<'_> {
            fn drop(&mut self) {
                self.0.set(false);
            }
        }
        // `slow`: so many seconds each lock takes, while the login grows older
        for (age, slow, waits) in [(470, 270, 2), (100, 270, 1), (600, 0, 1), (900, 270, 1)] {
            let (held, age, waited) = (Cell::new(false), Cell::new(age), Cell::new(0));
            let old = || old_soon(300, |ago| age.get() < ago);
            let wait = || {
                assert!(!held.get(), "it waits with the lock");
                waited.set(waited.get() + 1);
                while old() {
                    age.set(age.get() + 1);
                }
                Ok(())
            };
            let lock = || {
                held.set(true);
                age.set(age.get() + slow);
                Ok(Held(&held))
            };
            let one = turn(wait, lock, old).unwrap();
            assert!(held.get() && !old() && waited.get() == waits, "{} s", age.get());
            drop(one);
        }
    }

    /// Red when kit plans for fewer Studios than the job opens: on 27 Dec two players grew to four, six Studios took 18 GB where 12.5 were
    /// booked, and 0.8 GB were left for all other programs.
    #[test]
    fn players_that_come_later_count_from_the_start() {
        let most = |text: &str| most(&crate::job::read(text).unwrap().remove(0).parts);
        let late = "--@ server\ngame:GetService('StudioTestService'):AddPlayers(1)\n";
        assert_eq!(most(&format!("--@ edit\nx()\n--@ game players=2\n{late}{late}")), 4);
        assert_eq!(most("--@ game players=2\n--@ server\nT:AddPlayers( 3 ) T:AddPlayers(1)"), 6);
        assert_eq!(most("--@ game players=2\n--@ server\nT:AddPlayers(n)"), 3);
        assert_eq!(most("--@ game players=2\n--@ shot player=2"), 2);
        assert_eq!((most(late), most("--@ game players=0")), (1, 0), "nobody can come there");
    }

    #[test]
    fn direct_only_once_and_without_edit() {
        let parts = |text: &str| crate::job::read(text).unwrap().remove(0).parts;
        let mut two = parts("--@ game players=2\n--@ shot player=2\n--@ noerrors");
        assert!(direct(&two, 0, None));
        assert!(direct(&parts("--@ game players=3"), 0, None));
        assert!(!direct(&two, 1, None));
        assert!(!direct(&two, 0, Some(1)));
        assert!(!direct(&parts("--@ game"), 0, None));
        assert!(!direct(&parts("--@ shot\n--@ game players=2"), 0, None));
        for kind in [
            Kind::Edit,
            Kind::Keep,
            Kind::Studio { tool: String::new(), args: json!({}) },
            Kind::Save { to: None },
            Kind::Diff { other: PathBuf::new() },
            Kind::Publish { place: 1, draft: true },
        ] {
            two[1].kind = kind;
            assert!(!direct(&two, 0, None));
        }
        for (size, web) in [(Some((20, 20)), false), (None, true)] {
            two[0].kind = Kind::Game { players: 2, size, web };
            two[1].kind = Kind::NoErrors;
            assert!(!direct(&two, 0, None));
        }
    }

    #[test]
    fn direct_spelling_ends_the_wait() {
        for side in ["Server", "Client"] {
            let text = format!("TestService.KITabc{side}:3: Expected identifier");
            assert!(spelling(&Line::Error(text.clone()), "KITabc"));
            assert!(!spelling(&Line::Error(text.clone()), "KITdef"));
            assert!(!spelling(&Line::Print(text), "KITabc"));
        }
        assert!(!spelling(&Line::Error("TestService.KITabcServer.Ours:4: nil".into()), "KITabc"));
    }

    /// Red when a job that needs a window gets none.
    #[test]
    fn which_jobs_need_a_window() {
        let need = |text: &str| needed(&crate::job::read(text).unwrap().remove(0).parts);
        assert!(!need("--@ game web") && !need("--@ game players=0"));
        assert!(need("--@ game size=9x9"));
        assert!(need(
            "--@ shot of=Workspace.A\n--@ game players=2\n--@ key W 1s player=2\n--@ shot"
        ));
    }

    /// Red when another test's server could pass for ours (F260), or a stranger's picture for our player's.
    #[test]
    fn whose_is_it() {
        assert_eq!(greets(&Line::Print("KITab|hello|".into())), Some(("KITab", "")));
        assert_eq!(greets(&Line::Print("KITcd|hello|Player2".into())), Some(("KITcd", "Player2")));
        assert_eq!(greets(&Line::Print("a game says |hello|".into())), None);
        assert!(is_of("wob-1234567890", 1234));
        for (file, pid) in
            [("wob-12345678901", 1234), ("wob-1234567890", 123), ("wob-1234abcdef", 1234)]
        {
            assert!(!is_of(file, pid), "{file} of {pid}");
        }
    }

    #[test]
    fn direct_file_is_back_even_on_error() {
        let dir = std::env::temp_dir().join(format!("kit-test-direct-file-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("server.rbxl");
        fs::write(&file, "his").unwrap();
        for result in [Ok(()), Err("failed".to_string())] {
            let got = shared(&file, |_| {
                assert!(!file.exists());
                let aside = fs::read_dir(&dir).unwrap().next().unwrap().unwrap().path();
                assert_eq!(fs::read_to_string(aside).unwrap(), "his");
                let from = dir.join("job.rbxl");
                fs::write(&from, "ours").unwrap();
                let args = &["-task", "StartServer"];
                let server = Server { args, from: &from, file: &file };
                assert_eq!(server.place(|| false).unwrap(), args);
                assert_eq!(fs::read_to_string(&file).unwrap(), "ours");
                result.clone()
            });
            assert_eq!(got, result);
            assert_eq!(fs::read_to_string(&file).unwrap(), "his");
            assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    /// Red when the owner loses a `server.rbxl`: his old one after a killed run of ours, or the newer one of a test he made since.
    #[test]
    fn his_server_file_comes_back() {
        let dir = std::env::temp_dir().join(format!("kit-test-server-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("server.rbxl");
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
        let other = dir.join("notes.txt.kit-5"); // a file of another program is not ours to move
        fs::write(&other, "no place").unwrap();
        let new = "his new one";
        for (ago, there, left) in
            [(10, None, "his"), (10, Some("ours"), "his"), (600, Some(new), new)]
        {
            let _ = fs::remove_file(&file);
            there.into_iter().for_each(|text| fs::write(&file, text).unwrap());
            fs::write(dir.join(format!("server.rbxl.kit-{}", now - ago)), "his").unwrap();
            give_back(&file);
            assert_eq!(fs::read_to_string(&file).unwrap(), left);
            assert_eq!(fs::read_to_string(&other).unwrap(), "no place");
            assert_eq!(fs::read_dir(&dir).unwrap().count(), 2, "nothing stays aside");
        }
        fs::remove_dir_all(dir).unwrap();
    }
}

/// With a real Studio, at night: `python -I -X utf8 lab/two/window.py`.
#[cfg(test)]
#[path = "../lab/two/window.rs"]
mod real;
