//! One Studio without a window. It is started once, signs in, and then takes a fresh copy of one place after the other (F222, F234).
//! The hub starts, opens, closes and ends it; `play.rs` plays a job in the open place; `shot.rs` asks it through `tool`.
//!
//! The one idea: Studio's own log says what has happened, 0.35 s before the link does, and it says things the link does not.

use crate::folder::{Home, INSTALLED, alike};
use crate::line;
use crate::link::{self, Link, Trip};
use crate::log::{Line, Log, SIGNED_IN, SIGNED_OUT};
use crate::save;
use crate::win::{self, Lock, Program};
use crate::window::films;
use serde_json::{Value, json};
use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::VecDeque;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

/// Roblox's own switches, in our copy of Studio's folder only. 240 frames a second: each trip into Studio, and each step of a game that
/// loads piece by piece, waits for a frame; at 60 one real map took 16 s to load, not 6 (F344). And when Roblox refuses the web call that Studio's assistant
/// makes in each new place, Studio's web client does not rest for 5 s before the place answers (F278): one rule more behind Roblox's own.
/// The log tells of each message from the link, for `whose`. And no surface sends a second file of its own for a trial of Roblox's (F319).
/// A simulated phone does not play a slow phone: for that, Studio writes picture level 1 into the settings of the owner's own Studio (F342).
/// And files of the map take 12 of the 16 lines of Studio's web client, never all: a picture of a big map's Edit orders 24,000 at once, and
/// until the last one is there no player would get his character, and the next job not even an answer (F345).
/// And Roblox lets 12 Studios run on a PC, or fewer when 2 GB for each are more than it has: one too many ends itself as it starts (F349).
/// Ours without a window need less than half. How many run is decided in line.rs, by the memory and the processors that are there.
/// And what a game makes at run time lies in one file that Studio holds open, not in hundreds of small ones: a player that has run for a minute
/// takes the small ones of every Studio away, as if it were dead, and the game stands still for good. Nor do ours take those of players (F390).
/// `theirs`: what Roblox sends; Studio keeps it in a file, so a new version brings its own rules (F286).
fn switches(theirs: &Value, players: bool) -> String {
    // The picture's level: this Windows user's Studios stand on 1, where glow and smooth edges are missing, with a window too
    let mut all = json!({"DFIntDebugFRMQualityLevelOverride": "21", "DFIntTaskSchedulerTargetFps": "240", "FFlagGameBasicSettingsFramerateCap5": "False", "DFLogWebSocketTrace": "7",
        "FFlagDeviceSimulatorPerformanceV1": "False", "FFlagTexturePackShadowUploadPropertySets": "False", "FIntTexturePackShadowUploadPropertySetsHundredthPercent": "0",
        "DFIntHttpParallelLimit_RequestContentProvider": "12", "FIntStudioMaxInstanceCount": "256", "FIntStudioPerInstanceMemoryMB": "500",
        "FFlagRbxStorageSessionScopedSqliteCache": "True", "DFIntRbxStorageNumSessionScopedDataRemovedPerIter": "0"});
    let sent = |name| theirs["applicationSettings"][name].as_str().or(theirs[name].as_str());
    for name in ["DFStringHttpRetryOverridesDsv2", "FStringHttpRetryOverridesDsv2Static"] {
        let rules = sent(name).filter(|t| !t.is_empty()).into_iter().chain([NO_REST]);
        all[name] = rules.collect::<Vec<_>>().join("|").into();
    }
    if sent("FFlagStudioHeadlessLaunch").is_none() {
        for name in EARLY.split_whitespace() {
            all[format!("FFlag{name}")] = "True".into();
        }
        all["FFlagStudioTray"] = "False".into();
        all["FFlagWinBackgroundDownloadUpdates2"] = "False".into();
        all["FStringDisableOTAForPlugins"] = "Assistant".into();
    }
    if let Some(shut) = sent(SHUT).filter(|t| players && !t.is_empty()) {
        let ours = PANELS.split_whitespace().map(|p| format!(",{p}.rbxm"));
        all[SHUT] = (shut.to_string() + &ours.collect::<String>()).into();
    }
    all.to_string()
}
/// The owner has said yes to these in his own Studio, too (23 and 26 Dec): no second file of a surface (F319), and no player stops its game (F390).
/// One more only with his word, and after a trial in a copy of his version with a window.
const HIS: [&str; 4] = [
    "FFlagTexturePackShadowUploadPropertySets",
    "FIntTexturePackShadowUploadPropertySetsHundredthPercent",
    "FFlagRbxStorageSessionScopedSqliteCache",
    "DFIntRbxStorageNumSessionScopedDataRemovedPerIter",
];
/// Roblox's own list of add-ons that Studio does not load. Our value stands in place of its, so its names stay in front. No list, none of ours.
const SHUT: &str = "FStringExternalUserPluginLoadDenyList";
/// Panels of Studio's window. A test server and its players load each of them, where nobody sees one: 1 GB of a test's 5.7 (F383).
/// FlagEditor, ModerationDialog and Notifications are none of these: Studio asks for them before a place opens.
const PANELS: &str = "
    ActivityFeed AnimationGraphEditor AnnotationsEditor AssetAccess AssetExport AssetManager AssetQualityValidation AttenuationCurveEditor
    AudioActions AudioActivityMonitor AudioCompressorEditor AudioEqualizerEditor AudioPlayerEditor AudioViewportVisualizations AvatarSettings
    BuildPlugin CollectionDebugger CollisionGroupsEditor ConnectionIndicator ControlsEmulator CreatorConfig Debugger DirectionalCurveEditor
    ExplorerPlugin FindReplaceAll Footer Gen3d InputActionManager MultitouchEmulator PartyEmulator PerformanceTools PlaceAnnotations
    PlaceVersionHistory PropertiesPlugin Reimport SceneAnalysis TeamCreateCollaborators TextDocumentAssetEditor Tutorials VisualizationModes";
/// The early access to a Studio without a window is nothing but these settings, and Roblox sends them by a line that belongs to the whole PC
/// user: another account in the owner's Studio for a moment, and they were gone, though he was back in his own (F372). Then our copy brings
/// them along. If Roblox sends the first of them, on or off, its word counts.
const EARLY: &str = "
    AssistantInspectInstanceErrorResult AssistantMcpHeadlessHideLaunchHost AssistantMcpHeadlessInput AssistantMcpHeadlessMark
    AssistantMcpHeadlessPlaces AssistantMcpNoPlaceHost AssistantPcallStudioNamePoll ForceEnableReportLogsButton MCPVideoCapture
    MCPVideoCaptureReportsTimeLimit OffscreenRenderingEnabled PreloadTextureItemsOption4 StudioAssistantPermissions StudioHeadlessDaemon
    StudioHeadlessFailsWhenSignedOut StudioHeadlessKeepScreenshotView StudioHeadlessLaunch StudioHeadlessLaunchPlaceAwaitsCloseReply
    StudioHeadlessLoginCode StudioHeadlessMcpServer StudioHeadlessMutesPlaytest StudioHeadlessNoEditorScriptAnalysis
    StudioHeadlessNoMainView StudioHeadlessPlaceCreatesAssetManagerService StudioHeadlessPlaceDesktopSetup
    StudioHeadlessPlaceDownloadsPreloadedImages StudioHeadlessPlaceInput StudioHeadlessPlaceOpenCloudTokens StudioHeadlessPlacePlaytest
    StudioHeadlessPlaceViewport StudioHeadlessPlaytestCoreScripts StudioHeadlessScreenshotUsesRenderMemoryScope
    StudioHeadlessSessionAttribution StudioHeadlessTeamCreateMarksConnectionAccepted StudioHeadlessVideoCapture
    StudioPlaceSessionContextNullSetter StudioPluginMessageChannelScopes StudioQuickSignInLogsNoPrivateKey StudioRibbonSkipHeadlessHost
    StudioStartPageHeadlessSessions StudioUriParsesHeadlessHost VideoCaptureUseNewService VirtualInputEnabled";
const NO_REST: &str = "429:GET:apis.roblox.com:/studio-assistant/v1/skills/assets:none::";
/// The other half of `was` in play.luau.
const TIDY: &str = r#"
local was = shared.KIT
if not was then return true end
for _, s in was.ours do s:Destroy() end
was.ours, was.n = {}, nil
game:GetService("HttpService").HttpEnabled = was.web
return #was.all() == was.before"#;
/// What is not Archivable stays out of the file that Studio writes as it closes.
const LEFT_OUT: &str = r#"
for _, s in { "Workspace", "ServerStorage", "ReplicatedStorage", "ServerScriptService", "StarterGui", "Lighting" } do
	for _, c in game:GetService(s):GetChildren() do
		pcall(function() c.Archivable = false end)
	end
end"#;
const BIG_MB: u64 = 4;
const STUDIO: &str = "RobloxStudioBeta.exe";
/// Stands before the reason when a Studio is lost to what the job before has left in it: the new one has no part in that.
pub const BEFORE: &str = "after the job before: ";
pub const TOO_MANY: &str = "Roblox lets no more than";
/// Only the owner can help: kit touches no login and none of his settings. So begins every reason of that kind (F363).
pub const HIS_TURN: &str = "login: the owner has to look at Roblox Studio";
/// So begins the reason when a start only takes long: the owner has nothing to do, and his login is fine (F401).
pub const SLOW: &str = "a slow start: ";
/// Is it a reason of Roblox or of the PC, and not the fault of the job that the Studio was for?
pub fn no_jobs_fault(why: &str) -> bool {
    ["login:", SLOW, TOO_MANY].iter().any(|w| why.starts_with(w))
}
const ONLY_WINDOW: &str = "it came with a window though kit had asked for none";
/// What one Studio may take at most, so that a job that eats memory ends itself and not the PC. And so much more for each 19 MB that its
/// place is bigger: one of 53.5 MB had promised 7.1 GB after its first minute of play, and still grew (F331).
pub const MOST_GB: f64 = 8.0;
pub const MORE_GB: f64 = 4.0;

pub struct Studio {
    link: Arc<Link>,
    pub server: Option<(String, crate::window::Players)>,
    /// Its own, and in a test with more players those of all copies (window.rs).
    logs: Vec<Log>,
    /// The hub's first thread measures it while a job is played.
    pub program: Arc<Program>,
    /// GB it may take: from its start on, and since it has opened its biggest place.
    pub usual: f64,
    pub most: f64,
    /// The number of the empty Studio on the link: it opens places. Empty when it has a window.
    host: String,
    dir: PathBuf,
    opened: u32,
    pub window: bool,
    place: Option<Place>,
    /// Lines of the log that nobody has taken yet.
    lines: VecDeque<Line>,
    /// How often this Studio has tried to send something to the owner's account by itself (F271).
    pub uploads: u32,
    /// Code of a job never gives Studio back: nothing helps but to end it.
    pub hangs: bool,
}

#[derive(Default)]
struct Place {
    /// Its own number on the link while it is open.
    id: String,
    /// Our private copy; a save lands here.
    file: PathBuf,
    /// The immutable job copy it was opened from: hard links to the same state match without reading a byte.
    from: PathBuf,
    plays: bool,
    /// A job has had it since it was opened or tidied.
    used: bool,
    /// Edit is no longer what the file holds.
    changed: bool,
    /// Its server runs without a player.
    alone: bool,
    view: View,
}

impl Place {
    /// Is `from` the same unchanged place that lies open here? Hard links of one file match without reading a byte; the same path is
    /// compared against our private copy, in case a new file of the same length was put there.
    fn same(&self, from: &Path) -> bool {
        let norm = |p: &Path| {
            std::path::absolute(p).unwrap_or_else(|_| p.into()).to_string_lossy().to_lowercase()
        };
        !self.changed
            && (norm(from) != norm(&self.from) && alike(from, &self.from).unwrap_or(false)
                || alike(from, &self.file).unwrap_or(false))
    }
}

/// What the pictures of a game have left behind. Each game begins with an empty one.
#[derive(Default)]
struct View {
    /// Studio has been asked for a picture of it.
    seen: Cell<bool>,
    /// A picture that Studio still has not finished.
    hangs: Cell<Option<Trip>>,
    /// The last picture came out of a film: so many files were on their way then. Some never come, and nobody waits for those again.
    left: Cell<Option<u64>>,
    /// The end of our last film: Studio says it a second after the film is on the disk, and takes no film and no picture before. Then what is
    /// left of the film goes, too.
    filmed: Cell<Option<JoinHandle<()>>>,
    /// The job films by itself.
    theirs: Cell<bool>,
    /// No picture came out of a film of ours: none is made again.
    fails: Cell<bool>,
}

/// Waits for a picture, half a second at a time, `most` times. `Err`: it is late, and at the last `steps` looks no new file had been asked for
/// or come in; with the last look, a number of files and the shape of the screen. While more than `known` are on their way, 5 looks have to
/// say the same. No step: it looks first. It is not late before `trips` such looks could have been taken: on a full PC the frames are long.
fn late<T>(
    mut came: impl FnMut(Duration) -> Option<T>,
    mut look: impl FnMut() -> Option<(u64, f64)>,
    (steps, most, trips): (u32, u32, u32),
    known: u64,
) -> Result<T, Option<(u64, f64)>> {
    let (began, mut before, mut same, mut last) = (Instant::now(), known, 0, None);
    for n in 0..most {
        let wait = if steps + n == 0 { 0 } else { 500 };
        if let Some(it) = came(Duration::from_millis(wait)) {
            return Ok(it);
        }
        let asked = Instant::now();
        last = look();
        let trip = asked.elapsed();
        let Some((now, _)) = last else { break };
        (same, before) = (if now == before { same + 1 } else { 0 }, now);
        if same >= (if now > known { 5 } else { steps }) && began.elapsed() >= trip * trips {
            break;
        }
    }
    Err(last)
}

/// While the light does not stand still, Studio takes no picture for 5 s after a film (F356).
fn refused(why: &str) -> bool {
    why.contains("A video recording is running")
}

/// What comes in while we wait.
pub enum Heard {
    Log(Line),
    Link(Value),
}

pub fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

impl Studio {
    /// Empty, signed in, ours.
    pub fn start(home: &Home) -> Result<Studio, String> {
        Studio::launch(home, false, MOST_GB, None)
    }

    /// With a `window` it keeps the first place it opens for life (F265).
    pub fn launch(
        home: &Home,
        window: bool,
        gb: f64,
        server: Option<crate::window::Server<'_>>,
    ) -> Result<Studio, String> {
        few_aside()?;
        let one = lock()?; // reentrant: shared keeps it until the last player answers
        let folder = folder(home, server.is_some())?;
        let dir = home.dir.join("open");
        let no = |e: std::io::Error| format!("Studio does not start: {e}");
        fs::create_dir_all(&dir).map_err(no)?;
        let link = link::shared(&folder)?;
        all_signed_in(secs(90))?;
        let list = || numbers(&link, window).inspect_err(|_| link::forget());
        let others = server.is_none().then(list).transpose()?;
        let args: &[&str] = match server {
            Some(server) => server.place(crate::window::login_old_soon)?,
            None if window => &[],
            None => &["--headless"],
        };
        let program: Arc<Program> =
            Program::start(&folder.join(STUDIO), args, &dir, gb).map_err(no)?.into();
        FAILED.fetch_add(1, Ordering::Relaxed);
        let (pid, born) = (program.pid, SystemTime::now());
        let left = program.clone();
        let end = |p: &Arc<Program>| {
            all_through(p); // a server brings its players the moment it is signed in, and they would end with it
            ended(p)
        };
        let end_after_sign_in = || {
            TOOK.store(300, Ordering::Relaxed); // nobody knows yet, and more never counts
            aside(pid, born, left, |p| p.lives(), end)
        };
        let Some(log) = our_log(&program, born) else {
            if program.lives() {
                end_after_sign_in();
            }
            return Err(slow("is not as far as its sign-in after 80 s"));
        };
        let mut studio = Studio {
            link,
            server: None,
            logs: vec![Log::follow(&log, program.pid)?],
            program,
            usual: gb,
            most: gb,
            host: String::new(),
            dir,
            opened: 0,
            window,
            place: None,
            lines: VecDeque::new(),
            uploads: 0,
            hangs: false,
        };
        let through = |h| match h {
            Heard::Log(Line::SignedIn) => Some(true),
            Heard::Log(Line::SignedOut) => Some(false),
            _ => None,
        };
        let through = studio.wait(secs(180), None, through);
        match through.map_err(|why| last_words(&log).unwrap_or(why))? {
            Some(true) => (),
            Some(false) => {
                ended(&studio.program); // nobody types there, and the others would wait for it
                return Err(nobody());
            }
            None => {
                end_after_sign_in();
                return Err(slow("has not signed in after 3 minutes"));
            }
        }
        let took = born.elapsed().unwrap_or_default();
        TOOK.store(took.as_secs(), Ordering::Relaxed);
        let Some(others) = others else {
            studio.logs.clear(); // come reads the server from its first line, like every player
            FAILED.store(0, Ordering::Relaxed);
            return Ok(studio);
        };
        drop(one);
        studio.program.holds(gb, true).map_err(no)?;
        let program = studio.program.clone();
        let anew = || {
            link::forget();
            link::shared(&folder)
        };
        let (way, log) = (&mut studio.link, &mut studio.logs[0]);
        let host = our_number(way, log, window, &others, || program.lives(), anew);
        studio.host = host.map_err(|why| {
            link::forget();
            if why == NOT_THERE {
                return not_there(took);
            }
            if why != ONLY_WINDOW {
                return why;
            }
            let _ = fs::write(only_window(&folder), ONLY_WINDOW); // not empty: that would leave the time of the last try as it was
            match self::folder(home, false) {
                Ok(next) if !only_window(&next).exists() => format!("{why}: kit takes another version"),
                Ok(_) => format!("{HIS_TURN}: {why}. Open it, signed in with the account that has the early access: it brings the right version back by itself"),
                Err(e) => format!("{why}, and {e}"),
            }
        })?;
        if !window {
            let _ = fs::write(works(&folder), "");
            let _ = fs::remove_file(only_window(&folder)); // the last try counts
        }
        FAILED.store(0, Ordering::Relaxed);
        Ok(studio)
    }

    /// `from` lies open as it is on the disk, no game runs. The place of the job before is used again if it is the same and that job had
    /// no edit parts (F288); else a copy of `from` is opened. A missing file would open as an empty place (F2), so the copy is made here.
    pub fn open(&mut self, from: &Path) -> Result<(), String> {
        // Never less than before: what the last place has left may still be above that, and Windows then refuses Studio the next bit
        let more = MORE_GB * line::bigger(from.metadata().map_or(0, |m| m.len()));
        self.most = self.most.max(self.usual + more);
        let no = |e| format!("Windows does not give Studio {} GB: {e}", self.most);
        self.program.holds(self.most, true).map_err(no)?;
        let same = !self.hangs && self.place.as_ref().is_some_and(|p| p.same(from));
        if same && (self.place.as_ref().is_some_and(|p| !p.used) || self.tidy() == Ok(true)) {
            self.place.iter_mut().for_each(|p| p.from = from.into());
            return Ok(());
        }
        self.close().map_err(|e| format!("{BEFORE}{e}"))?;
        self.opened += 1;
        let name = format!("{}-{}", self.program.pid, self.opened);
        let file = self.dir.join(name).with_extension(from.extension().unwrap_or("rbxl".as_ref()));
        fs::copy(from, &file).map_err(|e| format!("{} can not be copied: {e}", from.display()))?;
        let ours = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        // What Studio had open before takes a moment to go, and right behind it the link may not know this Studio
        let id = self
            .again(secs(15), &["already has a place open", "not connected"], |s| {
                let to = json!({"studio_id": s.host, "file_path": file});
                let mut trip = s.link.send("open_place", to)?;
                let opened = |h: Heard| match h {
                    Heard::Log(Line::Opened { file, id }) if file.ends_with(&ours) => Some(Ok(id)),
                    Heard::Link(v) => {
                        let text = link::text(&v);
                        let said: Value = serde_json::from_str(&text).unwrap_or_default();
                        Some(said["studio_id"].as_str().map(String::from).ok_or(text))
                    }
                    Heard::Log(_) => None,
                };
                s.wait(secs(120), Some(&mut trip), opened)?
                    .ok_or("the place was not open after 2 minutes")?
            })
            .inspect_err(|_| away(&file))?;
        self.place = Some(Place { id, file, from: from.into(), ..Place::default() });
        // The link learns of the new number a moment later
        self.again(secs(60), &["not connected"], |s| s.luau("Edit", "return 42", secs(60)))
            .map_err(|e| format!("the open place does not answer: {e}"))?;
        Ok(())
    }

    /// Asks again while Studio refuses for a reason that passes: a refused trip has done nothing.
    pub fn again<T>(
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
        self.place.iter_mut().for_each(|p| p.used = !clean);
        Ok(clean)
    }

    pub fn stop(&mut self) -> Result<(), String> {
        if self.plays() {
            self.ends("start_stop_play", json!({"is_start": false}), Line::Stopped)?;
            self.place.iter_mut().for_each(|p| p.plays = false);
        }
        Ok(())
    }

    /// Ends a game, or the place with it. Studio refuses while a game is still coming up (F90). One whose player was thrown out may take 60 s
    /// to end (F301): a new Studio is there sooner.
    fn ends(&mut self, tool: &str, args: Value, line: Line) -> Result<(), String> {
        const NOT_YET: [&str; 2] = ["hasn't finished yet", "is busy"];
        self.program.game.store(false, Ordering::Relaxed);
        let said = self.again(secs(20 + self.mb() / 4), &NOT_YET, |s| {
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
        // Mostly a second, 13 when others keep the whole PC busy (F326): a new Studio is not there sooner then. Rarely it hangs for good (F309)
        let done = self.wait(secs(25), Some(&mut trip), over)?;
        self.hangs |= done.is_none();
        done.ok_or("Studio does not say that it is done")?
    }

    pub fn plays(&self) -> bool {
        self.place.as_ref().is_some_and(|p| p.plays)
    }

    /// Asks for the game. Its scripts speak in the log long before this trip is answered.
    pub fn start_game(&mut self) -> Result<Trip, String> {
        let trip = self.send("start_stop_play", json!({"is_start": true}))?;
        self.place.iter_mut().for_each(|p| (p.plays, p.view) = (true, View::default()));
        Ok(trip)
    }

    /// The open place itself runs, without a player (`RunService:Run()`): nothing puts it back, so it is closed after this job (F81).
    pub fn runs_alone(&mut self) {
        self.place.iter_mut().for_each(|p| (p.changed, p.alone) = (true, true));
    }

    pub fn is_alone(&self) -> bool {
        self.place.as_ref().is_some_and(|p| p.alone)
    }

    /// The next job can not have this place.
    pub fn changed(&mut self) {
        self.place.iter_mut().for_each(|p| p.changed = true);
    }

    /// Back to an empty Studio. Refused while a game still starts, so it is asked again. An error: this Studio is of no use any more.
    pub fn close(&mut self) -> Result<(), String> {
        if self.window && self.place.is_some() {
            return Err("a Studio with a window keeps its place for life: end it".into()); // F265
        }
        if self.hangs {
            return Err("Studio hangs".into());
        }
        let Some(id) = self.place.as_ref().map(|p| p.id.clone()) else { return Ok(()) };
        // Studio saves what was changed as it closes (F112), here into a copy that goes the next moment: 5.6 s of 7 for a town of 53.5 MB (F338)
        if self.mb() >= BIG_MB {
            self.changed(); // no job gets it, should it not close
            self.luau("Edit", LEFT_OUT, secs(10))
                .map_err(|e| format!("the place does not close: {e}"))?;
        }
        // A game that still runs is not stopped first: Studio takes no stop for a second after the game is up, but it closes at once (F306)
        self.ends("close_place", json!({}), Line::Closed(id))
            .map_err(|e| format!("the place does not close: {e}"))?;
        if let Some(place) = self.place.take() {
            away(&place.file);
        }
        Ok(())
    }

    /// A game may compute for a minute and say nothing: that burns a core. A Studio that is silent for 20 s and burns next to nothing (idle
    /// 0.12 of a core, F64) has hung: nobody waits longer for it.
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

    /// Studio takes no film and no picture while our last film still ends, 1 s.
    fn has_filmed(&self) {
        let end = self.place.as_ref().and_then(|p| p.view.filmed.take());
        end.map(JoinHandle::join);
    }

    /// Any tool of Studio's link, in the open place: the `result` of the call.
    pub fn tool(&self, name: &str, args: Value) -> Result<Value, String> {
        if name == "screen_capture" {
            return self.shoot(args);
        }
        if name == "video_capture"
            && let Some(place) = &self.place
        {
            self.has_filmed();
            place.view.theirs.set(args["is_start"] == true);
        }
        self.patient(self.send(name, args)?, secs(60))
    }

    /// Studio's own picture, however long it takes.
    fn shoot(&self, args: Value) -> Result<Value, String> {
        let theirs = self.place.as_ref().is_some_and(|p| p.view.theirs.get());
        let end = Instant::now() + secs(20);
        loop {
            self.has_filmed();
            match self.patient(self.send("screen_capture", args.clone())?, secs(60)) {
                Err(e) if refused(&e) && !theirs && Instant::now() < end => {
                    std::thread::sleep(secs(1));
                }
                said => return said,
            }
        }
    }

    /// Studio's picture of its running game. Studio waits until every file is there and the light stands still, 10 s at most, and a lamp that
    /// moves in every frame never lets it: the picture then shows the game 10 s later than it was asked for (F356). So when it is late and no
    /// file comes in any more, a film of a moment shows the same, but for Roblox's own menu:
    /// `{"film": a picture of it, "left": files that are still on their way, "new": the last picture was none}`.
    /// The first of a game takes up to 3 s (F230), and is always asked for: Studio builds its view with it.
    pub fn snap(&self, args: Value) -> Result<Value, String> {
        const LOOK: &str = r#"local v = workspace.CurrentCamera.ViewportSize return game:GetService("ContentProvider").RequestQueueSize .. " " .. v.Y / v.X"#;
        let place = self.place.as_ref().ok_or("no place is open in this Studio")?;
        let view = &place.view;
        let look = || {
            let said = self.luau("Client", LOOK, secs(3)).ok()?;
            let (left, shape) = said.split_once(' ')?;
            Some((left.parse().ok()?, shape.parse().ok()?))
        };
        if view.theirs.get() || view.fails.get() {
            return self.shoot(args);
        }
        self.has_filmed();
        let ask = || self.send("screen_capture", args.clone());
        let old = view.hangs.take().and_then(|mut t| (t.is_there() == Ok(false)).then_some(t));
        let mut trip = if old.is_none() { Some(ask()?) } else { None };
        let mut came = |limit| {
            let Some(asked) = &mut trip else {
                std::thread::sleep(limit); // the old one may show what the camera saw before
                return None;
            };
            match asked.wait(limit) {
                Err(e) if e.starts_with(link::SILENT) => {}
                Err(e) if refused(&e) => trip = None,
                said => return Some(said),
            }
            None
        };
        // However long a frame is, a calm game's picture takes 20 of them, its first 40, and a look 3 (F359)
        let (steps, calm) =
            if view.seen.replace(true) { (old.is_none().into(), 10) } else { (5, 20) };
        // Studio waits 10 s at most by itself. In a game that never stands still nobody waits that long for files either
        let before = view.left.take();
        let (known, most, mut trips) = before.map_or((0, 24, calm), |left| (left, 6, 0));
        let mut film: Option<(PathBuf, u64)> = None;
        for _ in 0..2 {
            let (left, shape) = match late(&mut came, look, (steps, most, trips), known) {
                Ok(said) => {
                    film.map(|f| fs::remove_file(f.0));
                    return said;
                }
                Err(Some(last)) => last,
                Err(None) => break,
            };
            let Some(new) = self.film(place, shape) else {
                view.fails.set(true);
                break;
            };
            if let Some(Ok(own)) = came(Duration::ZERO) {
                let _ = fs::remove_file(new); // Studio's own was only slow, and shows its menu, too
                return Ok(own);
            }
            trips = 0;
            let now = look().map_or(left, |l| l.0);
            film = Some((new, now));
            // What the camera has just turned to is asked for while it is filmed: then once more. Not when we have waited for files already
            // shortcut: a file that comes in between the film and this look goes unnoticed (8 jumps over a town: never seen); if it ever shows,
            // take the film's last picture
            if now <= left || left > known {
                break;
            }
        }
        if let Some((film, left)) = film {
            view.left.set(Some(left));
            let hangs = trip.and_then(|mut t| (t.is_there() == Ok(false)).then_some(t));
            view.hangs.set(old.or(hangs));
            return Ok(json!({"film": film, "left": left, "new": before.is_none()}));
        }
        match trip {
            Some(trip) => self.patient(trip, secs(60)),
            None => self.shoot(args),
        }
    }

    /// A film of a moment, and its first picture as a file of ours. Its own lies whole on the disk 0.1 s after the end was asked for, and
    /// Roblox empties that folder whenever a game starts on this PC (F313). `None`: the job itself films just now, or it did not come.
    fn film(&self, place: &Place, shape: f64) -> Option<PathBuf> {
        self.has_filmed();
        let film = |on: bool| {
            self.send("video_capture", json!({"datamodel_type": "Client", "is_start": on}))
        };
        let since = SystemTime::now() - Duration::from_millis(100); // the job's own took a second to end
        let no = match film(true).ok()?.wait(secs(12)) {
            Ok(said) => link::text(&said) != "Success",
            Err(e) => !e.starts_with(link::SILENT), // then it may film all the same, and has to end
        };
        if no {
            let _ = film(false).and_then(|mut t| t.wait(secs(5))); // one of ours that has not ended
            return None;
        }
        std::thread::sleep(Duration::from_millis(100)); // two pictures, or three
        let (mut end, asked) = (film(false).ok()?, Instant::now());
        let new = loop {
            let over = end.is_there() != Ok(false) || asked.elapsed() > secs(12);
            let new = films(self.program.pid, since).pop();
            if over || new.is_some() {
                break new;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let picture = place.file.with_extension("bmp");
        let made = new.as_ref().map(|film| win::picture(film, None, f64::MAX, shape, &picture));
        let over = std::thread::spawn(move || {
            let _ = end.wait(secs(5));
            new.as_ref().and_then(|film| film.parent()).map(fs::remove_dir_all);
        });
        place.view.filmed.set(Some(over));
        made?.ok().map(|_| picture)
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
        mut trip: Option<&mut Trip>,
        mut f: impl FnMut(Heard) -> Option<T>,
    ) -> Result<Option<T>, String> {
        let (end, mut answered) = (Instant::now() + limit, false);
        loop {
            while let Some(line) = self.lines.pop_front() {
                self.uploads += u32::from(line == Line::Upload);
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
        self.place.iter_mut().for_each(|p| p.used = true);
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

    /// One of the Studios that it listens to still runs, but has taken no message and computed nothing for so long. That of a player who has left
    /// the test is gone. What the logs hold by now comes first: we may have stood still ourselves.
    pub fn silent(&mut self, limit: Duration) -> bool {
        let now = Instant::now();
        self.lines.extend(self.logs.iter_mut().flat_map(Log::more));
        if !self.lines.is_empty() {
            return false;
        }
        self.logs.iter().any(|l| {
            let long = l.pulse.filter(|(at, _)| now.duration_since(*at) > limit);
            let still = |(at, cpu): (Instant, f64)| {
                win::burnt(l.pid).is_some_and(|now| now - cpu < 0.8 * at.elapsed().as_secs_f64())
            };
            long.is_some_and(still) && self.program.pids().contains(&l.pid)
        })
    }

    pub fn file(&self) -> Option<&Path> {
        self.place.as_ref().map(|p| p.file.as_path())
    }

    /// A big place takes longer in everything.
    pub fn mb(&self) -> u64 {
        self.file().and_then(|f| f.metadata().ok()).map_or(0, |m| m.len() >> 20)
    }

    pub fn end(&mut self) {
        ended(&self.program);
        if let Some(place) = self.place.take() {
            away(&place.file);
        }
    }
}

/// Ends it, and takes away what its games made at run time: ours no longer tidy up after dead ones (F390).
fn ended(program: &Program) {
    for (pid, _its) in program.end() {
        let _ = fs::remove_dir_all(local().join("Roblox/rbx-storage-sc").join(pid.to_string()));
    }
}

/// Only one Studio of the PC starts at a time, and only when every young one, the owner's too, has signed in (`all_signed_in`): they share
/// one login, and two that renew it at once sign the whole PC out (F20 to F22).
pub fn lock() -> Result<Lock, String> {
    Lock::take(win::START, secs(180))
        .map_err(|e| format!("{SLOW}another Studio has been starting for 3 minutes: {e}"))
}

/// The number of the new Studio that writes this log. 99 of 100 are on the link 9 s after their sign-in. Is ours not, another helper looks: one
/// was deaf from its birth and saw no Studio for minutes, while all others did (F316).
fn our_number(
    link: &mut Arc<Link>,
    log: &mut Log,
    window: bool,
    others: &[String],
    lives: impl Fn() -> bool,
    anew: impl Fn() -> Result<Arc<Link>, String>,
) -> Result<String, String> {
    let patience = secs(if cfg!(test) { 0 } else { 10 });
    let (end, mut late) = (Instant::now() + secs(60), Instant::now() + patience);
    while Instant::now() < end && lives() {
        if let Some(id) = whose(link, log, window, others)? {
            return Ok(id);
        }
        if Instant::now() > late {
            if !window && whose(link, log, true, others)?.is_some() {
                return Err(ONLY_WINDOW.into());
            }
            (*link, late) = (anew()?, Instant::now() + patience);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    if !lives() {
        return Err("Studio has ended".into());
    }
    Err(NOT_THERE.into())
}
const NOT_THERE: &str = "not on the link";
/// Why a Studio that is signed in never came on the link. Another account signs in within 2 s, too (F363). One that took so much longer had no
/// room on the PC, and the owner must not be sent to his login for that (F400).
fn not_there(took: Duration) -> String {
    if took > secs(30) {
        let s = took.as_secs();
        return format!(
            "{SLOW}Studio took {s} s to sign in and then did not answer. The PC is very full. kit starts another one"
        );
    }
    format!(
        "{HIS_TURN}: most likely it is signed in as another account than before, and there Studio's own link is switched off. Sign in as before, \
         or switch it on: Assistant > ... > Manage MCP Servers > Enable Studio as MCP server"
    )
}

fn slow(what: &str) -> String {
    format!(
        "{SLOW}Studio {what}. The PC is very full. kit leaves it alone until it has signed in, then tries again"
    )
}

/// Which of the new numbers has the Studio that writes this log? Nothing says it (F250), and those of strangers must not be harmed: one that
/// is told to open a file that does not exist loses its number (F297). So each gets many small questions at once. The log of the asked
/// one has them all within a millisecond, any other only what goes to everybody: one message for each list that somebody asks for (F300).
/// On a full PC a log may come so late that the next one is being asked already: ours is only who hears them twice.
fn whose(
    link: &Link,
    log: &mut Log,
    window: bool,
    others: &[String],
) -> Result<Option<String>, String> {
    const MANY: usize = 20; // it answers one in each frame, so they hold up the first place by 0.7 s; fewer could be lists of others (F339)
    let new: Vec<_> =
        numbers(link, window)?.into_iter().filter(|id| !others.contains(id)).collect();
    // Another kit that asks for our number at this moment would be counted, too
    let _one =
        Lock::take(win::WHOSE, secs(30)).map_err(|e| format!("another kit is asking: {e}"))?;
    for id in new {
        let mut hears = || {
            log.more();
            for _ in 0..MANY {
                link.send("get_studio_state", json!({"studio_id": id}))?;
            }
            let (mut heard, end) = (0, Instant::now() + Duration::from_millis(300));
            while heard < MANY && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(5));
                heard += log.more().iter().filter(|l| **l == Line::Message).count();
            }
            Ok::<_, String>(heard >= MANY)
        };
        if hears()? && hears()? {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// The empty Studios on the link, all of the PC, with a `window` or without. A place that is open has a number of its own.
fn numbers(link: &Link, window: bool) -> Result<Vec<String>, String> {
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
    let all = v["studios"].as_array().or(v.as_array()).into_iter().flatten();
    let empty = |s: &&Value| {
        (s["headless"] != true) == window && s.to_string().to_lowercase().contains("not open")
    };
    Ok(all.filter(empty).filter_map(|s| Some(s["id"].as_str()?.to_string())).collect())
}

pub fn local() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default()
}

/// Studio's logs that were born after `since`. Only birth: size and last change in `DirEntry` stay old while a program writes.
pub fn logs_since(since: SystemTime) -> impl Iterator<Item = PathBuf> {
    let files = fs::read_dir(local().join("Roblox").join("logs")).into_iter().flatten().flatten();
    let young = move |f: &fs::DirEntry| f.metadata().and_then(|m| m.created()).ok() >= Some(since);
    let studios = files.filter(|f| f.file_name().to_string_lossy().contains("Studio"));
    studios.filter(young).map(|f| f.path())
}

pub fn head(path: &Path) -> String {
    let mut b = vec![];
    let _ = fs::File::open(path).and_then(|f| f.take(1 << 21).read_to_end(&mut b));
    String::from_utf8_lossy(&b).into_owned()
}

/// So long after its birth a Studio no longer signs in, whatever its log says.
pub const SIGN_IN: Duration = Duration::from_secs(15 * 60);

/// Studio writes its own number into its log, a second after it was born.
pub fn is_of(log: &str, pid: u32) -> bool {
    log.contains(&format!("for process '{pid}'"))
}

/// The log of the Studio that we have just started. When Roblox is slow, it names itself only after 64 s and signs in the second after.
fn our_log(program: &Program, born: SystemTime) -> Option<PathBuf> {
    let end = Instant::now() + secs(80);
    loop {
        let over = Instant::now() > end || !program.lives(); // first this: one that has ended at once has a log, too
        let log = logs_since(born - secs(1)).find(|l| is_of(&head(l), program.pid));
        if log.is_some() || over {
            return log;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn nobody() -> String {
    format!(
        "{HIS_TURN}: nobody is signed in there. Open it and sign in: the jobs that wait then go on by themselves"
    )
}

/// Why it has ended at its start, by its own last words: nobody is signed in (F363), or Roblox does not let one more run (F328), and our
/// switch for that is of no more use.
fn last_words(log: &Path) -> Option<String> {
    let text = fs::read(log).ok()?;
    let text = String::from_utf8_lossy(&text);
    if text.contains("no user is signed in") {
        return Some(nobody());
    }
    let n: usize = text.rsplit_once("Running instance count at launch ")?.1.trim().parse().ok()?;
    Some(format!("{TOO_MANY} {} Studios run on this PC", n.saturating_sub(1)))
}

/// So many Studios Roblox lets run on this PC, whoever started them, before the next one ends itself: 12, and 2,000 MB for each (F349).
/// shortcut: both numbers are Roblox's of today; look at the owner's own log when his Studio ends at its start.
pub fn his_most() -> usize {
    ((win::installed() * 1024.0 / 2000.0) as usize).min(12)
}

fn age(born: SystemTime) -> Duration {
    born.elapsed().unwrap_or_default()
}

/// Nobody ends a Studio that signs in: the login of the whole PC could go with it (F24). So this one waits, alone and in no list, until
/// its line is there, or its login page, or it is too old for that.
fn aside<T: Send + 'static>(
    pid: u32,
    born: SystemTime,
    studio: T,
    lives: fn(&T) -> bool,
    end: fn(&T),
) {
    ASIDE.fetch_add(1, Ordering::Relaxed);
    let through = move || {
        let is =
            |l: String| is_of(&l, pid) && [SIGNED_IN, SIGNED_OUT].iter().any(|w| l.contains(w));
        logs_since(born - secs(1)).any(|l| is(head(&l)))
    };
    std::thread::spawn(move || {
        while lives(&studio) && age(born) < SIGN_IN && !through() {
            std::thread::sleep(secs(1));
        }
        end(&studio);
        ASIDE.fetch_sub(1, Ordering::Relaxed);
    });
}

static ASIDE: AtomicUsize = AtomicUsize::new(0);
/// So many seconds our last start needed until it was signed in; 300 when it was waited for in vain.
pub static TOOK: AtomicU64 = AtomicU64::new(0);
/// So many Studios in a row were started and did not come up. The hub starts ever fewer then: `State::rest`.
pub static FAILED: AtomicU32 = AtomicU32::new(0);

/// Each start leaves one more Studio aside while Roblox does not answer, and nobody may end them: at three it is enough.
fn few_aside() -> Result<(), String> {
    match ASIDE.load(Ordering::Relaxed) {
        0..3 => Ok(()),
        n => Err(format!(
            "{SLOW}{n} Studios are stuck in their sign-in; no other starts until one is through"
        )),
    }
}

/// Is one of these Studios in the middle of its sign-in: a young one whose log has not the line, or that has no log yet?
/// One without a log signs in later, however old it is: when Roblox does not answer it writes its number after 64 s (4 of 4 on 23 Dec), on a
/// full PC after 314 s. Three such were let start side by side, woke in the same second, and the PC was signed out (F401).
fn signs_in(studios: &[(u32, SystemTime)], logs: &[(SystemTime, String)]) -> bool {
    lacks(&[SIGNED_IN], studios, logs)
}

/// Is one of them young, and has none of these words in its log?
fn lacks(words: &[&str], studios: &[(u32, SystemTime)], logs: &[(SystemTime, String)]) -> bool {
    studios.iter().filter(|(_, born)| age(*born) < SIGN_IN).any(|(pid, born)| {
        // Windows gives a number out again: a log from before its birth is another one's
        let log = logs.iter().find(|(made, l)| *made + secs(1) >= *born && is_of(l, *pid));
        !log.is_some_and(|(_, l)| words.iter().any(|w| l.contains(w)))
    })
}

/// Comes back when none of these Studios of ours is in its sign-in, so that they may be ended. One at its login page is not: nobody types there.
pub fn all_through(ours: &Program) {
    let studios = || {
        let pids = ours.pids(); // its web helpers are in it, too
        let mut all = young();
        all.retain(|(pid, _)| pids.contains(pid));
        all
    };
    while lacks(&[SIGNED_IN, SIGNED_OUT], &studios(), &logs()) {
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The Studios of this PC, and when each was born.
fn young() -> Vec<(u32, SystemTime)> {
    let all = programs("RobloxStudioBeta").into_iter();
    all.filter_map(|(pid, _)| Some((pid, win::born(pid)?))).collect()
}

fn logs() -> Vec<(SystemTime, String)> {
    let all = logs_since(SystemTime::now() - SIGN_IN);
    all.filter_map(|l| Some((l.metadata().ok()?.created().ok()?, head(&l)))).collect()
}

pub fn all_signed_in(limit: Duration) -> Result<(), String> {
    let end = Instant::now() + limit;
    while signs_in(&young(), &logs()) {
        if Instant::now() > end {
            return Err(format!(
                "{SLOW}another Studio on this PC has not signed in yet, so no other may start. The PC is very full, or somebody signs in there by hand"
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

pub fn programs(name: &str) -> Vec<(u32, PathBuf)> {
    let is = |p: &Path| p.file_stem().is_some_and(|n| n.eq_ignore_ascii_case(name));
    win::programs().into_iter().filter(|(_, p)| is(p)).collect()
}

/// Our copy of a place, and the lock that Studio lays beside it.
pub fn away(file: &Path) {
    let _ = fs::remove_file(file);
    let _ = fs::remove_file(format!("{}.lock", file.display()));
}

/// Two marks beside our folder of a Studio: it came with a window though we had asked for none, and it has come without one.
fn only_window(folder: &Path) -> PathBuf {
    folder.with_extension("window")
}
fn works(folder: &Path) -> PathBuf {
    folder.with_extension("works")
}

/// When a program or a mark was written.
fn time(file: &Path) -> Option<SystemTime> {
    file.metadata().and_then(|m| m.modified()).ok()
}

/// The newest of these Studios. Behind all others stands one that Roblox is still unpacking: `AppSettings.xml` came last, 3 to 5 s after the
/// program. Before it stand those that came with a window, the one whose last try is longest ago first: a sign-in with another account brings
/// the version that Roblox has for that one, and on 25 Dec it was one that knows nothing of `--headless` (F364).
fn newest(versions: impl Iterator<Item = PathBuf>, ours: &Path) -> Option<PathBuf> {
    let whole = |d: &Path| d.join("AppSettings.xml").exists();
    let failed = |d: &Path| time(&only_window(&ours.join(d.file_name().unwrap_or_default())));
    let key = |d: &Path| Some((whole(d), Reverse(failed(d)), time(&d.join(STUDIO))?));
    let all = versions.filter_map(|d| Some((key(&d)?, d)));
    all.max_by_key(|(key, _)| *key).map(|(_, d)| d)
}

/// A start and the sweep never work on our folders at the same time: each failed on the links that the other had just made (25 Dec).
static FOLDERS: Mutex<()> = Mutex::new(());

/// Our own folder of the newest Studio on this PC: hard links, so it takes no space, and what runs from here is ours. Roblox may have taken
/// away the last one that runs without a window: then it still lies here. Tests with more `players` have a second one: its switches count for
/// every Studio that runs from it.
pub fn folder(home: &Home, players: bool) -> Result<PathBuf, String> {
    let _one = FOLDERS.lock();
    ready(home, &local(), players)
}

/// Lies among the versions in our folder, and holds the same ones again.
const PLAYERS: &str = "players";

/// `pc`: `%LOCALAPPDATA%`, where the owner's own Studio lies, too.
fn ready(home: &Home, pc: &Path, players: bool) -> Result<PathBuf, String> {
    let (ours, roblox) = (home.dir.join("studio"), pc.join("Roblox"));
    let all = |d: &Path| fs::read_dir(d).into_iter().flatten().flatten().map(|d| d.path());
    let his = || all(&roblox.join("Versions"));
    let kept = all(&ours).filter(|d| works(d).exists());
    let from =
        newest(kept.chain(his()), &ours).ok_or("Roblox Studio is not installed on this PC")?;
    let to = if players { ours.join(PLAYERS) } else { ours.clone() };
    let to = to.join(from.file_name().unwrap_or_default());
    let no = |e: std::io::Error| format!("{} can not be made: {e}", to.display());
    let file = to.join("ClientSettings").join("ClientAppSettings.json");
    let theirs = roblox.join("ClientSettings").join("StudioAppSettings.json");
    let theirs = fs::read(theirs).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let switches = switches(&theirs.unwrap_or_default(), players);
    if home.dir == pc.join(INSTALLED) {
        his().for_each(|d| drop(guard(&d, &ours, &switches))); // a file that can not be changed just now: at the next start of a Studio
    }
    // It is written last, so where it is right the whole folder is
    if fs::read_to_string(&file).ok().as_ref() != Some(&switches) {
        mirror(&from, &to)
            .and_then(|()| fs::create_dir_all(to.join("ClientSettings")))
            .and_then(|()| fs::write(&file, &switches))
            .map_err(no)?;
    }
    // Folders of an older kit have it. One that is at work can not go: then nothing starts beside it
    match fs::remove_file(to.join(UPDATER)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(no(e)),
        _ => Ok(to),
    }
}

/// Puts `HIS` into the settings of one version of the owner's own Studio: each update brings a folder without them. They count from its next start.
/// Only a version that has come up here, asked to come without a window, gets them. What he or somebody else has written there stays.
fn guard(his: &Path, ours: &Path, switches: &str) -> std::io::Result<()> {
    let our = ours.join(his.file_name().unwrap_or_default());
    let whole = [STUDIO, "AppSettings.xml"].iter().all(|f| his.join(f).exists());
    if his.extension().is_some() || !whole || !(works(&our).exists() || only_window(&our).exists())
    {
        return Ok(());
    }
    let dir = his.join("ClientSettings");
    let file = dir.join("ClientAppSettings.json");
    let old = match fs::read(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        old => Some(old?),
    };
    let mut all: serde_json::Map<String, Value> =
        old.as_ref().map_or(Ok(Default::default()), |t| serde_json::from_slice(t))?;
    let (before, right): (_, Value) = (all.len(), serde_json::from_str(switches)?);
    for name in HIS {
        all.entry(name).or_insert(right[name].clone());
    }
    if all.len() == before {
        return Ok(());
    }
    let _ = fs::create_dir(&dir); // only this one: his version may be gone by now
    save::put(&file, old.as_deref(), format!("{:#}", Value::from(all)).as_bytes())
}

/// Not in our folders: while another account was signed in, a Studio of ours ran it, put the public version on this PC and in the place of
/// the owner's (25 Dec, F364). Without it Studio updates nothing, by its own word.
const UPDATER: &str = "RobloxStudioInstaller.exe";

/// 23,000 links: eight at a time took 4 to 6 s where one after the other took 8 to 20, and the first job of a new Studio waits for them.
fn mirror(from: &Path, to: &Path) -> std::io::Result<()> {
    let (mut links, mut folders) = (vec![], vec![(from.to_path_buf(), to.to_path_buf())]);
    while let Some((from, to)) = folders.pop() {
        fs::create_dir_all(&to)?;
        for f in fs::read_dir(from)? {
            let f = f?;
            let goal = to.join(f.file_name());
            if !f.file_type()?.is_dir() {
                if f.file_name() != UPDATER {
                    links.push((f.path(), goal));
                }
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

/// Our folders of older Studios: their hard links would keep the 1 to 2 GB of a version that Roblox has long taken away. Not before the
/// newest has run without a window: until then an older one may be the only one that does.
pub fn old_versions(home: &Home) {
    let _one = FOLDERS.lock();
    let Some(newest) = ready(home, &local(), false).ok().filter(|f| works(f).exists()) else {
        return;
    };
    let old = old(&home.dir.join("studio"), &newest);
    let runs = if old.is_empty() { return } else { win::programs() };
    for dir in old.into_iter().filter(|d| !runs.iter().any(|(_, p)| p.starts_with(d))) {
        let _ = fs::remove_dir_all(dir);
    }
}

/// Only what is called like a version of Studio: whatever else lies there is not ours to take away.
fn old(ours: &Path, newest: &Path) -> Vec<PathBuf> {
    let all = |d: &Path| fs::read_dir(d).into_iter().flatten().flatten();
    let dirs = all(ours).chain(all(&ours.join(PLAYERS)));
    let dirs = dirs.filter(|d| d.file_name().to_string_lossy().starts_with("version-"));
    dirs.map(|d| d.path()).filter(|d| d.is_dir() && older(d, newest)).collect()
}

/// Never a newer one: it came with a window today, and is the right one again when the owner is signed in as always.
fn older(dir: &Path, newest: &Path) -> bool {
    time(&dir.join(STUDIO)) < time(&newest.join(STUDIO))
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
            aside(*pid, born, left, |l| l.lives(), |l| l.end());
        }
    }
    let (host, helpers) = (win::listener(link::PORT), programs("StudioMCP"));
    let idle = |h: &&(u32, PathBuf)| studios.is_empty() || host.is_some_and(|host| host != h.0);
    let old = helpers.iter().filter(ours).filter(idle);
    old.filter_map(|h| win::Left::hold(h.0)).for_each(|h| h.end());
    let _ = fs::remove_dir_all(home.dir.join("open"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Red when a full PC sends the owner to his login: on 27 Dec a Studio of the right account needed 70 s, and kit asked him to sign in.
    #[test]
    fn a_slow_studio_is_no_matter_of_the_login() {
        assert!(not_there(secs(2)).starts_with(HIS_TURN));
        let full = not_there(secs(71));
        assert!(full.starts_with("a slow start: Studio took 71 s") && !full.contains("ign in as"));
    }

    /// Red when a stranger's Studio gets more than the harmless question, or when a message that goes to all is taken for ours.
    #[test]
    fn our_number_is_found_and_no_stranger_is_harmed() {
        let path = std::env::temp_dir().join(format!("kit-test-whose-{}", std::process::id()));
        let ours = fs::File::create(&path).unwrap();
        let mut log = Log::follow(&path, 0).unwrap();
        let late = ours.try_clone().unwrap(); // the same place in the file
        let with_window = ours.try_clone().unwrap();
        let (tell, asked) = std::sync::mpsc::channel();
        let busy = std::cell::Cell::new(true);
        let one = |id| json!({"id": id, "headless": true, "state": "Place is not open"});
        const LINE: &str = "2026-12-23T15:41:36.372Z,0.372715,647c,7 [DFLog::WebSocketTrace] ws: 1 received type: 2";
        let link = Link::stand_in(move |tool, args| {
            if busy.replace(false) {
                return "the link refuses: Request timeout".into(); // some Studio was slow: that is nobody's end
            }
            let id = args["studio_id"].as_str().unwrap_or_default().to_string();
            if ["", "ours", "window"].contains(&&*id) {
                writeln!(&ours, "{LINE}").unwrap();
            }
            tell.send((id, tool.to_string())).unwrap();
            let mut all = ["old", "stranger", "ours", "window"].map(one);
            all[3]["headless"] = Value::Null; // so says one with a window: the owner's start page, or ours
            json!({"studios": all}).to_string()
        });
        assert_eq!(whose(&link, &mut log, false, &["old".into()]), Ok(Some("ours".into())));
        assert_eq!(whose(&link, &mut log, false, &["old".into(), "ours".into()]), Ok(None));
        let asked: Vec<_> = asked.try_iter().filter(|(id, _)| !id.is_empty()).collect();
        assert!(asked.iter().all(|(_, tool)| tool == "get_studio_state"));
        assert!(!asked.iter().any(|(id, _)| id == "old" || id == "window"));
        assert!(asked.iter().any(|(id, _)| id == "stranger"));
        assert_eq!(whose(&link, &mut log, true, &["old".into()]), Ok(Some("window".into())));

        // Ours is slow, and its log shows the questions only while the next one is asked: that one is not ours
        let held = std::cell::Cell::new(0);
        let slow = Link::stand_in(move |_, args| {
            match args["studio_id"].as_str() {
                Some("ours") => held.set(held.get() + 1),
                Some(_) => (0..held.take()).for_each(|_| writeln!(&late, "{LINE}").unwrap()),
                None => {}
            }
            let all = ["ours", "stranger"].map(one);
            json!({"studios": all}).to_string()
        });
        assert_eq!(whose(&slow, &mut log, false, &[]), Ok(None));

        // A helper that sees no Studio is not kept: nothing would ever start again
        let deaf = |_: &str, _: &Value| "No Roblox Studio instances are connected.".to_string();
        let (mut deaf, link) = (Arc::new(Link::stand_in(deaf)), std::cell::Cell::new(Some(link)));
        let anew = || link.take().map(Arc::new).ok_or("one new helper is enough".to_string());
        let found = our_number(&mut deaf, &mut log, false, &["old".into()], || true, anew);
        assert_eq!(found, Ok("ours".into()));

        // Started without a window, and on the link as one that has one: another helper would see nothing else, and kit tried for ever
        let link = Link::stand_in(move |_, args| {
            if args["studio_id"].as_str().is_none_or(|id| id == "ours") {
                writeln!(&with_window, "{LINE}").unwrap();
            }
            let mut all = ["old", "ours"].map(one);
            all[1]["headless"] = Value::Null;
            json!({"studios": all}).to_string()
        });
        let anew = || Err("a new helper does not change that".to_string());
        let others = ["old".to_string()];
        let found = our_number(&mut Arc::new(link), &mut log, false, &others, || true, anew);
        assert_eq!(found, Err(ONLY_WINDOW.into()));
        let _ = fs::remove_file(path);
    }

    /// Red when kit stays with a Studio that can not run without a window while another one lies there (25 Dec: no job ran for hours), or finds
    /// none at all when it is the only one.
    #[test]
    fn a_studio_that_only_runs_with_a_window_is_the_last_choice() {
        let dir = std::env::temp_dir().join(format!("kit-test-versions-{}", std::process::id()));
        let versions = ["version-1", "version-2"].map(|v| dir.join(v));
        for (hours, v) in versions.iter().enumerate() {
            fs::create_dir_all(v).unwrap();
            let born = SystemTime::now() + secs(3600 * hours as u64);
            fs::File::create(v.join(STUDIO)).unwrap().set_modified(born).unwrap();
        }
        let ours = dir.join("ours");
        fs::create_dir_all(&ours).unwrap();
        let takes = || newest(versions.iter().cloned(), &ours).unwrap();
        assert_eq!(takes(), versions[1], "the newest");
        assert!(older(&versions[0], &versions[1]) && !older(&versions[1], &versions[0]));
        // Red when the sweep takes the copy that tests with two players run from, or leaves an old one: 23,000 links each
        for v in ["players/version-1", "players/version-2"] {
            fs::create_dir_all(dir.join(v)).unwrap();
            fs::hard_link(dir.join(&v[8..]).join(STUDIO), dir.join(v).join(STUDIO)).unwrap();
        }
        let mut gone = old(&dir, &versions[1]);
        gone.sort();
        assert_eq!(
            gone,
            [dir.join("players/version-1"), versions[0].clone()],
            "nor what is no version"
        );
        for (v, next) in [(0, 0), (1, 1)] {
            fs::write(versions[v].join("AppSettings.xml"), "").unwrap();
            assert_eq!(takes(), versions[next], "not the one that Roblox is still unpacking");
        }
        fs::write(only_window(&ours.join("version-2")), ONLY_WINDOW).unwrap();
        assert_eq!(takes(), versions[0]);
        for (v, next) in [("version-1", 1), ("version-2", 0), ("version-1", 1)] {
            std::thread::sleep(Duration::from_millis(30));
            fs::write(only_window(&ours.join(v)), ONLY_WINDOW).unwrap();
            assert_eq!(takes(), versions[next], "all came with a window: in turn");
        }
        let _ = fs::remove_dir_all(dir);
    }

    /// Red when an update of Studio leaves the owner's own without the four, when a trial of ours changes it, when kit overrules him, writes over a
    /// file it can not read, or gives them to a version that has never come up here, is still being unpacked, or is only a copy of his.
    #[test]
    fn the_owners_studio_gets_only_what_is_missing() {
        let pc = std::env::temp_dir().join(format!("kit-test-his-{}", std::process::id()));
        let _ = fs::remove_dir_all(&pc);
        let versions = pc.join("Roblox").join("Versions");
        let all = ["version-1", "version-2", "version-3", "version-4", "version-1.old"];
        for v in all {
            fs::create_dir_all(versions.join(v)).unwrap();
            fs::write(versions.join(v).join(STUDIO), "").unwrap();
            fs::write(versions.join(v).join("AppSettings.xml"), "").unwrap();
        }
        fs::remove_file(versions.join("version-4").join("AppSettings.xml")).unwrap();
        let [trial, home] =
            ["trial", INSTALLED].map(|d| Home::at(pc.join(d)).expect("a home of its own"));
        let file = |v: &str| versions.join(v).join("ClientSettings").join("ClientAppSettings.json");
        let run = |home: &Home| {
            for mark in ["version-1.works", "version-2.window", "version-4.works"] {
                fs::write(home.dir.join("studio").join(mark), "").unwrap();
            }
            ready(home, &pc, false).unwrap();
            all.map(|v| fs::read_to_string(file(v)).ok())
        };
        let read = |text: &Option<String>| -> Value {
            serde_json::from_str(text.as_ref().expect("it has a file")).unwrap()
        };
        assert_eq!(run(&trial), [const { None }; 5], "a trial leaves his alone");
        let mut four = json!({"FFlagTexturePackShadowUploadPropertySets": "False", "FIntTexturePackShadowUploadPropertySetsHundredthPercent": "0",
            "FFlagRbxStorageSessionScopedSqliteCache": "True", "DFIntRbxStorageNumSessionScopedDataRemovedPerIter": "0"});
        let [one, two, never, half, copy] = run(&home);
        assert_eq!([read(&one), read(&two)], [four.clone(), four.clone()]);
        assert_eq!([never, half, copy], [const { None }; 3]);
        let his = json!({"FFlagRbxStorageSessionScopedSqliteCache": "False", "FFlagOfHis": "True"});
        fs::write(file("version-1"), his.to_string()).unwrap();
        fs::write(file("version-2"), "{ half").unwrap();
        let [one, two, ..] = run(&home);
        four["FFlagRbxStorageSessionScopedSqliteCache"] = "False".into();
        four["FFlagOfHis"] = "True".into();
        assert_eq!(read(&one), four, "his word stands");
        assert_eq!(two.unwrap(), "{ half");
        let _ = fs::remove_dir_all(pc);
    }

    /// Red when our copy no longer brings the early access along once Roblox does not send it (25 Dec: no job ran), or when it overrules Roblox.
    #[test]
    fn the_early_access_comes_from_roblox_or_from_us() {
        let ours =
            |theirs: Value| -> Value { serde_json::from_str(&switches(&theirs, false)).unwrap() };
        let without = ours(json!({"FFlagStudioTray": "True"}));
        assert_eq!(without["FFlagStudioHeadlessLaunch"], "True");
        assert_eq!(without["FFlagOffscreenRenderingEnabled"], "True");
        assert_eq!(without["FStringDisableOTAForPlugins"], "Assistant");
        for word in ["True", "False"] {
            let sent = json!({"FFlagStudioHeadlessLaunch": word});
            for theirs in [sent.clone(), json!({"applicationSettings": sent})] {
                assert!(ours(theirs)["FFlagStudioHeadlessLaunch"].is_null());
            }
        }
    }

    /// Red when a test with one player loses panels, too, or when our list drives out the names that Roblox has on it.
    #[test]
    fn only_tests_with_more_players_go_without_the_panels() {
        let list = |theirs: Value, players| -> Value {
            serde_json::from_str::<Value>(&switches(&theirs, players)).unwrap()[SHUT].take()
        };
        let theirs = json!({"applicationSettings": {SHUT: "Flipbook.rbxm,SuperTemplate.rbxm"}});
        let ours = list(theirs.clone(), true);
        let ours: Vec<_> = ours.as_str().unwrap().split(',').collect();
        assert_eq!(ours[..3], ["Flipbook.rbxm", "SuperTemplate.rbxm", "ActivityFeed.rbxm"]);
        assert!(ours.len() == 42 && ours.iter().all(|n| n.ends_with(".rbxm") && !n.contains(' ')));
        assert!(!ours.iter().any(|n| n.starts_with("Assistant") || n.starts_with("Notifications")));
        assert!(list(theirs, false).is_null() && list(json!({}), true).is_null());
    }

    /// Red when a Studio that ends at its start leaves the owner without the reason: only he can sign in.
    #[test]
    fn a_studio_that_ends_at_its_start_says_why() {
        let path = std::env::temp_dir().join(format!("kit-test-words-{}", std::process::id()));
        let says = |text: &str| {
            fs::write(&path, format!("2026-12-25T16:48:18.721Z,3.1,8a1,6 {text}\n")).unwrap();
            last_words(&path).unwrap_or_default()
        };
        let nobody = "[FLog::LoginController] no user is signed in, so this headless launch can't continue. Sign in first by opening Roblox Studio";
        assert!(says(nobody).starts_with(HIS_TURN));
        let many = says("[FLog::SystemCheck] Running instance count at launch 13");
        assert_eq!(many, format!("{TOO_MANY} 12 Studios run on this PC"));
        assert_eq!(says("[FLog::StudioKeyEvents] login (automatic) [start]"), "");
        let _ = fs::remove_file(path);
    }

    /// Red when a picture is given up although files still come in or its game is only slow, when kit waits 10 s because of a lamp that moves,
    /// or when a film shows a thing half loaded that a job has just put into the game.
    #[test]
    fn a_picture_is_late_when_no_file_comes_in_any_more() {
        let run = |comes: usize, left: &[u64], steps, known| {
            let (mut asked, mut waited, mut looks) = (0, 0, left.iter().copied());
            let came = |limit: Duration| {
                (asked, waited) = (asked + 1, waited + limit.as_millis());
                (asked == comes).then_some("picture")
            };
            let got = late(came, || looks.next().map(|n| (n, 0.5)), (steps, 24, 0), known);
            (got.map_err(|last| last.map(|l| l.0)), waited)
        };
        assert_eq!(run(2, &[0], 5, 0), (Ok("picture"), 1000));
        assert_eq!(run(99, &[0; 9], 5, 0), (Err(Some(0)), 2500), "the first of a game: a lamp");
        assert_eq!(run(99, &[0; 9], 1, 0), (Err(Some(0)), 500), "a later one: a lamp");
        assert_eq!(run(99, &[0; 9], 0, 0), (Err(Some(0)), 0), "one hangs already");
        assert_eq!(run(99, &[1; 9], 0, 1), (Err(Some(1)), 0), "a file that never comes");
        assert_eq!(run(99, &[1; 9], 1, 0), (Err(Some(1)), 3000), "it is new: does it come?");
        assert_eq!(run(99, &[3, 2, 1, 1, 0], 0, 0), (Err(Some(0)), 2000), "three new ones");
        let falls: Vec<u64> = (0..30).rev().collect();
        assert_eq!(run(20, &falls, 5, 0), (Ok("picture"), 10_000), "a big map loads");
        assert_eq!(run(99, &[], 5, 0), (Err(None), 500), "the game does not answer");

        let mut asked = 0;
        let came = |_| {
            asked += 1;
            (asked == 5).then_some("picture")
        };
        let look = || {
            std::thread::sleep(Duration::from_millis(20));
            Some((0, 0.5))
        };
        assert_eq!(late(came, look, (1, 24, 10), 0), Ok("picture"), "its frames are long");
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
        assert!(signs_in(&[(7, ago(314))], &[]), "the PC is full: it signs in later");
        assert!(!signs_in(&[(7, ago(16 * 60))], &[]), "it never will");
        assert!(!signs_in(&[(7, ago(3))], std::slice::from_ref(&signed)));
        assert!(!signs_in(&[(7, ago(16 * 60))], std::slice::from_ref(&signs)));
        // Players' copies on a PC that is signed out: they end at once, and hold up nobody for 15 minutes
        let (copies, page) = ([(7, ago(3)), (5, ago(3))], (ago(2), log(5, SIGNED_OUT)));
        let through = |logs: &[_]| !lacks(&[SIGNED_IN, SIGNED_OUT], &copies, logs);
        assert!(through(&[signed.clone(), page.clone()]) && !through(&[signs.clone(), page]));
        assert!(signs_in(&copies[1..], &[(ago(2), log(5, SIGNED_OUT))]), "his own: he types there");

        // The same for the end: nothing until the line is there
        let dir = std::env::temp_dir().join(format!("kit-test-aside-{}", std::process::id()));
        let logs = dir.join("Roblox").join("logs");
        fs::create_dir_all(&logs).unwrap();
        unsafe { std::env::set_var("LOCALAPPDATA", &dir) }; // nobody else reads it in the tests
        let (tell, ended) = std::sync::mpsc::channel();
        assert!(few_aside().is_ok());
        aside(8, ago(14 * 60), (), |_| true, |_| ());
        aside(9, ago(14 * 60), (), |_| true, |_| ());
        assert!(few_aside().is_ok(), "one hung Studio, or two, stop nobody");
        aside(6, SystemTime::now(), (), |_| false, |_| ());
        let soon = || {
            let passed = |_| {
                std::thread::sleep(Duration::from_millis(50)); // on a full PC a thread may start late
                few_aside().is_ok()
            };
            (0..200).any(passed)
        };
        assert!(soon(), "one that has ended by itself does not count");
        aside(7, SystemTime::now(), tell, |_| true, |tell| tell.send(()).unwrap());
        assert!(few_aside().unwrap_err().starts_with(SLOW));
        fs::write(logs.join("1_Studio_last.log"), signs.1).unwrap();
        assert!(ended.recv_timeout(Duration::from_millis(1500)).is_err(), "ended in its sign-in");
        fs::write(logs.join("1_Studio_last.log"), signed.1).unwrap();
        assert!(ended.recv_timeout(secs(5)).is_ok());
        assert!(soon(), "one is through");

        let (tell, ended) = std::sync::mpsc::channel();
        aside(5, SystemTime::now(), tell, |_| true, |tell| tell.send(()).unwrap());
        fs::write(logs.join("2_Studio_last.log"), log(5, SIGNED_OUT)).unwrap();
        assert!(ended.recv_timeout(secs(5)).is_ok(), "nobody signs in at its login page");
        let _ = fs::remove_dir_all(dir);
    }

    /// Red when reusing a hard-linked copy still reads the open file, when a changed place is reused, or when a new file under the same path
    /// (same length, other bytes) is taken for the old one.
    #[test]
    fn a_hard_linked_copy_is_known_without_reading_it() {
        let dir = std::env::temp_dir().join(format!("kit-test-same-place-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let [a, b, open, other] =
            ["a.rbxl", "b.rbxl", "open.rbxl", "other.rbxl"].map(|f| dir.join(f));
        fs::write(&a, "old place bytes!").unwrap();
        fs::hard_link(&a, &b).unwrap();
        fs::copy(&a, &open).unwrap();

        // Hard-linked copy matches via `p.from` even if `p.file` is absent (proves 0 bytes read from `p.file`).
        let no_open = Place { file: dir.join("missing.rbxl"), from: a.clone(), ..Place::default() };
        assert!(no_open.same(&b), "hard link must match without reading the open copy");
        assert!(!Place { changed: true, ..no_open }.same(&b), "a changed place is never reused");

        // A file overwritten or replaced under the same path (same length, other bytes) is never taken for the old one.
        let p = Place { file: open.clone(), from: a.clone(), ..Place::default() };
        fs::write(&a, "new place bytes!").unwrap();
        assert!(!p.same(&a), "same path overwritten in place");
        assert!(!p.same(&dir.join(".").join("a.rbxl")), "equivalent path overwritten in place");
        fs::write(&other, "3rd place bytes!").unwrap();
        fs::rename(&other, &a).unwrap();
        assert!(!p.same(&a), "same path replaced by rename");

        // When `p.from` was swept away, fallback to `p.file` still recognises the same bytes.
        fs::remove_file(&a).unwrap();
        fs::write(&b, "old place bytes!").unwrap();
        assert!(p.same(&b), "fallback to open copy when p.from is gone");
        let _ = fs::remove_dir_all(dir);
    }
}
