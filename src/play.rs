//! Plays one job in one Studio. The hub calls `Studio::play` with the place open; `play.luau` is the half that runs inside.
//!
//! The one idea: a job is one trip. It carries all edit parts and plants the parts of the game as scripts; the game then goes through them
//! by itself and writes each answer into Studio's log, where we read it 20 to 45 ms later (F274). Only what comes from outside the game
//! (a picture) needs trips of its own: there the game waits for us.
//!
//! An answer is never a guess: every line of ours carries a random word of this try, the part's number and how many pieces it has.
//! What we can not tell from the agent's code is `Dead`, and the hub plays the job again in another Studio.

use crate::answer::{Answer, Ended, Verdict, cut};
use crate::finish::takes_time;
use crate::folder::{Call, Folder, at};
use crate::job::{Kind, Part, Target, starts};
use crate::link::{self, SILENT, Trip};
use crate::log::Line;
use crate::studio::{Heard, Studio, secs};
use crate::win;
use crate::window::{self, Players};
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant, SystemTime};

pub enum End {
    /// `saved`: the changed place, in the job's folder. `held`: its game goes on for a next call.
    Done { answer: Answer, saved: Option<PathBuf>, held: bool },
    /// Studio failed, not the job: play it again in another one.
    Dead(String),
}

/// Why a job ends before its last part.
enum Stop {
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
    /// Part `n` of the answer is `parts[n - 1]`.
    parts: &'a [Part],
    /// The agent's text, for the words of a part.
    text: Vec<&'a str>,
    call: &'a Call,
    ear: Ear,
    /// `players=0`: the server alone. The trip into Edit that starts it goes on while the game already speaks.
    alone: bool,
    /// The trip that is on its way: into Edit, or the start of the game.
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
    /// How the next piece of the word that is being said must begin.
    open: String,
    said: String,
    errors: Vec<String>,
    /// The next line may belong to the last of them.
    open_error: bool,
    warnings: u32,
    /// Each kind of them, by what all of it share (`words_of`).
    kinds: HashMap<String, Alike>,
    /// The images that `shot` has asked for in the place of surfaces: what Studio says of them is no word of the game.
    lent: Vec<String>,
    /// The surfaces whose pack Studio could not fetch.
    grey: Vec<String>,
    /// The first error of a script of the game over a twin that `shot` has put there.
    tripped: Option<String>,
    /// The name of the one player: the account's.
    player: String,
    /// Studio has just said that a script runs on and on, or that Roblox has ended it (F327). Next it says which.
    warned: bool,
    /// Where it stands: `line 4`, or the game's own script and its line. Since the last part began.
    runs_on: Option<String>,
    /// The last 5 s: how much processor Studio had used at each moment, and how much of it nobody on this PC.
    burnt: VecDeque<(Instant, f64, f64)>,
    /// On a full PC the game could not keep up: Studio has stood still for seconds and did not compute in them (F346), or was late (F351).
    starved: bool,
}

/// Warnings that differ only in names and numbers.
struct Alike {
    /// So many kinds had come before.
    nth: usize,
    times: u32,
    first: String,
    /// All of them are the first one again.
    same: bool,
}

enum Got {
    /// (the part's number, the word, the text)
    Word(usize, String, String),
    Answer(Value),
}

const INSIDE: &str = concat!(include_str!("input.luau"), include_str!("play.luau"));
/// The same as the module `Ours` under our scripts.
pub fn ours() -> String {
    format!("return function(SIDE, N, PARTS, KEEP, START, COUNT, script) {INSIDE}\nend")
}

pub fn steps(parts: &[Part], on: bool) -> (Vec<usize>, Vec<usize>, Option<usize>, bool) {
    let first = if on { Some(0) } else { parts.iter().position(|p| starts(&p.kind)) };
    let silent = parts.iter().position(|p| p.kind == Kind::NoErrors).map(|i| i + 1);
    let played = (1..=parts.len())
        .filter(|n| !of_the_hub(&parts[n - 1].kind) && parts[n - 1].kind != Kind::NoErrors);
    let (before, mut game): (Vec<_>, Vec<_>) =
        played.partition(|n| *n <= first.unwrap_or(parts.len()));
    if game.is_empty() {
        // Alone, noerrors waits three seconds and game waits for the player.
        let marker = parts.iter().position(|p| matches!(p.kind, Kind::Game { .. }));
        game.extend(silent.or(marker.map(|i| i + 1)));
    }
    (before, game, silent, first.is_some() || silent.is_some())
}

pub fn session() -> String {
    let half = || RandomState::new().build_hasher().finish();
    let id = format!("{:016x}{:016x}", half(), half());
    format!("{}-{}-4{}-8{}-{}", &id[..8], &id[8..12], &id[13..16], &id[17..20], &id[20..])
}

fn word() -> String {
    format!("KIT{:x}", RandomState::new().build_hasher().finish())
}

pub fn plant(parts: &[Part], from: &Path, out: &Path) -> Result<String, String> {
    let name = word();
    let start = 15 + (from.metadata().map_err(at(from))?.len() >> 20);
    let scripts =
        Play::scripts(parts, &steps(parts, false).1, &name, window::game(parts).0, start)?;
    let scripts: Vec<_> =
        scripts.into_iter().map(|[side, a, b]| [name.clone() + &side, a + &b]).collect();
    fs::write(out, json!(scripts).to_string()).map_err(at(out))?;
    crate::place::ask("plant", &[from, out])?;
    Ok(name)
}

fn new_lines(text: &str, from: &mut usize) -> usize {
    text[std::mem::replace(from, text.len())..].matches('\n').count()
}

impl Studio {
    pub fn play(&mut self, job: &Folder, call: &Call, parts: &[Part], again: bool) -> End {
        let began = Instant::now();
        let before = self.program.used_up().is_some();
        let (name, players) = self.server.take().unzip();
        if players.is_none() {
            self.begin()
        }
        let name = name.unwrap_or_else(word);
        let text: Vec<_> = call.text.lines().collect();
        let ear = Ear { name, lines: text.len(), ..Ear::default() };
        let alone = self.is_alone()
            || parts.iter().any(|p| matches!(p.kind, Kind::Game { players: 0, .. }));
        let (asked, ended, saved) = (None, vec![], None);
        let studio = self;
        let mut play =
            Play { studio, job, call, parts, text, ear, alone, asked, ended, saved, players };
        let end = play.run();
        play.studio.program.part.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let _ = fs::write(job.path("prints.txt"), play.ear.nameless(&play.ear.said));
        let lost = play.studio.hangs || !play.studio.program.lives();
        let end = match (end, play.studio.program.used_up().filter(|_| lost && !before)) {
            (Err(Stop::Dead(why)), Some(gb)) => {
                play.studio.hangs = true;
                Err(used_up(&fs::read_to_string(job.path("died")).unwrap_or_default(), gb, &why))
            }
            (end, _) => end,
        };
        let (verdict, why) = match end {
            Ok(()) => (Verdict::Ok, String::new()),
            Err(Stop::Over(verdict, why)) => (verdict, why),
            Err(Stop::Dead(why)) => return End::Dead(why),
        };
        let mut why = match &why[..] {
            "" if alone => "the server alone".into(),
            _ if alone && !why.contains("server alone") => format!("the server alone: {why}"),
            _ => why,
        };
        if verdict == Verdict::Fail && play.ear.starved && !job.has("stop") {
            if again {
                return End::Dead(format!("{FULL}{why}"));
            }
            why += doubt(&fs::read_to_string(job.path("died")).unwrap_or_default(), &why);
        }
        if let Some(e) = play.ear.errors.iter().find(|e| e.contains(OURS)) {
            return End::Dead(format!("kit's own code failed: {e}"));
        }
        let (ear, mut parts_ended) = (play.ear, play.ended);
        for text in parts_ended.iter_mut().flat_map(|p| [&mut p.value, &mut p.error]).flatten() {
            *text = ear.nameless(text);
        }
        let answer = Answer {
            verdict,
            why: ear.nameless(&why),
            ms: ms(began),
            parts: parts_ended,
            errors: ear.errors.iter().map(|e| ear.nameless(e)).collect(),
            warnings: ear.warnings,
            common: ear.common(),
            grey: ear.nameless(&ear.grey()),
        };
        let good = verdict == Verdict::Ok;
        let held = good && parts.iter().any(|p| p.kind == Kind::Keep);
        End::Done { answer, saved: play.saved.filter(|_| good), held }
    }
}

const FULL: &str = "the PC was full: ";

const MEMORY: &str = "not enough memory: ";

fn used_up(died: &str, gb: f64, why: &str) -> Stop {
    if !died.lines().any(|l| l.starts_with(MEMORY)) {
        let say = "Studio had used up the";
        return Stop::Dead(format!("{MEMORY}{say} {gb:.1} GB that kit gives it ({why})"));
    }
    let less = "Ask for less in one job: fewer places to visit, pictures or players";
    let say = "this job wanted more than the";
    Stop::Over(Verdict::Fail, format!("{MEMORY}{say} {gb:.1} GB that kit gives it ({why}). {less}"))
}

/// What stands behind a FAIL on a full PC. `died`: how its plays before have ended, a line each. Of 25 jobs that failed
/// the same way in two Studios, one is known to have passed later as it was (F395): so look at the job first, and not at the PC.
fn doubt(died: &str, why: &str) -> &'static str {
    // How long Studio stood still meanwhile is no part of what went wrong
    let bare = |why: &str| match why.split_once(", and Studio stood still for ") {
        Some((what, more)) => format!("{what}{}", more.split_once(" s more").map_or("", |m| m.1)),
        None => why.into(),
    };
    let why = bare(&why.replace('\n', " "));
    match died.lines().filter_map(|l| l.strip_prefix(FULL)).any(|l| bare(l) == why) {
        true => {
            " (it failed the same way twice, in two Studios: most likely the job itself, though the PC was full both times)"
        }
        false => " (the PC was so full that the game could not keep up: this may be wrong)",
    }
}

/// These are not played: the hub does them before or behind the play.
pub fn of_the_hub(kind: &Kind) -> bool {
    takes_time(kind) || matches!(kind, Kind::Save { .. } | Kind::Keep | Kind::Game { .. })
}

impl<'a> Play<'a> {
    fn part(&self, n: usize) -> &'a Part {
        &self.parts[n - 1]
    }

    /// The trips of a job, most have one or two of them: into Edit with all `edit` parts, one more behind each picture that is taken there;
    /// the save; the one that plants the parts of the game, in the same trip as the edits when nothing is saved; the start of the game.
    fn run(&mut self) -> Result<(), Stop> {
        let parts = self.parts;
        if window::needed(parts) && !self.studio.window {
            let why = "`size=` and more players need a Studio with a window, and this one has none";
            return Err(Stop::Dead(why.into()));
        }
        let on = self.studio.plays();
        let (before, in_game, silent, plays) = steps(parts, on);
        let count = if self.alone { 0 } else { window::game(parts).0 };
        if self.players.is_none() {
            let mut scripts = if plays {
                Self::scripts(parts, &in_game, &self.ear.name, count, self.start())
                    .map_err(|e| Stop::Over(Verdict::Bad, e))?
            } else {
                vec![]
            };
            let edits = before.iter().any(|n| parts[n - 1].kind == Kind::Edit);
            let saves = |p: &Part| {
                matches!(p.kind, Kind::Save { .. } | Kind::Publish { .. } | Kind::Diff { .. })
            };
            // The place, in as few trips as its pictures allow. The first one looks at the spelling of everything
            let mut trip = Edit { check: spelling(parts), ..Edit::default() };
            for n in before {
                if self.part(n).kind == Kind::Edit {
                    trip.edits.push(n);
                    continue;
                }
                self.edit(&mut trip)?;
                self.shows(n);
                self.outside(n, false, Instant::now())?;
            }
            if edits && parts.iter().any(saves) {
                trip.save = true;
                self.edit(&mut trip)?;
                self.save()?;
            }
            if !on {
                trip.scripts = std::mem::take(&mut scripts);
            }
            self.edit(&mut trip)?;
            self.plant_in_game(&scripts)?; // it holds some only when the game runs already
            if plays && count > 1 {
                self.players = Some(Players::start(self.studio, &self.ear.name, count)?);
            } else if plays && count == 1 && !on {
                self.asked = Some(self.studio.start_game()?);
            }
        }
        if plays {
            self.listen(&in_game, false, self.start() + CHARACTER)?;
        }
        if let Some(n) = silent {
            let error =
                self.ear.errors.first().map(|e| format!("the game has logged an error: {e}"));
            self.note(n, "", error, vec![], 0)?;
        }
        Ok(())
    }

    /// Sends what has gathered, if there is something. Afterwards the trip is empty.
    fn edit(&mut self, trip: &mut Edit) -> Result<(), Stop> {
        let Edit { check, edits, save, scripts } = std::mem::take(trip);
        if check.is_empty() && edits.is_empty() && !save && scripts.is_empty() {
            return Ok(());
        }
        let list = edits.iter().map(|n| {
            let Part { max, line, go_on, code, .. } = self.part(*n);
            let (max, code) = (max.as_secs_f64(), quoted(code));
            format!("{{n={n},max={max},line={line},try={go_on},code={code}}}")
        });
        let check = check.iter().map(|(line, code)| format!("{{{line},{}}}", quoted(code)));
        let plant = scripts.iter().map(|[side, before, after]| {
            format!("{{\"{side}\",{},{}}}", quoted(before), quoted(after))
        });
        let web = self.parts.iter().any(|p| matches!(p.kind, Kind::Game { web: true, .. }));
        let code = format!(
            "local SIDE, N, PARTS, KEEP, COUNT, CHECK, PLANT, SAVE, WEB, OURS = \"Edit\", \"{}\", {{{}}}, {}, {}, {{{}}}, {{{}}}, {save}, {web}, {}\n{INSIDE}",
            self.ear.name,
            join(list),
            keeps(self.parts),
            u8::from(!self.alone),
            join(check),
            join(plant),
            if scripts.is_empty() { "nil".into() } else { quoted(&ours()) }
        );
        if !edits.is_empty() {
            self.studio.changed();
        }
        let args = json!({"datamodel_type": "Edit", "code": code, "timeout": 900});
        self.asked = Some(self.studio.send("execute_luau", args)?);
        self.listen(&edits, true, 15)?;
        if self.alone && !scripts.is_empty() {
            self.studio.runs_alone();
            return Ok(());
        }
        while self.asked.is_some() {
            if let Got::Answer(v) = self.comes(secs(30), None)? {
                self.answered(&v, true)?;
            }
        }
        Ok(())
    }

    /// The edited place goes into its private file, and from there into the job's folder. `Saved` alone proves nothing (F115).
    fn save(&mut self) -> Result<(), Stop> {
        let file = self.studio.file().ok_or("no place is open".to_string())?.to_path_buf();
        let stamp = || fs::metadata(&file).and_then(|m| m.modified()).map_err(at(&file));
        let before = stamp()?;
        let said = crate::link::text(&self.studio.tool("save_place", json!({}))?);
        if !said.contains("\"Saved\"") || stamp()? == before {
            return Err(Stop::Dead(format!("Studio did not save the place: {said}")));
        }
        let to = self.job.path("saved").with_extension(file.extension().unwrap_or_default());
        fs::copy(&file, &to).map_err(at(&to))?;
        self.saved = Some(to);
        Ok(())
    }

    /// The two scripts: our half, then each part on the line it has in the agent's text, then the start.
    fn scripts(
        parts: &[Part],
        in_game: &[usize],
        name: &str,
        count: u8,
        start: u64,
    ) -> Result<Vec<[String; 3]>, String> {
        let start = start + if count > 1 { 60 } else { 0 }; // the copies come up to 15 s apart
        let list = in_game.iter().map(|n| {
            let p = &parts[*n - 1];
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
            let until = until(p).unwrap_or_default();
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
        for side in ["Server", "Client"].into_iter().filter(|s| count > 0 || *s == "Server") {
            let hello = if count > 1 { window::hello(side, name) } else { String::new() };
            let mut before = format!(
                "{hello}local KIT = require(script:WaitForChild(\"Ours\"))(\"{side}\", \"{}\", {{{list}}}, {keep}, {}, {}, script) local R, onscreen, settings, UserSettings = KIT.R, KIT.INPUT.onscreen, KIT.owners, KIT.owners ",
                name, start, count
            );
            // A click or a key is ours, so it stands on our side of the agent's line 1
            for n in in_game.iter().filter(|_| side == "Client") {
                if let Some(code) = window::code(&parts[*n - 1], count) {
                    before += &format!("KIT.F[{n}] = function() {code} end ");
                }
            }
            let (mut after, mut line, mut from) = (String::new(), 0, 0);
            for n in in_game {
                let p = &parts[*n - 1];
                let here = match side {
                    "Server" => matches!(p.kind, Kind::Server { .. }),
                    _ => matches!(p.kind, Kind::Client { .. }),
                };
                if !here {
                    continue;
                }
                line += new_lines(&after, &mut from);
                after += &"\n".repeat(p.line.saturating_sub(1).saturating_sub(line));
                after += &format!("do local print = KIT.printer({n}) ");
                let mut code = p.code.trim_end_matches('\n');
                if let Some(u) = until(p) {
                    after += &format!("KIT.UNTIL[{n}] = function() return {u}\n end ");
                    code = code.strip_prefix('\n').unwrap_or(code);
                }
                // Only behind a comment a line of its own: the next part may stand on the very next one
                let end = if code.contains("--") { "\nend end " } else { " end end " };
                after += &format!("KIT.F[{n}] = function(...) {code}{end}");
            }
            after += "\nKIT.go()";
            if before.len() + after.len() > 190_000 {
                let why = format!(
                    "the {} parts are too long together: a script in Roblox takes 200,000 letters",
                    side.to_lowercase()
                );
                return Err(why);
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
                quoted(&ours()),
                self.ear.name,
                quoted(&format!("{before}{after}"))
            );
            self.in_game(side, &code)?;
        }
        Ok(())
    }

    /// A trip into the running game. The link reaches it a second after its first script has run; until then it refuses and does nothing.
    fn in_game(&mut self, world: &str, code: &str) -> Result<(), Stop> {
        let said = self.studio.again(secs(30), &["not available", "not connected"], |s| {
            let said = s.luau(world, code, secs(30))?;
            if said.trim() == "42" { Ok(()) } else { Err(said) }
        });
        Ok(said.map_err(|e| format!("the running game answers: {e}"))?)
    }

    /// Seconds until the player must be in. A small game speaks after 1 to 3 s or never (F85), a big map takes longer.
    fn start(&self) -> u64 {
        15 + self.studio.mb()
    }

    /// Hears these parts begin and end, one after the other, in Edit or in the game. `first`: seconds until the first one begins.
    fn listen(&mut self, list: &[usize], edit: bool, first: u64) -> Result<(), Stop> {
        let mut limit = secs(first + 5);
        for n in list {
            let part = self.part(*n);
            self.word(*n, None, edit, limit)?;
            self.ear.runs_on = None; // what ran before this part began is over
            limit = secs(CHARACTER + 5);
            let began = Instant::now();
            self.shows(*n);
            self.studio.program.game.store(!edit, Relaxed);
            if let Some(players) = &mut self.players {
                // We read his line up to a moment later than he took it (F274)
                players.part = SystemTime::now() - secs(1);
            } else if matches!(part.kind, Kind::Shot { .. } | Kind::Studio { .. }) {
                self.outside(*n, !self.alone, began)?;
                if Some(n) != list.last() {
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
                continue;
            }
            // Studio itself says when `max` is over; the server gives the player's side 10 s more. A loop without a wait holds all of Studio: on the
            // server of a game Roblox ends it after 10 s, elsewhere the log names it after 15 (F327). `comes` asks for 5 s more
            let client = as_player(part).is_some() || matches!(part.kind, Kind::Client { .. });
            let max = part.max + secs(if client { 15 } else { 12 });
            let (word, text) = self.word(*n, Some(part), edit, max)?;
            if word == "good" && matches!(part.kind, Kind::Shot { .. }) {
                self.outside(*n, false, began)?; // the player has taken it, now we fetch it
            } else if part.kind != Kind::NoErrors {
                self.ended(*n, word == "good", &text, ms(began))?;
            }
        }
        Ok(())
    }

    /// The next word of our scripts and its text. It must be of part `n`: that it begins, or, when it is the part that `runs`, how it ended.
    fn word(
        &mut self,
        n: usize,
        runs: Option<&Part>,
        edit: bool,
        limit: Duration,
    ) -> Result<(String, String), Stop> {
        loop {
            let why = match self.comes(limit, runs)? {
                Got::Answer(v) => {
                    self.answered(&v, edit)?;
                    continue;
                }
                Got::Word(_, word, how) if word == "alive" => {
                    // It had stood still for 5 s, or its physics is half a second behind the wall
                    self.ear.starved |= if how == "late" { self.full() } else { self.idle() };
                    continue;
                }
                Got::Word(_, word, _) if word == "nobody" => {
                    format!("no player came into the game within {} s", self.start())
                }
                Got::Word(_, word, _) if word == TOO_LONG => {
                    self.ear.starved |= self.idle();
                    let why = format!("line {}: {}", self.part(n).line, self.ear.ended_by());
                    return Err(Stop::Over(Verdict::Fail, why));
                }
                Got::Word(m, word, text) if m == n && (word == "begins") == runs.is_none() => {
                    return Ok((word, text));
                }
                Got::Word(_, word, why) if word == OVER => {
                    format!("the game with its players ended in the middle of part {n}: {why}")
                }
                Got::Word(m, word, _) => {
                    format!("Studio speaks of part {m} ({word}) in the middle of part {n}")
                }
            };
            return Err(Stop::Dead(why));
        }
    }

    /// Studio's link answers the trip that has brought our scripts: into Edit, or the start of the game.
    fn answered(&mut self, v: &Value, edit: bool) -> Result<(), Stop> {
        let text = crate::link::text(v);
        if !edit && v["isError"] == true && text.contains("hasn't finished yet") {
            // The game before is still being taken down (F90)
            std::thread::sleep(Duration::from_millis(10));
            self.asked = Some(self.studio.start_game()?);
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
        self.asked = None;
        Ok(())
    }

    /// A part that comes from outside the game.
    fn outside(&mut self, n: usize, game: bool, began: Instant) -> Result<(), Stop> {
        let part = self.part(n);
        if game {
            self.in_game("Client", "return 42")?;
        }
        let said = match &part.kind {
            Kind::Studio { tool, args } => {
                self.studio.changed();
                self.studio.tool(tool, args.clone()).map(|v| (crate::link::text(&v), vec![]))
            }
            Kind::Shot { .. } => self.picture(n, game),
            _ => Err(format!("part {n}: kit can not do this from outside the game")),
        };
        // No answer at all is Studio's fault first: the hub plays the job again, and only then it is the job's
        match said {
            Ok((text, files)) => self.note(n, &text, None, files, ms(began)),
            Err(e) if e.contains(link::ENDED) => Err(Stop::Dead(e)),
            Err(e) if e.starts_with(SILENT) => Err(match self.comes(Duration::ZERO, Some(part)) {
                Err(over @ Stop::Over(..)) => over,
                _ => Stop::Dead(format!("line {}: {e}", part.line)),
            }),
            Err(e) => self.note(n, "", Some(e), vec![], ms(began)),
        }
    }

    /// Its line for the answer, and the file: in the job's folder, or where the agent wants it. Also what the screen showed when a part failed.
    fn picture(&mut self, n: usize, game: bool) -> Result<(String, Vec<PathBuf>), String> {
        let (name, of, to) = match &self.part(n).kind {
            Kind::Shot { name, of, to, .. } => (&name[..], &of[..], to.as_ref()),
            _ => ("failed", &[][..], None),
        };
        let name = if name.is_empty() { "shot" } else { name };
        let file = match to {
            Some(to) => self.call.cwd.join(to),
            None => self.job.path(&format!("{n}-{name}.jpg")),
        };
        file.parent().map_or(Ok(()), fs::create_dir_all).map_err(at(&file))?;
        let raw = self.job.path("picture.raw");
        let wide = if to.is_some() { f64::MAX } else { crate::shot::WIDE };
        let said = match &self.players {
            Some(players) => players.picture(self.part(n).player, &raw, wide, &file),
            None => {
                let ask = |tool: &str, args| match tool {
                    "screen_capture" if game => self.studio.snap(args),
                    _ => self.studio.tool(tool, args),
                };
                let mut lent = vec![];
                let said = crate::shot::take(&ask, game, of, &raw, wide, &file, &mut lent);
                self.ear.lent.append(&mut lent);
                said
            }
        };
        said.map(|said| (said, vec![file]))
    }

    /// What `run` in play.luau says of a part: its text, or `prints NUL error NUL where`.
    fn ended(&mut self, n: usize, good: bool, text: &str, ms: u64) -> Result<(), Stop> {
        let part = self.part(n);
        if good {
            return self.note(n, &self.ear.words(text).0, None, vec![], ms);
        }
        // Roblox has ended the part, and what `run` does with an error at once, too
        let ended = self.ear.errors.iter().any(|e| e.contains(TOO_LONG));
        let ended = ended && text == "error in error handling";
        let text = if ended { &format!("\0{}\0", self.ear.ended_by()) } else { text };
        let mut cut = text.splitn(3, '\0');
        let mut field = |or| cut.next().unwrap_or(or);
        let (prints, error, way) = (field(""), field(text), field(""));
        if error.starts_with("the player's side does not answer") {
            // Code of the job runs for ever over there, so this Studio is good for nothing any more
            self.studio.hangs = true;
            // His side may be a Studio of its own, and stand still alone
            self.ear.starved |= self.players.is_some() && self.idle();
        }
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
        if as_player(part).is_some() {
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
        let looks = as_player(part).is_some() || error.starts_with("not true within");
        let looks = looks && self.studio.plays() && !self.studio.hangs;
        let files = match looks.then(|| self.picture(n, true)) {
            // Another part follows, and nobody knows whether the camera is back
            Some(Err(e)) if part.go_on && e.starts_with(SILENT) => return Err(Stop::Dead(e)),
            Some(Ok((_, files))) => files,
            _ => vec![],
        };
        self.note(n, prints, Some(error), files, ms)
    }

    fn what(&self, n: usize) -> String {
        let line = self.text.get(self.part(n).line.wrapping_sub(1)).copied().unwrap_or_default();
        line.trim_start_matches(['-', '@', ' ']).trim().into()
    }

    /// For the owner's board: which part is running.
    fn shows(&self, n: usize) {
        let part = format!("{n} of {}: {}", self.parts.len(), self.what(n));
        *self.studio.program.part.lock().unwrap_or_else(|e| e.into_inner()) = part;
    }

    /// Its line in the answer; an error ends the job, except with `go on`.
    fn note(
        &mut self,
        n: usize,
        value: &str,
        error: Option<String>,
        files: Vec<PathBuf>,
        ms: u64,
    ) -> Result<(), Stop> {
        let (part, what) = (self.part(n), self.what(n));
        let value = Some(value.to_string()).filter(|v| !v.is_empty());
        self.ended.push(Ended { n, line: part.line, what, ms, value, error: error.clone(), files });
        match error {
            Some(e) if !part.go_on => Err(Stop::Over(Verdict::Fail, format!("part {n}, {e}"))),
            _ => Ok(()),
        }
    }

    /// The next word of our scripts, or the answer of the trip. `None`: nothing within `limit`.
    fn next(&mut self, limit: Duration) -> Result<Option<Got>, Stop> {
        let end = Instant::now() + limit;
        while Instant::now() < end {
            if self.job.has("stop") {
                return Err(Stop::Over(Verdict::Fail, "stopped by `kit stop`".into()));
            }
            let ear = &mut self.ear;
            ear.burnt.push_back((Instant::now(), self.studio.program.cpu(), win::idle()));
            ear.expire(Instant::elapsed);
            let hear = |h: Heard| match h {
                Heard::Log(line) => ear.hear(line).map(|(n, word, text)| Got::Word(n, word, text)),
                Heard::Link(v) => Some(Got::Answer(v)),
            };
            let slice =
                Duration::from_millis(100).min(end.saturating_duration_since(Instant::now()));
            if let Some(got) = self.studio.wait(slice, self.asked.as_mut(), hear)? {
                return Ok(Some(got));
            }
            // It stands still for good, and `limit` can be many minutes (F388). On a full PC one that computes may get no turn, but its loop has a
            // name in the log
            if self.studio.silent(secs(60)) && self.ear.runs_on.is_none() && !self.full() {
                self.studio.hangs = true;
                return Err(Stop::Dead("Studio hangs".into()));
            }
        }
        Ok(None)
    }

    /// Code that runs without a wait burns a whole processor. Has Studio had less than that in the last 5 s?
    fn idle(&self) -> bool {
        let burnt = |cpu| self.studio.program.cpu() - cpu;
        let since = self.ear.burnt.front().map(|(at, cpu, _)| (at.elapsed().as_secs_f64(), *cpu));
        since.is_some_and(|(s, cpu)| s > 3.0 && burnt(cpu) < 0.8 * s)
    }

    /// Had the PC less than a fifth of its processors left in the last 5 s? Only then a slow game is not the game's own doing.
    fn full(&self) -> bool {
        let all = std::thread::available_parallelism().map_or(4, |n| n.get()) as f64;
        self.ear.burnt.front().is_some_and(|(at, _, idle)| {
            win::idle() - idle < 0.2 * all * at.elapsed().as_secs_f64()
        })
    }

    /// The next thing that comes. Nothing for `limit`: does Studio still answer? If it does, work without a wait has held it for so long, and the
    /// word of it came before the answer. If not, code runs for ever in it: the job's or the game's, if Studio has said so, or the job's when it
    /// happens a second time, in another Studio. Else it may be something of Studio itself.
    fn comes(&mut self, limit: Duration, runs: Option<&Part>) -> Result<Got, Stop> {
        if let Some(got) = self.next(limit)? {
            return Ok(got);
        }
        // A loop burns a processor in these 5 s. Who gets less than half of one has no turn on a full PC, and is asked again (F346)
        let (mut sound, mut loops) = (false, false);
        for _ in 0..6 {
            let cpu = self.studio.program.cpu();
            sound = match self.studio.luau("Edit", "return 42", secs(5)) {
                Err(e) if e.contains(link::ENDED) => return Err(Stop::Dead(e)), // that says nothing about Studio
                said => said.is_ok(),
            };
            loops = self.studio.program.cpu() - cpu > 2.5;
            if sound || loops {
                break;
            }
        }
        if let Some(got) = self.next(Duration::from_millis(if sound { 2000 } else { 1 }))? {
            return Ok(got);
        }
        if sound {
            return Err(Stop::Dead("the game has not said a word more".into()));
        }
        self.studio.hangs = true;
        let twice = runs.filter(|_| self.job.tries() > 1).map(|p| format!("line {}", p.line));
        Err(match self.ear.runs_on.take().or(twice).filter(|_| loops) {
            Some(place) => Stop::Over(Verdict::Fail, format!("{place}: {ENDLESS}")),
            None => Stop::Dead("Studio hangs".into()),
        })
    }
}

const NO_PACK: &str = "Failed to fetch TexturePack in ";
/// Roblox's own menus say that, twelve times a game, in an empty place, too (F392).
const NO_CORNER: &str = "Failed to apply StyleRule property 'CornerRadius' from '>> .RoundedCorner8 ::UICorner': Unable to cast string to UDim";
/// So many kinds of warnings are said in words. In 4 of 5 jobs of 25 and 26 Dec that was all there were (F392).
const COMMON: usize = 3;
const OURS: &str = "kit's own line";
/// How Roblox ends code that runs for 10 s without a wait on the server of a game. On the player's side and in Edit nothing ends it (F327).
const TOO_LONG: &str = "exhausted allowed execution time";
/// So the Edit Studio says that the game it started for several players has ended (src/window.rs).
const OVER: &str = "over";
const ENDED: &str = "Roblox ended this code after 10 s: a loop without task.wait()?";
const ENDLESS: &str = "here Studio stands still: a loop without task.wait()?";
/// Seconds that play.luau waits for the player's character, once a job.
const CHARACTER: u64 = 5;

/// One trip into Edit.
#[derive(Default)]
struct Edit {
    /// All code of the job, each piece with the line it stands behind.
    check: Vec<(usize, String)>,
    edits: Vec<usize>,
    save: bool,
    scripts: Vec<[String; 3]>,
}

impl Ear {
    fn expire(&mut self, mut age: impl FnMut(&Instant) -> Duration) {
        while self.burnt.pop_front_if(|(at, ..)| age(at) >= secs(5)).is_some() {}
    }

    /// Keeps what the game says; gives back a whole word of our scripts.
    fn hear(&mut self, line: Line) -> Option<(usize, String, String)> {
        let open_error = std::mem::take(&mut self.open_error);
        let warned = std::mem::take(&mut self.warned);
        match line {
            Line::Print(t) => match t.strip_prefix(&self.name).and_then(|t| t.strip_prefix('|')) {
                Some(ours) => {
                    let said = self.word(ours)?;
                    if said.1 != "player" {
                        return Some(said);
                    }
                    self.player = said.2;
                }
                None => self.write("", &t),
            },
            Line::More(t) => {
                self.write("  ", &t);
                if let (true, Some(e)) = (open_error, self.errors.last_mut()) {
                    *e += &format!("\n{t}");
                    self.open_error = true;
                }
            }
            Line::Error(t) | Line::Warning(t) if t.starts_with(NO_PACK) => {
                let name = t[NO_PACK.len()..].split(". (").next().unwrap_or_default().to_string();
                if !self.grey.contains(&name) {
                    self.grey.push(name);
                }
            }
            // A twin of ours is no fault of the game that finds it, but its script may have ended over it: that is said once
            Line::Error(t) if t.contains(crate::shot::LENT) => {
                self.tripped.get_or_insert(t);
            }
            Line::Warning(t)
                if t == NO_CORNER || self.lent.iter().any(|url| t.contains(&format!("{url} "))) => {
            }
            Line::Warning(t) => {
                self.warned = t.starts_with("Script has run for over");
                self.warnings += 1;
                self.write("warning: ", &t);
                // A warning of 64,000 letters is told by its beginning
                let (nth, t) = (self.kinds.len(), cut(&t, 400));
                let new = || Alike { nth, times: 0, first: t.clone(), same: true };
                let k = self.kinds.entry(words_of(&t)).or_insert_with(new);
                (k.times, k.same) = (k.times + 1, k.same && k.first == t);
            }
            Line::Stack(t) if warned => {
                let place = self.words(&t.replace("', Line ", ":")).0;
                self.warned = place.contains(OURS); // the next line of the stack may be his
                if !self.warned {
                    if let Some(e) = self.errors.last_mut().filter(|e| e.ends_with(TOO_LONG)) {
                        *e += &format!("\n{place}");
                    }
                    self.runs_on = Some(place);
                }
            }
            Line::Noise => self.warned = warned,
            Line::Error(t) => {
                self.write("error: ", &t);
                let t = self.words(&t).0;
                if t.starts_with(OURS) && t.ends_with(TOO_LONG) {
                    return Some((0, TOO_LONG.into(), String::new()));
                }
                let new = !self.errors.iter().any(|e| e.lines().next() == t.lines().next());
                self.warned = t.ends_with(TOO_LONG);
                if new && self.errors.len() < 50 {
                    self.errors.push(t);
                    self.open_error = true;
                }
            }
            _ => {}
        }
        None
    }

    /// What pictures could not show and what they did to the game, one line each. The game is not at fault, so `noerrors` knows nothing of it.
    fn grey(&self) -> String {
        let grey = self.grey.first().map(|name| {
            format!(
                "{} surfaces or more are grey here, {name} the first: Studio could not fetch their texture packs, most often because \
                another login has made them",
                self.grey.len()
            )
        });
        let tripped = self.tripped.as_ref().map(|t| {
            format!(
                "a script of the game met a stand-in that kit had put there for a picture, and threw: {t}. If it was a loop, it has \
                ended: take the picture last"
            )
        });
        grey.into_iter().chain(tripped).collect::<Vec<_>>().join("\n")
    }

    /// The most common kinds of warnings: `3x` one and the same, or `3 like` the first of them.
    fn common(&self) -> Vec<String> {
        let mut all: Vec<_> = self.kinds.values().collect();
        all.sort_by_key(|k| (Reverse(k.times), k.nth));
        let say = |k: &&Alike| {
            let how = if k.same { "x" } else { " like" };
            let first = self.nameless(&self.words(&k.first).0);
            format!("{}{how} {}", k.times, cut(&first, 150))
        };
        let rest = all.len().saturating_sub(COMMON);
        let more = (rest > 0).then(|| format!("and {rest} kinds more"));
        all.iter().take(COMMON).map(say).chain(more).collect()
    }

    /// In a game the one player has the account's name. In what the job says he is `LocalPlayer`.
    fn nameless(&self, text: &str) -> String {
        if self.player.is_empty() {
            return text.into();
        }
        // However it is spelled: a game may write each name in small letters
        let [low, name] = [text, &self.player].map(str::to_ascii_lowercase);
        let (mut out, mut from) = (String::new(), 0);
        for (at, _) in low.match_indices(&name) {
            out += &format!("{}LocalPlayer", &text[from..at]);
            from = at + name.len();
        }
        out + &text[from..]
    }

    /// Roblox has ended code of the part that runs: a script of the game, if the log has named one.
    fn ended_by(&self) -> String {
        let place = self.runs_on.as_ref().map_or(String::new(), |place| format!(" ({place})"));
        ENDED.to_string() + &place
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
        self.said += &format!("{kind}{text}\n");
    }

    /// `3|good|1|2|text`: piece 1 of 2. They come in order, or it is no answer: part 0 does not exist, so the job is played again.
    fn word(&mut self, line: &str) -> Option<(usize, String, String)> {
        if let Some(why) = line.strip_prefix(OVER).and_then(|l| l.strip_prefix('|')) {
            return Some((0, OVER.into(), why.into()));
        }
        let mut cut = line.splitn(5, '|');
        let mut field = || cut.next().unwrap_or_default();
        let (n, word, k, of, text) = (field(), field(), field(), field(), field());
        let (k, last): (usize, usize) = (k.parse().unwrap_or(0), of.parse().unwrap_or(0));
        if self.open.is_empty() {
            self.pieces.clear();
            self.open = format!("{n}|{word}|1|{of}|");
        }
        if !line.starts_with(&std::mem::take(&mut self.open)) || k > last {
            return Some((0, "a broken line".into(), line.into()));
        }
        self.pieces += text;
        if k < last {
            self.open = format!("{n}|{word}|{}|{of}|", k + 1);
            return None;
        }
        Some((n.parse().unwrap_or(0), word.into(), unescaped(&self.pieces)))
    }
}

/// What warnings of one kind share: all words of letters only. Numbers, paths and `names_like_this` differ from thing to thing.
fn words_of(text: &str) -> String {
    let plain =
        |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).chars().all(char::is_alphabetic);
    let word = |w| if plain(w) || w.starts_with('[') { w } else { "#" };
    text.split_whitespace().map(word).collect::<Vec<_>>().join(" ")
}

/// `%0A` is a line break. `say` in play.luau writes each sign that could break a line so, and `%` itself.
fn unescaped(text: &str) -> String {
    let mut parts = text.split('%');
    let mut out = Vec::from(parts.next().unwrap_or_default());
    for part in parts {
        let sign = part.get(..2).and_then(|hex| u8::from_str_radix(hex, 16).ok());
        out.push(sign.unwrap_or(b'%'));
        out.extend(part.bytes().skip(if sign.is_some() { 2 } else { 0 }));
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn ms(since: Instant) -> u64 {
    since.elapsed().as_millis() as u64
}

/// The condition a part waits for.
fn until(part: &Part) -> Option<&str> {
    match &part.kind {
        Kind::Server { until } | Kind::Client { until } => until.as_deref(),
        _ => None,
    }
}

fn spelling(parts: &[Part]) -> Vec<(usize, String)> {
    let mut all = vec![];
    for p in parts {
        all.extend(until(p).map(|u| (p.line - 1, format!("return {u}"))));
        if matches!(p.kind, Kind::Edit | Kind::Server { .. } | Kind::Client { .. }) {
            all.push((p.line.saturating_sub(1), p.code.clone()));
        }
    }
    all
}

/// Does later code ask for what a part gave back?
fn keeps(parts: &[Part]) -> bool {
    let asks =
        |code: &str| code.split(|c: char| !c.is_alphanumeric() && c != '_').any(|word| word == "R");
    parts.iter().any(|p| asks(&p.code) || until(p).is_some_and(asks))
}

fn join(all: impl Iterator<Item = String>) -> String {
    all.collect::<Vec<_>>().join(",")
}

/// The Luau of a part that acts like a player; `input.luau` holds what it calls. `None`: it is not one of these. There is no trip: the player's own
/// script finds the button, clicks it and sees what has changed, in about 8 frames. Studio's tools need two trips and 0.57 s for that.
pub fn as_player(part: &Part) -> Option<String> {
    let call = match &part.kind {
        Kind::Key { key, hold } => format!("key({}, {})", quoted(key), hold.as_secs_f64()),
        Kind::Type { text } => format!("type({})", quoted(text)),
        Kind::Click { target, hover } => {
            let (how, what) = match target {
                Target::Words(w) => ("words", w),
                Target::Path(p) => ("path", p),
            };
            format!("click(\"{how}\", {}, {hover}, {})", quoted(what), part.max.as_secs_f64())
        }
        // The player's frames, not the server's
        Kind::Wait { time } if part.measure => format!("pass({})", time.as_secs_f64()),
        _ => return None,
    };
    Some(format!("return KIT.INPUT.{call}"))
}

/// A text as Luau writes it: the same as Rust does, down to `\u{7f}`.
pub fn quoted(text: &str) -> String {
    format!("{text:?}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_counts_each_newline_once() {
        let (mut text, mut from) = (String::new(), 0);
        for _ in 0..32 {
            text += "\n\nreturn '\u{e9}' -- note\nend end ";
            assert_eq!(new_lines(&text, &mut from), 3);
        }
    }

    #[test]
    fn only_old_samples_and_the_first_live_one_are_checked() {
        let mut ear = ear();
        let start = Instant::now();
        ear.burnt.extend((0..=50).map(|i| (start + Duration::from_millis(i * 100), i as f64, 0.0)));
        let mut checks = 0;
        ear.expire(|at| {
            checks += 1;
            start + secs(5) - *at
        });
        assert_eq!((checks, ear.burnt.len(), ear.burnt[0].1), (2, 50, 1.0));
        ear.expire(|_| secs(6));
        assert!(ear.burnt.is_empty());
    }

    #[test]
    fn f404_only_the_second_death_for_memory_is_the_jobs_own() {
        let Stop::Dead(first) = used_up("", 8.0, "Studio hangs") else { panic!("one is bad luck") };
        assert!(first.contains("not enough memory") && first.contains("8.0 GB"), "{first}");
        let other = used_up("Studio has ended\n", 8.0, "Studio hangs");
        assert!(matches!(other, Stop::Dead(why) if why == first), "the first one for memory");
        let died = format!("Studio has ended\n{first}\n");
        let Stop::Over(Verdict::Fail, why) = used_up(&died, 10.4, "Studio hangs") else { panic!() };
        assert!(why.contains("10.4 GB") && why.contains("Ask for less"), "{why}");
    }

    /// Red when the second FAIL blames the PC though it is the first one again (6 jobs looked for a map in the wrong file, each twice for 5 minutes, and
    /// each answer said "this may be wrong"), or when a failure that differs, or the first one of all, counts as the job's own.
    #[test]
    fn the_same_failure_twice_is_the_jobs_own() {
        let own = |died: &str, why: &str| doubt(died, why).contains("the same way twice");
        let late = "part 2, not true within 300 s";
        let first = format!("Studio hangs\n{FULL}{late}, and Studio stood still for 2 s more\n");
        assert!(own(&first, late) && own(&format!("{FULL}{late}\n"), late));
        assert!(
            own(&format!("{FULL}part 3, one two\n"), "part 3, one\ntwo"),
            "`died` has one line"
        );
        assert!(!own(&first, "part 4, not true within 300 s") && !own("", late));
        let still = |s, what| format!("{late}, and Studio stood still for {s} s more: no {what}");
        let first = format!("{FULL}{}\n", still(2, "Door"));
        assert!(own(&first, &still(9, "Door")) && own(&first, &format!("{late}: no Door")));
        assert!(!own(&first, &still(2, "Lamp")), "another thing was missing");
        assert!(!own("Studio hangs\n", "Studio hangs"), "that was no full PC");
        assert!(!own(&format!("{FULL}part 12, {{\"off\":17.4}}\n"), "part 12, {\"off\":3.9}"));
    }

    fn ear() -> Ear {
        Ear { name: "KITab".into(), lines: 9, ..Ear::default() }
    }

    /// Red when words could end the text they stand in, and when a part that needs no player is taken for one of these.
    #[test]
    fn each_part_calls_its_own() {
        let job = r#"--@ click Say "hi" \n now
--@ hover PlayerGui.Shop.Buy max=9s
--@ type a "b"
--@ key W 2s
--@ wait 3s measure
--@ wait 3s
--@ client
return 1"#;
        let parts = &crate::job::read(job).unwrap()[0].parts;
        let calls: Vec<_> = parts.iter().map(|p| as_player(p).unwrap_or_default()).collect();
        let right = [
            r#"return KIT.INPUT.click("words", "Say \"hi\" \\n now", false, 30)"#,
            r#"return KIT.INPUT.click("path", "PlayerGui.Shop.Buy", true, 9)"#,
            r#"return KIT.INPUT.type("a \"b\"")"#,
            r#"return KIT.INPUT.key("W", 2)"#,
            "return KIT.INPUT.pass(3)",
            "",
            "",
        ];
        assert_eq!(calls, right);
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
        assert_eq!(
            say("KITab|3|good|3|3|Cc%C3%A9%25"),
            Some((3, "good".into(), "a\nb|cé%".into()))
        );
        assert_eq!(say("KITab|4|begins|1|1|"), Some((4, "begins".into(), String::new())));
        // Red when kit calls this a broken line: nobody could tell what had happened (27 Dec, job 1534)
        let over = (0, "over".into(), "it is over already".into());
        assert_eq!(say("KITab|over|it is over already"), Some(over));
        let broken = |got: Option<(usize, String, String)>| assert_eq!(got.unwrap().0, 0);
        assert_eq!(say("KITab|5|good|1|3|a"), None);
        broken(say("KITab|5|good|3|3|c")); // piece 2 is missing
        broken(say("KITab|5|good|3|3|c"));
        assert_eq!(ear.said, "the game says something\nKITzz|3|good|2|3|of another try\n");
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

    /// Red when a loop of the agent is not found in what Studio says of it, or when another script's or an old one is taken for it.
    #[test]
    fn code_that_runs_on_and_on() {
        let mut ear = ear();
        let mut hear = |text: &str| {
            let line = match text.split_once(' ') {
                Some(("warning", t)) => Line::Warning(t.into()),
                Some(("stack", t)) => Line::Stack(t.into()),
                Some(("error", t)) => Line::Error(t.into()),
                Some(("print", t)) => Line::Print(t.into()),
                _ => Line::Noise,
            };
            (ear.hear(line).map(|(_, word, _)| word), ear.runs_on.clone().unwrap_or_default())
        };
        let warning = "warning Script has run for over 15.018 seconds and may timeout";
        let (no, at) = (|| (None, String::new()), |place: &str| (None, place.to_string()));
        assert_eq!(hear("stack TestService.KITabClient', Line 2"), no(), "nobody has warned");
        hear(warning);
        hear("begin");
        assert_eq!(hear("stack TestService.KITabClient.Ours', Line 5"), no(), "kit's own");
        assert_eq!(hear("stack [string \"KITab\"]', Line 3"), at("line 3"));
        assert_eq!(hear("stack ReplicatedStorage.Shop', Line 4"), at("line 3"), "the first is it");
        // What Roblox itself has ended after 10 s: its own error and place first, then ours, when we can say no word any more
        let timeout = format!("error Script timeout: {TOO_LONG}");
        for script in ["Spin", "Turn"] {
            hear(&timeout);
            hear("begin");
            let place = format!("ServerScriptService.{script}:7");
            assert_eq!(hear(&format!("stack ServerScriptService.{script}', Line 7")), at(&place));
        }
        hear(&timeout);
        hear("stack TestService.KITabServer.Ours', Line 478");
        let ours = format!("error TestService.KITabServer.Ours:633: Script timeout: {TOO_LONG}");
        assert_eq!(hear(&ours).0, Some(TOO_LONG.into()));
        assert_eq!(ear.errors, [format!("Script timeout: {TOO_LONG}\nServerScriptService.Spin:7")]);
        assert_eq!(ear.ended_by(), format!("{ENDED} (ServerScriptService.Turn:7)"));
    }

    /// Red when the account's name gets into an answer, also with what the game says before we know it.
    #[test]
    fn the_player_has_no_name() {
        let mut ear = ear();
        for line in ["Somebody_9 is here", "KITab|0|player|1|1|Somebody_9"] {
            assert_eq!(ear.hear(Line::Print(line.into())), None);
        }
        assert_eq!(ear.nameless(&ear.said), "LocalPlayer is here\n");
        assert_eq!(
            ear.nameless("é SOMEBODY_9, somebody_9, Some"),
            "é LocalPlayer, LocalPlayer, Some"
        );
    }

    /// Red when a job fails or warns because of the twins that `shot` puts into the game, or when the game's own words go with them.
    #[test]
    fn what_a_picture_lends_is_no_fault_of_the_game() {
        let mut ear = ear();
        ear.lent = vec!["rbxassetid://12".into()];
        let no = |n| Line::Warning(format!("ContentId: rbxassetid://{n} failed due to: x"));
        let path = |of| format!("SurfaceAppearance is not a valid member of MeshPart \"{of}.Cap\"");
        for of in ["Workspace.Camera.kit_lent", "Workspace"] {
            ear.hear(Line::Error(path(of)));
        }
        ear.hear(no(12));
        assert_eq!((ear.warnings, &ear.errors), (0, &vec![path("Workspace")]));
        assert!(ear.grey().contains(&path("Workspace.Camera.kit_lent")), "{}", ear.grey());
        ear.hear(no(123));
        assert_eq!((ear.warnings, ear.said.lines().count()), (1, 2));
    }

    /// Red when the same fault of a hundred things fills the answer, when two faults are taken for one, when the most common one is not the
    /// first, when Roblox's own word is a warning of the game, or when the account's name comes along.
    #[test]
    fn warnings_of_one_kind_are_one() {
        let mut ear = ear();
        ear.player = "Somebody_9".into();
        let mut hear = |t: &str| _ = ear.hear(Line::Warning(t.into()));
        hear("[Saves] no DataStore for somebody_9");
        (0..3).for_each(|n| hear(&format!("[Sky3D] no look for {n}99 (signs/a_{n})")));
        (0..2).for_each(|n| hear(&format!("[Sky3D] no sound for {n}99 (signs/a_{n})")));
        hear("[Fog2D] no look for 7 (signs/b)");
        (0..12).for_each(|_| hear(NO_CORNER));
        let right = [
            "3 like [Sky3D] no look for 099 (signs/a_0)",
            "2 like [Sky3D] no sound for 099 (signs/a_0)",
            "1x [Saves] no DataStore for LocalPlayer",
            "and 1 kinds more",
        ];
        assert_eq!(ear.common(), right);
        assert_eq!((ear.warnings, ear.said.lines().count()), (7, 7));
        let mut hear = |t: &str| _ = ear.hear(Line::Warning(t.into()));
        (0..60).for_each(|n| hear(&format!("kind {}", "a ".repeat(n))));
        (0..9).for_each(|_| hear("No room for an EditableMesh."));
        (0..4).for_each(|_| hear("No room for an EditableImage."));
        hear(&format!("{NO_CORNER}, of the game"));
        let right = [
            "9x No room for an EditableMesh.",
            "4x No room for an EditableImage.",
            "3 like [Sky3D] no look for 099 (signs/a_0)",
            "and 64 kinds more",
        ];
        assert_eq!(ear.common(), right);
        ear.hear(Line::Warning("x".repeat(64_000)));
        assert!(ear.kinds.values().all(|k| k.first.len() < 410));
    }

    /// Red when each pack of another login is an error of the game, or when nobody hears of them.
    #[test]
    fn packs_of_another_login_are_one_line() {
        let mut ear = ear();
        assert_eq!(ear.grey(), "");
        for n in [1, 2, 3, 2] {
            ear.hear(Line::Error(format!("{NO_PACK}Workspace.Cap{n}.SurfaceAppearance. (0)")));
        }
        assert!(ear.errors.is_empty() && ear.said.is_empty());
        let said = "3 surfaces or more are grey here, Workspace.Cap1.SurfaceAppearance the first: ";
        assert!(ear.grey().starts_with(said), "{}", ear.grey());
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
