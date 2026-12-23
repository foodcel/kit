//! Plays one job in one Studio. The hub calls `Studio::play` with the place open; `play.luau` is the half that runs inside.
//!
//! The one idea: a job is one trip. It carries all edit parts and plants the parts of the game as scripts; the game then goes through them
//! by itself and writes each answer into Studio's log, where we read it 20 to 45 ms later (F274). Only what comes from outside the game
//! (a picture) needs trips of its own: there the game waits for us.
//!
//! An answer is never a guess: every line of ours carries a random word of this try, the part's number and how many pieces it has.
//! What we can not tell from the agent's code is `Dead`, and the hub plays the job again in another Studio.

use crate::answer::{Answer, Ended, Verdict};
use crate::finish::takes_time;
use crate::folder::Folder;
use crate::input;
use crate::job::{Kind, Part, starts};
use crate::link::{SILENT, Trip};
use crate::log::Line;
use crate::studio::{Heard, Studio};
use crate::window::{self, Players};
use serde_json::{Value, json};
use std::fs;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

pub enum End {
    /// `saved`: the changed place, in the job's folder. `held`: its game goes on for a next call.
    Done { answer: Answer, saved: Option<PathBuf>, held: bool },
    /// Studio failed, not the job: play it again in another one.
    Dead(String),
}

/// Why a job ends before its last part.
enum Stop {
    /// The job is over with this verdict and reason.
    Over(Verdict, String),
    Dead(String),
}
impl From<String> for Stop {
    fn from(e: String) -> Stop {
        Stop::Dead(e)
    }
}

struct Play<'a> {
    studio: &'a mut Studio,
    job: &'a Folder,
    /// The agent's text, for the words of a part.
    text: Vec<String>,
    ear: Ear,
    /// `players=0`: the server alone. The trip into Edit that starts it goes on while the game already speaks.
    alone: bool,
    asked: Option<Trip>,
    ended: Vec<Ended>,
    saved: Option<PathBuf>,
    /// A game with more than one player runs in copies of Studio.
    players: Option<Players>,
}

/// What the game has said so far.
#[derive(Default)]
struct Ear {
    /// The random word of this try.
    name: String,
    /// So many has the agent's text.
    lines: usize,
    pieces: String,
    /// Part, word and number of pieces of the word that is being said, and how many we have.
    open: (String, usize),
    said: Vec<u8>,
    errors: Vec<String>,
    /// The next line may belong to the last of them.
    open_error: bool,
    warnings: u32,
    noise: u32,
}

enum Got {
    /// (the part's number, the word, the text)
    Word(usize, String, String),
    Answer(Value),
}

const INSIDE: &str = concat!(include_str!("input.luau"), include_str!("play.luau"));
/// The same as the module `Ours` under our scripts.
fn ours() -> String {
    quoted(&format!("return function(SIDE, N, PARTS, KEEP, START, COUNT, script) {INSIDE}\nend"))
}

impl Studio {
    /// The place is open, or the game of the job before is still held. Writes into the job's folder only.
    pub fn play(&mut self, job: &Folder, parts: &[Part]) -> End {
        let began = Instant::now();
        self.begin();
        let name = format!("KIT{:x}", RandomState::new().build_hasher().finish());
        let text = fs::read_to_string(job.path("job.luau")).unwrap_or_default();
        let text: Vec<String> = text.lines().map(String::from).collect();
        let ear = Ear { name, lines: text.len(), ..Ear::default() };
        let alone = self.is_alone()
            || parts.iter().any(|p| matches!(p.kind, Kind::Game { players: 0, .. }));
        let (asked, ended, saved, players) = (None, vec![], None, None);
        let mut play = Play { studio: self, job, text, ear, alone, asked, ended, saved, players };
        let end = play.run(parts);
        play.studio.program.part.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let _ = fs::write(job.path("prints.txt"), &play.ear.said);
        let (verdict, why) = match end {
            Ok(()) => (Verdict::Ok, String::new()),
            Err(Stop::Over(verdict, why)) => (verdict, why),
            Err(Stop::Dead(why)) => return End::Dead(why),
        };
        let why = match (alone, &why[..]) {
            (true, "") => "the server alone".into(),
            (true, _) if !why.contains("server alone") => format!("the server alone: {why}"),
            _ => why,
        };
        if let Some(e) = play.ear.errors.iter().find(|e| e.contains(OURS)) {
            return End::Dead(format!("kit's own code failed: {e}"));
        }
        let Ear { errors, warnings, noise, .. } = play.ear;
        let ms = began.elapsed().as_millis() as u64;
        let answer = Answer { verdict, why, ms, parts: play.ended, errors, warnings, noise };
        let good = verdict == Verdict::Ok;
        let held = good && parts.iter().any(|p| p.kind == Kind::Keep);
        End::Done { answer, saved: play.saved.filter(|_| good), held }
    }
}

/// These are not played: the hub does them before or behind the play.
pub fn of_the_hub(kind: &Kind) -> bool {
    takes_time(kind) || matches!(kind, Kind::Save { .. } | Kind::Keep | Kind::Game { .. })
}

impl Play<'_> {
    fn run(&mut self, parts: &[Part]) -> Result<(), Stop> {
        if let Some((line, why)) = window::misfit(parts) {
            return Err(Stop::Over(Verdict::Bad, format!("line {line}: {why}")));
        }
        if window::needed(parts) && !self.studio.has_window() {
            let why = "`size=` and more players need a Studio with a window, and this one has none";
            return Err(Stop::Dead(why.into()));
        }
        let all: Vec<(usize, &Part)> = (1..).zip(parts).collect();
        let on = self.studio.plays();
        let silent = all.iter().find(|(_, p)| p.kind == Kind::NoErrors).copied();
        let first = if on { Some(0) } else { all.iter().position(|(_, p)| starts(&p.kind)) };
        let first = first.unwrap_or(all.len());
        let (before, game) = all.split_at(first);
        let played = |list: &[(usize, &'_ Part)]| -> Vec<usize> {
            let mine = |(_, p): &&(usize, &Part)| !of_the_hub(&p.kind) && p.kind != Kind::NoErrors;
            list.iter().filter(mine).map(|(n, _)| *n).collect()
        };
        let (before, mut in_game) = (played(before), played(game));
        if in_game.is_empty() {
            // Alone, `noerrors` is a wait for the first 3 seconds of the game, and `game` one until the player is in
            let game = all.iter().find(|(_, p)| matches!(p.kind, Kind::Game { .. }));
            in_game.extend(silent.as_ref().or(game).map(|(n, _)| *n));
        }
        let plays = first < all.len() || silent.is_some();
        let scripts = if plays { self.scripts(parts, &in_game)? } else { vec![] };
        let check = Some(self.spelling(parts)).filter(|code| !code.is_empty());
        let edits = before.iter().any(|n| parts[n - 1].kind == Kind::Edit);
        let save = edits
            && parts.iter().any(|p| {
                matches!(p.kind, Kind::Save { .. } | Kind::Publish { .. } | Kind::Diff { .. })
            });

        // 1. the place, in as few trips as its pictures allow. The first one looks at the spelling of everything
        let mut trip = Edit { check, edits: vec![], save: false, scripts: vec![] };
        for n in before {
            let part = &parts[n - 1];
            match &part.kind {
                Kind::Edit => trip.edits.push((n, part)),
                _ => {
                    self.edit(parts, &mut trip)?;
                    let began = Instant::now();
                    self.shows(parts, n);
                    let said = self.outside(n, part, false)?;
                    self.over(n, part, said, began)?;
                }
            }
        }
        if save {
            trip.save = true;
            self.edit(parts, &mut trip)?;
            self.save()?;
        }
        if on {
            self.edit(parts, &mut trip)?;
            self.plant_in_game(&scripts)?;
        } else {
            trip.scripts = scripts;
            self.edit(parts, &mut trip)?;
        }
        // 2. the game
        if plays {
            self.game(parts, &in_game, on)?;
        }
        if let Some((n, part)) = silent {
            let began = Instant::now();
            let said = match self.ear.errors.first() {
                Some(e) => Err(format!("the game has logged an error: {e}")),
                None => Ok(String::new()),
            };
            self.over(n, part, said.map(|s| (s, vec![])), began)?;
        }
        Ok(())
    }

    // ------------------------------------------------------------------------------------------------ the trips into Edit

    /// Sends what has gathered, if there is something. Afterwards the trip is empty.
    fn edit(&mut self, parts: &[Part], trip: &mut Edit) -> Result<(), Stop> {
        let Edit { check, edits, save, scripts } = std::mem::take(trip);
        if check.is_none() && edits.is_empty() && !save && scripts.is_empty() {
            return Ok(());
        }
        let list = edits.iter().map(|(n, p)| {
            let (max, line, go_on) = (p.max.as_secs_f64(), p.line, p.go_on);
            format!("{{n={n},max={max},line={line},try={go_on},code={}}}", quoted(&p.code))
        });
        let check = check
            .unwrap_or_default()
            .into_iter()
            .map(|(line, code)| format!("{{{line},{}}}", quoted(&code)));
        let plant = scripts.iter().map(|[side, before, after]| {
            format!("{{\"{side}\",{},{}}}", quoted(before), quoted(after))
        });
        let web = parts.iter().any(|p| matches!(p.kind, Kind::Game { web: true, .. }));
        let code = format!(
            "local SIDE, N, PARTS, KEEP, COUNT, CHECK, PLANT, SAVE, WEB, OURS = \"Edit\", \"{}\", {{{}}}, {}, {}, {{{}}}, {{{}}}, {save}, {web}, {}\n{INSIDE}",
            self.ear.name,
            join(list),
            keeps(parts),
            u8::from(!self.alone),
            join(check),
            join(plant),
            if scripts.is_empty() { "nil".into() } else { ours() }
        );
        if !edits.is_empty() {
            self.studio.changed();
        }
        let args = json!({"datamodel_type": "Edit", "code": code, "timeout": 900});
        let mut trip = Some(self.studio.send("execute_luau", args)?);
        let list: Vec<usize> = edits.iter().map(|(n, _)| *n).collect();
        self.listen(parts, &list, &mut trip, true, 15)?;
        if self.alone && !scripts.is_empty() {
            self.studio.runs_alone();
            self.asked = trip;
            return Ok(());
        }
        while trip.is_some() {
            match self.next(Duration::from_secs(30), trip.as_mut())? {
                Some(Got::Answer(v)) => self.answered(&mut trip, &v, true)?,
                Some(Got::Word(..)) => {}
                None => return Err(self.silent(None)),
            }
        }
        Ok(())
    }

    /// All code of the job, each piece with the line it stands behind.
    fn spelling(&self, parts: &[Part]) -> Vec<(usize, String)> {
        let mut all = vec![];
        for p in parts {
            if let Kind::Server { until: Some(u) } | Kind::Client { until: Some(u) } = &p.kind {
                all.push((p.line - 1, format!("return ({u}\n)")));
            }
            if matches!(p.kind, Kind::Edit | Kind::Server { .. } | Kind::Client { .. }) {
                all.push((p.line.saturating_sub(1), p.code.clone()));
            }
        }
        all
    }

    /// The edited place goes into its private file, and from there into the job's folder. `Saved` alone proves nothing (F115).
    fn save(&mut self) -> Result<(), Stop> {
        let file = self.studio.file().ok_or("no place is open".to_string())?.to_path_buf();
        let stamp = || {
            fs::metadata(&file)
                .and_then(|m| m.modified())
                .map_err(|e| Stop::Dead(format!("{}: {e}", file.display())))
        };
        let before = stamp()?;
        let said = crate::link::text(&self.studio.tool("save_place", json!({}))?);
        if !said.contains("\"Saved\"") || stamp()? == before {
            return Err(Stop::Dead(format!("Studio did not save the place: {said}")));
        }
        let to = self.job.path("saved").with_extension(file.extension().unwrap_or_default());
        fs::copy(&file, &to).map_err(|e| Stop::Dead(format!("{}: {e}", to.display())))?;
        self.saved = Some(to);
        Ok(())
    }

    // ------------------------------------------------------------------------------------------------ the game

    /// The two scripts: our half, then each part on the line it has in the agent's text, then the start.
    fn scripts(&self, parts: &[Part], in_game: &[usize]) -> Result<Vec<[String; 3]>, Stop> {
        let count = if self.alone { 0 } else { window::game(parts).0 };
        let start = self.start() + if count > 1 { 60 } else { 0 }; // the copies come up to 15 s apart
        let list = in_game.iter().map(|n| {
            let p = &parts[n - 1];
            let (kind, seconds) = match &p.kind {
                Kind::Server { .. } => ("server", 0.0),
                Kind::Client { .. } => ("client", 0.0),
                _ if window::code(p, count).is_some() => ("client", 0.0),
                Kind::Wait { time } => ("wait", time.as_secs_f64()),
                Kind::NoErrors => ("wait", 3.0),
                Kind::Game { .. } => ("wait", 0.0),
                _ => ("out", 0.0),
            };
            // Only these wait for the character, and what the player sees comes with it (a menu game says that it spawns nobody by itself)
            let needs = ["Character", "Humanoid", "PlayerGui", "Backpack", "CurrentCamera", "onscreen"];
            let until = match &p.kind {
                Kind::Server { until: Some(u) } | Kind::Client { until: Some(u) } => u.as_str(),
                _ => "",
            };
            let stand = matches!(p.kind, Kind::Shot { .. } | Kind::Click { .. } | Kind::Type { .. } | Kind::Key { .. })
                || needs.iter().any(|w| p.code.contains(w) || until.contains(w));
            let (max, go_on) = (p.max.as_secs_f64(), p.go_on);
            format!(
                "{{n={n},kind=\"{kind}\",max={max},seconds={seconds},stand={stand},try={go_on},measure={},player={}}}",
                p.measure, p.player
            )
        });
        let (list, keep) = (join(list), keeps(parts));
        let mut both = vec![];
        for side in ["Server", "Client"].into_iter().filter(|s| !self.alone || *s == "Server") {
            let mut before = format!(
                "local KIT = require(script:WaitForChild(\"Ours\"))(\"{side}\", \"{}\", {{{list}}}, {keep}, {}, {}, script) local R, onscreen = KIT.R, KIT.INPUT.onscreen ",
                self.ear.name, start, count
            );
            if count > 1 {
                before.insert_str(0, &window::hello(side, &self.ear.name));
            }
            // A click or a key is ours, so it stands on our side of the agent's line 1
            for n in in_game.iter().filter(|_| side == "Client") {
                if let Some(code) = window::code(&parts[n - 1], count) {
                    before += &format!("KIT.F[{n}] = function() {code} end ");
                }
            }
            let (mut after, mut line) = (String::new(), 0);
            for n in in_game {
                let p = &parts[n - 1];
                let until = match (&p.kind, side) {
                    (Kind::Server { until }, "Server") | (Kind::Client { until }, "Client") => {
                        until
                    }
                    _ => continue,
                };
                after += &"\n".repeat(p.line.saturating_sub(1).saturating_sub(line));
                after += &format!("do local print = KIT.printer({n}) ");
                let mut code = p.code.trim_end_matches('\n');
                if let Some(u) = until {
                    after += &format!("KIT.UNTIL[{n}] = function() return ({u}\n) end ");
                    code = code.strip_prefix('\n').unwrap_or(code);
                }
                // Only behind a comment a line of its own: the next part may stand on the very next one
                let end = if code.contains("--") { "\nend end " } else { " end end " };
                after += &format!("KIT.F[{n}] = function(...) {code}{end}");
                line = after.matches('\n').count();
            }
            after += "\nKIT.go()";
            if before.len() + after.len() > 190_000 {
                let why = format!(
                    "the {} parts are too long together: a script in Roblox takes 200,000 letters",
                    side.to_lowercase()
                );
                return Err(Stop::Over(Verdict::Bad, why));
            }
            both.push([side.to_string(), before, after]);
        }
        Ok(both)
    }

    /// Goes on in a game that is held: the same two scripts, made while it runs. There they start at once and see what the game's own
    /// scripts see; code sent as a trip would not (F270).
    fn plant_in_game(&mut self, scripts: &[[String; 3]]) -> Result<(), Stop> {
        for [side, before, after] in scripts.iter().rev() {
            let code = format!(
                "local s, ours = Instance.new(\"Script\"), Instance.new(\"ModuleScript\") ours.Name, ours.Source, ours.Parent = \"Ours\", {}, s s.Name = \"{}{side}\" s.RunContext = Enum.RunContext.{side} s.Source = {} s.Parent = game:GetService(\"TestService\") return 42",
                ours(),
                self.ear.name,
                quoted(&format!("{before}{after}"))
            );
            self.in_game(side, &code)?;
        }
        Ok(())
    }

    /// A trip into the running game. The link reaches it a second after its first script has run; until then it refuses and does nothing.
    fn in_game(&mut self, world: &str, code: &str) -> Result<(), Stop> {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            match self.studio.luau(world, code, Duration::from_secs(30)) {
                Ok(t) if t.trim() == "42" => return Ok(()),
                Ok(e) | Err(e)
                    if !(e.contains("not available") || e.contains("not connected"))
                        || Instant::now() > end =>
                {
                    return Err(Stop::Dead(format!("the running game answers: {e}")));
                }
                _ => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    }

    /// Seconds until the player must be in. A small game speaks after 1 to 3 s or never (F85), a big map takes longer.
    fn start(&self) -> u64 {
        15 + self.studio.file().and_then(|f| f.metadata().ok()).map_or(0, |m| m.len() >> 20)
    }

    fn game(&mut self, parts: &[Part], in_game: &[usize], on: bool) -> Result<(), Stop> {
        let count = window::game(parts).0;
        let mut asked = match self.alone {
            true => self.asked.take(),
            false if on || count > 1 => None,
            false => Some(self.studio.start_game()?),
        };
        if count > 1 {
            self.players = Some(Players::start(self.studio, &self.ear.name, count)?);
        }
        self.listen(parts, in_game, &mut asked, false, self.start() + CHARACTER)
    }

    /// Hears these parts begin and end, one after the other, in Edit or in the game. `trip` is what has brought them there; it is `None`
    /// once it has its answer. `first`: seconds until the first one begins.
    fn listen(
        &mut self,
        parts: &[Part],
        list: &[usize],
        trip: &mut Option<Trip>,
        edit: bool,
        first: u64,
    ) -> Result<(), Stop> {
        let mut limit = Duration::from_secs(first + 5);
        for (at, n) in list.iter().enumerate() {
            let part = &parts[n - 1];
            let mut began = None;
            loop {
                let Some(got) = self.next(limit, trip.as_mut())? else {
                    return Err(self.silent(began.map(|_| part)));
                };
                let (m, word, text) = match got {
                    Got::Word(m, word, text) => (m, word, text),
                    Got::Answer(v) => {
                        self.answered(trip, &v, edit)?;
                        continue;
                    }
                };
                if word == "nobody" {
                    let s = self.start();
                    return Err(Stop::Dead(format!("no player came into the game within {s} s")));
                }
                if m != *n || (word == "begins") == began.is_some() {
                    return Err(Stop::Dead(format!(
                        "Studio speaks of part {m} ({word}) in the middle of part {n}"
                    )));
                }
                let Some(began) = began else {
                    self.shows(parts, *n);
                    let now = Instant::now();
                    began = Some(now);
                    if let Some(players) = &mut self.players {
                        players.part = SystemTime::now();
                    }
                    // Studio itself says when `max` is over; the server gives the player's side 10 s more
                    let client =
                        input::code(part).is_some() || matches!(part.kind, Kind::Client { .. });
                    limit = part.max + Duration::from_secs(if client { 15 } else { 5 });
                    if self.players.is_none()
                        && matches!(part.kind, Kind::Shot { .. } | Kind::Studio { .. })
                    {
                        let said = self.outside(*n, part, !self.alone)?;
                        self.over(*n, part, said, now)?;
                        if at + 1 < list.len() {
                            let (world, home) = match self.alone {
                                true => ("Edit", "ServerScriptService"),
                                false => ("Server", "TestService"),
                            };
                            let code = format!(
                                "game:GetService(\"{home}\")[\"{}Server\"]:SetAttribute(\"over\", {n}) return 42",
                                self.ear.name
                            );
                            self.in_game(world, &code)?;
                        }
                        break;
                    }
                    continue;
                };
                if word == "good" && matches!(part.kind, Kind::Shot { .. }) {
                    let said = self.outside(*n, part, false)?; // the player has taken it, now we fetch it
                    self.over(*n, part, said, began)?;
                } else if part.kind != Kind::NoErrors {
                    let ms = began.elapsed().as_millis() as u64;
                    self.ended(*n, part, word == "good", &text, ms)?;
                }
                break;
            }
            limit = Duration::from_secs(CHARACTER + 5);
        }
        Ok(())
    }

    /// Studio's link answers the trip that has brought our scripts: into Edit, or the start of the game.
    fn answered(&mut self, trip: &mut Option<Trip>, v: &Value, edit: bool) -> Result<(), Stop> {
        let text = crate::link::text(v);
        if !edit && v["isError"] == true && text.contains("hasn't finished yet") {
            // The game before is still being taken down (F90)
            std::thread::sleep(Duration::from_millis(10));
            *trip = Some(self.studio.start_game()?);
            return Ok(());
        }
        let said: Value = serde_json::from_str(&text).unwrap_or_default();
        if let Some(e) = said["spelling"].as_str() {
            return Err(Stop::Over(Verdict::Bad, self.ear.words(e).0));
        }
        if let Some(why) = said["fail"].as_str() {
            return Err(Stop::Over(Verdict::Fail, why.into()));
        }
        if v["isError"] == true || edit && !said.is_object() {
            return Err(Stop::Dead(format!("Studio does not take our scripts: {text}")));
        }
        *trip = None;
        Ok(())
    }

    /// A part that comes from outside the game. `Err(Ok)`: it failed for a reason of the job's own.
    fn outside(
        &mut self,
        n: usize,
        part: &Part,
        game: bool,
    ) -> Result<Result<(String, Vec<PathBuf>), String>, Stop> {
        if game {
            self.in_game("Client", "return 42")?;
        }
        let said = match &part.kind {
            Kind::Studio { tool, args } => {
                self.studio.changed();
                self.studio.tool(tool, args.clone()).map(|v| (crate::link::text(&v), vec![]))
            }
            // Seen on 23 Dec: with a window, too, a lamp with a strong bloom is a flat disc and lights nothing
            Kind::Shot { light: true, .. } => {
                Err("kit has no true light yet: glow and lamps are missing in its pictures. Without `light` you get the shapes".into())
            }
            Kind::Shot { name, of, to, .. } => {
                let to = to.as_ref().map(|to| self.job.call().unwrap_or_default().cwd.join(to));
                self.picture(n, part.player, name, of, game, to)
            }
            _ => Err(format!("part {n}: kit can not do this from outside the game")),
        };
        // No answer at all is Studio's fault first: the hub plays the job again, and only then it is the job's
        match said {
            Err(e) if e.starts_with(SILENT) => Err(match self.silent(Some(part)) {
                Stop::Dead(_) => Stop::Dead(format!("line {}: {e}", part.line)),
                over => over,
            }),
            said => Ok(said),
        }
    }

    /// Its line for the answer, and the file: in the job's folder, or where the agent wants it.
    fn picture(
        &mut self,
        n: usize,
        player: u8,
        name: &str,
        of: &[String],
        game: bool,
        to: Option<PathBuf>,
    ) -> Result<(String, Vec<PathBuf>), String> {
        let name = if name.is_empty() { "shot" } else { name };
        let file = to.unwrap_or_else(|| self.job.path(&format!("{n}-{name}.jpg")));
        let said = file.parent().map_or(Ok(()), fs::create_dir_all);
        said.map_err(|e| format!("{}: {e}", file.display()))?;
        let said = match &self.players {
            Some(players) => players.picture(player, &file),
            None => crate::shot::take(self.studio, game, of, &self.job.path("picture.raw"), &file),
        };
        said.map(|said| (said, vec![file]))
    }

    // ------------------------------------------------------------------------------------------------ what comes back

    fn over(
        &mut self,
        n: usize,
        part: &Part,
        said: Result<(String, Vec<PathBuf>), String>,
        began: Instant,
    ) -> Result<(), Stop> {
        let (value, error, files) = match said {
            Ok((text, files)) => (Some(text).filter(|t| !t.is_empty()), None, files),
            Err(e) => (None, Some(e), vec![]),
        };
        self.note(n, part, value, error, files, began.elapsed().as_millis() as u64)
    }

    /// What `run` in play.luau says of a part: its text, or `prints NUL error NUL where`.
    fn ended(
        &mut self,
        n: usize,
        part: &Part,
        good: bool,
        text: &str,
        ms: u64,
    ) -> Result<(), Stop> {
        let some = |t: &str| Some(t.to_string()).filter(|t| !t.is_empty());
        if good {
            return self.note(n, part, some(&self.ear.words(text).0), None, vec![], ms);
        }
        let mut cut = text.splitn(3, '\0');
        let (prints, error, way) =
            (cut.next().unwrap_or(""), cut.next().unwrap_or(text), cut.next().unwrap_or(""));
        // Code of the job runs for ever over there, so this Studio is good for nothing any more
        self.studio.hangs |= error.starts_with("the player's side does not answer");
        let prints = &self.ear.words(prints).0;
        let (mut error, line) = self.ear.words(error);
        // `error(why, 2)` at the top of a part blames who called the part, and that is us. Whose error it is, says where it was raised
        let raised = way.lines().next().map_or(OURS.into(), |l| self.ear.words(l).0);
        if !raised.contains(OURS) {
            error = error.replace(&format!("{OURS}: "), "");
        }
        // Where it came from: the agent's own lines and the game's modules, our own frames left out
        let frames = way
            .lines()
            .map(|l| self.ear.words(l).0.trim().to_string())
            .filter(|l| !l.is_empty() && !l.contains(OURS));
        let mut frames: Vec<String> = frames.collect();
        frames.dedup();
        if input::code(part).is_some() {
            frames.clear(); // there is no code of his to point at
        }
        let error = match (line, frames.as_slice()) {
            (_, []) => error,
            (Some(line), [one]) if *one == format!("line {line}") => error,
            _ => format!("{error} (from {})", frames.join(" < ")),
        };
        if error.contains(OURS) {
            return Err(Stop::Dead(format!("kit's own code failed in part {n}: {error}")));
        }
        // What did the screen show when a click or an `until` came to nothing?
        let looks = input::code(part).is_some() || error.starts_with("not true within");
        let picture = (looks && self.studio.plays() && !self.studio.hangs)
            .then(|| self.picture(n, part.player, "failed", &[], true, None).ok());
        let files = picture.flatten().map_or(vec![], |(_, files)| files);
        self.note(n, part, some(prints), Some(error), files, ms)
    }

    /// Its line as the agent wrote it.
    fn what(&self, part: &Part) -> String {
        let line = self.text.get(part.line.wrapping_sub(1)).map_or("", |l| l);
        line.trim_start_matches(['-', '@', ' ']).trim().into()
    }

    /// For the owner's board: which part is running.
    fn shows(&self, parts: &[Part], n: usize) {
        let part = format!("{n} of {}: {}", parts.len(), self.what(&parts[n - 1]));
        *self.studio.program.part.lock().unwrap_or_else(|e| e.into_inner()) = part;
    }

    fn note(
        &mut self,
        n: usize,
        part: &Part,
        value: Option<String>,
        error: Option<String>,
        files: Vec<PathBuf>,
        ms: u64,
    ) -> Result<(), Stop> {
        let what = self.what(part);
        self.ended.push(Ended { n, line: part.line, what, ms, value, error: error.clone(), files });
        match error {
            Some(e) if !part.go_on => Err(Stop::Over(Verdict::Fail, format!("part {n}, {e}"))),
            _ => Ok(()),
        }
    }

    /// The next word of our scripts, or the answer of the trip. `None`: nothing within `limit`.
    fn next(&mut self, limit: Duration, mut trip: Option<&mut Trip>) -> Result<Option<Got>, Stop> {
        let end = Instant::now() + limit;
        while Instant::now() < end {
            if self.job.has("stop") {
                return Err(Stop::Over(Verdict::Fail, "stopped by `kit stop`".into()));
            }
            let ear = &mut self.ear;
            let hear = |h: Heard| match h {
                Heard::Log(line) => ear.hear(line).map(|(n, word, text)| Got::Word(n, word, text)),
                Heard::Link(v) => Some(Got::Answer(v)),
            };
            let slice =
                Duration::from_millis(100).min(end.saturating_duration_since(Instant::now()));
            if let Some(got) = self.studio.wait(slice, trip.as_deref_mut(), hear)? {
                return Ok(Some(got));
            }
        }
        Ok(None)
    }

    /// Nothing comes any more. Does Studio still answer? If not, code runs for ever in it: the job's, or something of Studio itself. Only
    /// when it happens a second time, in another Studio, it is the job's.
    fn silent(&mut self, part: Option<&Part>) -> Stop {
        if self.studio.luau("Edit", "return 42", Duration::from_secs(5)).is_ok() {
            return Stop::Dead("the game has not said a word more".into());
        }
        self.studio.hangs = true;
        match part {
            Some(p) if self.job.tries() > 1 => Stop::Over(
                Verdict::Fail,
                format!(
                    "line {}: here Studio stops answering, twice now: a loop without task.wait()?",
                    p.line
                ),
            ),
            _ => Stop::Dead("Studio hangs".into()),
        }
    }
}

const OURS: &str = "kit's own line";
/// Seconds that play.luau waits for the player's character, once a job.
const CHARACTER: u64 = 5;

/// One trip into Edit.
#[derive(Default)]
struct Edit<'a> {
    check: Option<Vec<(usize, String)>>,
    edits: Vec<(usize, &'a Part)>,
    save: bool,
    scripts: Vec<[String; 3]>,
}

impl Ear {
    /// Keeps what the game says; gives back a whole word of our scripts.
    fn hear(&mut self, line: Line) -> Option<(usize, String, String)> {
        let open_error = std::mem::take(&mut self.open_error);
        match line {
            Line::Print(t) => match t.strip_prefix(&self.name).and_then(|t| t.strip_prefix('|')) {
                Some(ours) => return self.word(ours),
                None => self.write("", &t),
            },
            Line::More(t) => {
                self.write("  ", &t);
                if let (true, Some(e)) = (open_error, self.errors.last_mut()) {
                    *e += &format!("\n{t}");
                    self.open_error = true;
                }
            }
            Line::Warning(t) => {
                self.warnings += 1;
                self.write("warning: ", &t);
            }
            Line::Error(t) => {
                self.write("error: ", &t);
                let t = self.words(&t).0;
                let new = !self.errors.iter().any(|e| e.lines().next() == t.lines().next());
                if new && self.errors.len() < 50 {
                    self.errors.push(t);
                    self.open_error = true;
                }
            }
            Line::Noise => self.noise += 1,
            _ => {}
        }
        None
    }

    /// A text of the game in the agent's own words: `line 12` for our names of his code, wherever it stands. Gives the first such line, too.
    /// What stands in our module `Ours` is ours.
    fn words(&self, text: &str) -> (String, Option<usize>) {
        let (mut out, mut rest, mut first) = (String::new(), text, None);
        while let Some(at) = rest.find(&self.name) {
            let mut head = &rest[..at];
            for front in ["[string \"", "[string \\\"", "TestService.", "ServerScriptService."] {
                head = head.strip_suffix(front).unwrap_or(head);
            }
            out += head;
            let tail = &rest[at + self.name.len()..];
            let tail = tail.strip_prefix("Server").or(tail.strip_prefix("Client")).unwrap_or(tail);
            let (tail, ours) = tail.strip_prefix(".Ours").map_or((tail, false), |t| (t, true));
            let tail = tail.strip_prefix("\"]").or(tail.strip_prefix("\\\"]")).unwrap_or(tail);
            let digits = tail.strip_prefix(':').map_or("", |t| {
                &t[..t.len() - t.trim_start_matches(|c: char| c.is_ascii_digit()).len()]
            });
            rest = if digits.is_empty() { tail } else { &tail[1 + digits.len()..] };
            match digits.parse() {
                Ok(line) if !ours && (1..=self.lines + 1).contains(&line) => {
                    first = first.or(Some(line));
                    out += &format!("line {line}");
                }
                Ok(_) => out += OURS,
                Err(_) => out += "kit's script",
            }
        }
        (out + rest, first)
    }

    fn write(&mut self, kind: &str, text: &str) {
        let text = self.words(text).0;
        let _ = writeln!(self.said, "{kind}{text}");
    }

    /// `3|good|1|2|text`: piece 1 of 2. They come in order, or it is no answer: part 0 does not exist, so the job is played again.
    fn word(&mut self, line: &str) -> Option<(usize, String, String)> {
        let mut cut = line.splitn(5, '|');
        let mut field = || cut.next().unwrap_or_default();
        let (n, word, k, of, text) = (field(), field(), field(), field(), field());
        let head = format!("{n}|{word}|{of}");
        let whole = self.open.1 == 0;
        if whole {
            self.pieces.clear();
            self.open.0 = head.clone();
        }
        self.open.1 += 1;
        let (k, of) = (k.parse().unwrap_or(0), of.parse().unwrap_or(0));
        if self.open != (head, k) || k > of {
            self.open.1 = 0;
            return Some((0, "a broken line".into(), line.into()));
        }
        self.pieces += text;
        (k == of).then(|| {
            self.open.1 = 0;
            (n.parse().unwrap_or(0), word.into(), unescaped(&self.pieces))
        })
    }
}

/// `%0A` is a line break.
fn unescaped(text: &str) -> String {
    let (mut out, mut rest) = (vec![], text.as_bytes());
    while let Some((b, tail)) = rest.split_first() {
        let hex =
            tail.get(..2).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        match hex.filter(|_| *b == b'%') {
            Some(h) => (out.push(h), rest = &tail[2..]).1,
            None => (out.push(*b), rest = tail).1,
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Does later code ask for what a part gave back?
fn keeps(parts: &[Part]) -> bool {
    let asks =
        |code: &str| code.split(|c: char| !c.is_alphanumeric() && c != '_').any(|word| word == "R");
    let until = |p: &Part| matches!(&p.kind, Kind::Server { until: Some(u) } | Kind::Client { until: Some(u) } if asks(u));
    parts.iter().any(|p| asks(&p.code) || until(p))
}

fn join(all: impl Iterator<Item = String>) -> String {
    all.collect::<Vec<_>>().join(",")
}

/// A text as Luau writes it.
pub fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            '\n' => out += "\\n",
            '\r' => out += "\\r",
            '\0' => out += "\\0",
            c => out.push(c),
        }
    }
    out + "\""
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ear() -> Ear {
        Ear { name: "KITab".into(), lines: 9, ..Ear::default() }
    }

    /// Red when a word is taken before its last piece, or when an escaped sign is not put back.
    #[test]
    fn a_word_in_three_pieces_between_the_prints_of_the_game() {
        let mut ear = ear();
        let mut say = |t: &str| ear.hear(Line::Print(t.into()));
        assert_eq!(
            say("KITab|3|good|1|3|a%0"),
            None,
            "a cut may fall into the middle of an escaped sign"
        );
        assert_eq!(say("the game says something"), None);
        assert_eq!(say("KITzz|3|good|2|3|of another try"), None);
        assert_eq!(say("KITab|3|good|2|3|Ab%7"), None);
        assert_eq!(say("KITab|3|good|3|3|Cc%C3%A9%"), Some((3, "good".into(), "a\nb|cé%".into())));
        assert_eq!(say("KITab|4|begins|1|1|"), Some((4, "begins".into(), String::new())));
        let broken = |got: Option<(usize, String, String)>| assert_eq!(got.unwrap().0, 0);
        assert_eq!(say("KITab|5|good|1|3|a"), None);
        broken(say("KITab|5|good|3|3|c")); // piece 2 is missing
        broken(say("KITab|5|good|3|3|c"));
        assert_eq!(
            String::from_utf8(ear.said).unwrap(),
            "the game says something\nKITzz|3|good|2|3|of another try\n"
        );
    }

    #[test]
    fn a_text_as_luau_writes_it() {
        assert_eq!(quoted("a \"b\"\\\n\r\0é"), "\"a \\\"b\\\"\\\\\\n\\r\\0é\"");
    }

    /// Red when our own code could be taken for the agent's, and when one of our names stays in what he reads.
    #[test]
    fn a_text_speaks_of_the_agents_own_lines() {
        let ear = ear();
        let words = |t: &str| ear.words(t);
        let nil = ("line 4: attempt to index nil".to_string(), Some(4));
        assert_eq!(words("TestService.KITabServer:4: attempt to index nil"), nil);
        assert_eq!(words("[string \"KITab\"]:4: attempt to index nil"), nil);
        assert_eq!(words(r#"[false,"[string \"KITab\"]:4: no "]"#).0, r#"[false,"line 4: no "]"#);
        assert_eq!(
            words(" ReplicatedStorage.Shop:7: nil "),
            (" ReplicatedStorage.Shop:7: nil ".into(), None)
        );
        assert_eq!(
            words("TestService.KITabServer.Ours:3 function run").0,
            format!("{OURS} function run")
        );
        assert_eq!(words("KITabClient:15").0, OURS); // his text has nine lines
        assert_eq!(words("TestService.KITabServer").0, "kit's script");
    }

    /// Red when the second line of an error is lost, or when the lines of a later print are taken for it.
    #[test]
    fn an_error_of_two_lines() {
        let mut ear = ear();
        let more = || Line::More("the price is missing".into());
        for line in [Line::Error("Shop:1: wrong:".into()), more(), Line::Print("a".into()), more()]
        {
            ear.hear(line);
        }
        assert_eq!(ear.errors, ["Shop:1: wrong:\nthe price is missing"]);
    }
}

/// With a real Studio: `python -I lab/short/real.py play::real <place> <job files>`.
#[cfg(test)]
mod real {
    use super::*;
    use crate::answer::{Shown, text};
    use crate::folder::Home;

    #[test]
    #[ignore = "starts a real Studio"]
    fn jobs() {
        let home = Home::open().unwrap();
        let mut place = PathBuf::from(std::env::var_os("KIT_PLACE").unwrap());
        let mut studio = Studio::start(&home).unwrap();
        let (mut held, mut opened) = (false, Ok(()));
        for (n, file) in (1..).zip(std::env::var("KIT_JOBS").unwrap().split(';')) {
            if file.ends_with(".rbxl") {
                place = file.into(); // for the jobs behind it
                continue;
            }
            let job = Folder { dir: home.dir.join("jobs").join(format!("try{n}")), n };
            let _ = fs::remove_dir_all(&job.dir);
            fs::create_dir_all(&job.dir).unwrap();
            let words = fs::read_to_string(file).unwrap();
            fs::write(job.path("job.luau"), &words).unwrap();
            let list = match crate::job::read(&words) {
                Ok(list) => list,
                Err(e) => {
                    println!("===== {file}\nBAD {e}");
                    continue;
                }
            };
            for one in list {
                let copy = job.path("place").with_extension(place.extension().unwrap());
                fs::copy(&place, &copy).unwrap();
                let (cpu, began) = (studio.program.cpu(), Instant::now());
                if !held {
                    opened = studio.open(&copy);
                }
                let ready = began.elapsed().as_secs_f64();
                job.begin().unwrap();
                println!("===== {file}: {}", one.title);
                let end = opened.clone().map_or_else(End::Dead, |()| studio.play(&job, &one.parts));
                let dead = matches!(end, End::Dead(_));
                held = matches!(end, End::Done { held: true, .. });
                match end {
                    End::Dead(why) => println!("DEAD {why}"),
                    End::Done { answer, saved, held } => {
                        let shown =
                            Shown { n, title: one.title, answer, file: job.path("answer.json") };
                        println!("{}saved {saved:?} held {held}", text(&[shown], ""));
                    }
                }
                let all = began.elapsed().as_secs_f64();
                println!(
                    "ready after {ready:.2} s, over after {all:.2} s, {:.1} core-s, {:.2} GB, {} uploads",
                    studio.program.cpu() - cpu,
                    studio.program.gb(),
                    studio.uploads
                );
                if dead || studio.hangs {
                    studio.end();
                    studio = Studio::start(&home).unwrap();
                }
            }
        }
        studio.end();
    }
}
