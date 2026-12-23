//! Plays one job in one Studio. The hub calls `Studio::play` with the place open; `play.luau` is the half that runs inside.
//!
//! The one idea: a job is one trip. It carries all edit parts and plants the parts of the game as scripts; the game then goes through them
//! by itself and writes each answer into Studio's log, where we read it 20 to 45 ms later (F274). Only what comes from outside the game
//! (a click, a key, a picture) needs trips of its own: there the game waits for us.
//!
//! An answer is never a guess: every line of ours carries a random word of this try, the part's number and how many pieces it has.
//! What we can not tell from the agent's code is `Dead`, and the hub plays the job again in another Studio.

use crate::answer::{Answer, Ended, Verdict};
use crate::folder::Folder;
use crate::job::{Kind, Part};
use crate::link::Trip;
use crate::log::Line;
use crate::studio::{Heard, Studio};
use crate::window::{self, Players};
use serde_json::{Value, json};
use std::fs;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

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
    name: String,
    /// In front of the agent's line 1 stand so many lines in our two scripts.
    shift: usize,
    ear: Ear,
    ended: Vec<Ended>,
    saved: Option<PathBuf>,
    /// In a game with more than one, once it runs.
    players: Option<Players>,
}

/// What the game has said so far.
struct Ear {
    name: String,
    pieces: String,
    said: Vec<u8>,
    errors: Vec<String>,
    warnings: u32,
    noise: u32,
}

enum Got {
    /// (the part's number, the word, the text)
    Word(usize, String, String),
    Answer(Value),
}

const INSIDE: &str = include_str!("play.luau");

impl Studio {
    /// The place is open, or the game of the job before is still held. Writes into the job's folder only.
    pub fn play(&mut self, job: &Folder, parts: &[Part]) -> End {
        let began = Instant::now();
        self.forget();
        let name = format!("KIT{:x}", RandomState::new().build_hasher().finish());
        let text = fs::read_to_string(job.path("job.luau")).unwrap_or_default();
        let ear = Ear {
            name: name.clone(),
            pieces: String::new(),
            said: vec![],
            errors: vec![],
            warnings: 0,
            noise: 0,
        };
        let text = text.lines().map(String::from).collect();
        let shift = INSIDE.matches('\n').count();
        let (ended, saved, players) = (vec![], None, None);
        let mut play = Play { studio: self, job, text, name, shift, ear, ended, saved, players };
        let end = play.run(parts);
        let _ = fs::write(job.path("prints.txt"), &play.ear.said);
        let (verdict, why) = match end {
            Ok(()) => (Verdict::Ok, String::new()),
            Err(Stop::Over(verdict, why)) => (verdict, why),
            Err(Stop::Dead(why)) => return End::Dead(why),
        };
        let Ear { errors, warnings, noise, .. } = play.ear;
        let ms = began.elapsed().as_millis() as u64;
        let answer = Answer { verdict, why, ms, parts: play.ended, errors, warnings, noise };
        let good = verdict == Verdict::Ok;
        let held = good && parts.iter().any(|p| p.kind == Kind::Keep);
        End::Done { answer, saved: play.saved.filter(|_| good), held }
    }
}

/// These start the game. What stands behind the first of them belongs to the game, too.
pub fn starts(kind: &Kind) -> bool {
    use Kind::*;
    matches!(
        kind,
        Server { .. } | Client { .. } | Game { .. } | Key { .. } | Type { .. } | Click { .. }
    )
}

/// These are not played: the hub does them before or behind the play.
fn of_the_hub(kind: &Kind) -> bool {
    use Kind::*;
    matches!(
        kind,
        Save { .. }
            | Diff { .. }
            | Pull { .. }
            | Publish { .. }
            | Cloud { .. }
            | Keep
            | Game { .. }
    )
}

impl Play<'_> {
    fn run(&mut self, parts: &[Part]) -> Result<(), Stop> {
        if let Some((line, why)) = window::misfit(parts) {
            return Err(Stop::Over(Verdict::Bad, format!("line {line}: {why}")));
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
        let (before, in_game) = (played(before), played(game));
        let plays = first < all.len() || silent.is_some();
        if let Some((_, p)) = game.iter().find(|(_, p)| p.kind == Kind::Edit) {
            let why = format!(
                "line {}: `edit` stands behind the start of the game. Right: above it",
                p.line
            );
            return Err(Stop::Over(Verdict::Bad, why));
        }
        let scripts = if plays {
            Self::scripts(&self.name, self.text.len(), parts, &in_game)?
        } else {
            vec![]
        };
        let check = Some(self.spelling(parts));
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
                kind => {
                    self.edit(parts, &mut trip)?;
                    let began = Instant::now();
                    if let Kind::Wait { time } = kind {
                        std::thread::sleep(*time);
                    }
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
        trip.scripts = scripts;
        if on {
            let scripts = std::mem::take(&mut trip.scripts);
            self.edit(parts, &mut trip)?;
            self.plant_in_game(&scripts)?;
        } else {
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
            "local SIDE, N, PARTS, KEEP, CHECK, PLANT, SAVE, WEB = \"Edit\", \"{}\", {{{}}}, {}, {{{}}}, {{{}}}, {save}, {web}\n{INSIDE}",
            self.name,
            join(list),
            keeps(parts),
            join(check),
            join(plant)
        );
        if !edits.is_empty() {
            self.studio.changed();
        }
        let args = json!({"datamodel_type": "Edit", "code": code, "timeout": 900});
        let mut way = self.studio.send("execute_luau", args)?;
        let limit = edits.iter().map(|(_, p)| p.max).sum::<Duration>() + Duration::from_secs(15);
        let answer = loop {
            match self.next(limit, Some(&mut way))? {
                Some(Got::Answer(v)) => break crate::link::text(&v),
                Some(Got::Word(..)) => {}
                None => return Err(self.silent(edits.first().map(|(_, p)| *p))),
            }
        };
        let v: Value = serde_json::from_str(&answer)
            .map_err(|_| Stop::Dead(format!("Studio answers the edit parts with: {answer}")))?;
        if let Some(e) = v["spelling"].as_str() {
            return Err(Stop::Over(Verdict::Bad, self.words(e).0));
        }
        for one in v["out"].as_array().into_iter().flatten() {
            let n = one["n"].as_u64().unwrap_or(0) as usize;
            let text = one["text"].as_str().unwrap_or_default();
            let ms = one["ms"].as_u64().unwrap_or(0);
            let part = parts
                .get(n.wrapping_sub(1))
                .ok_or("Studio names an edit part that does not exist".to_string())?;
            self.ended(n, part, one["good"] == true, text, ms)?;
        }
        let missing = edits.iter().find(|(n, _)| !self.ended.iter().any(|e| e.n == *n));
        match missing {
            Some((n, _)) => Err(Stop::Dead(format!("part {n} has no answer"))),
            None => Ok(()),
        }
    }

    /// All code of the job, each piece with the line it stands behind.
    fn spelling(&self, parts: &[Part]) -> Vec<(usize, String)> {
        let mut all = vec![];
        for p in parts {
            if let Kind::Server { until: Some(u) } | Kind::Client { until: Some(u) } = &p.kind {
                all.push((p.line - 1, format!("return ({u}\n)")));
            }
            if matches!(p.kind, Kind::Edit | Kind::Server { .. } | Kind::Client { .. }) {
                all.push((p.line, p.code.clone()));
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
    /// `lines`: so many has the agent's text.
    fn scripts(
        name: &str,
        lines: usize,
        parts: &[Part],
        in_game: &[usize],
    ) -> Result<Vec<[String; 3]>, Stop> {
        let count = window::players(parts);
        let inside = if count > 1 { window::for_more(INSIDE, count) } else { INSIDE.into() };
        let list = in_game.iter().map(|n| {
            let p = &parts[n - 1];
            let (kind, seconds) = match &p.kind {
                Kind::Server { .. } => ("server", 0.0),
                Kind::Client { .. } => ("client", 0.0),
                Kind::Wait { time } => ("wait", time.as_secs_f64()),
                _ if count > 1 => ("server", 0.0), // no trip reaches this game: it asks for a hand itself
                _ => ("out", 0.0),
            };
            // A menu game brings the character only when "Play" was clicked, so nothing but these waits for one
            let stand = matches!(p.kind, Kind::Client { .. } | Kind::Key { .. })
                || p.code.contains("Character");
            let (max, go_on, player) = (p.max.as_secs_f64(), p.go_on, p.player);
            format!(
                "{{n={n},kind=\"{kind}\",max={max},seconds={seconds},stand={stand},try={go_on},player={player}}}"
            )
        });
        let (list, keep) = (join(list), keeps(parts));
        let mut both = vec![];
        for side in ["Server", "Client"] {
            let before = format!(
                "local KIT = (function(SIDE, N, PARTS, KEEP) {inside} end)(\"{side}\", \"{}\", {{{list}}}, {keep}) KIT.log = print local R, print = KIT.R, KIT.print ",
                name
            );
            let (mut after, mut line) = (String::new(), 0);
            for n in in_game {
                let p = &parts[n - 1];
                let until = match (&p.kind, side) {
                    (Kind::Server { until }, "Server") | (Kind::Client { until }, "Client") => {
                        until
                    }
                    (Kind::Client { .. } | Kind::Wait { .. }, _) | (_, "Client") => continue,
                    _ if count > 1 => {
                        after += &"\n".repeat(p.line.saturating_sub(line));
                        after += &format!("KIT.F[{n}] = function() {} end ", window::hand(*n, p));
                        line = after.matches('\n').count();
                        continue;
                    }
                    _ => continue,
                };
                // Two parts may stand on one line
                after += &"\n".repeat(p.line.saturating_sub(line));
                if let Some(u) = until {
                    after += &format!("KIT.UNTIL[{n}] = function() return ({u}");
                }
                after += if until.is_some() { "\n) end " } else { "\n" };
                after +=
                    &format!("KIT.F[{n}] = function() {}\nend ", p.code.trim_end_matches('\n'));
                line = after.matches('\n').count();
            }
            if count > 1 {
                // Behind the agent's last line, else an error of ours would carry a number of his
                after += &"\n".repeat((lines + 2).saturating_sub(after.matches('\n').count()));
                after += &window::tail(side, name);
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
                "local s = Instance.new(\"Script\") s.Name = \"{}{side}\" s.RunContext = Enum.RunContext.{side} s.Source = {} s.Parent = game:GetService(\"TestService\") return 42",
                self.name,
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

    fn game(&mut self, parts: &[Part], in_game: &[usize], on: bool) -> Result<(), Stop> {
        let count = window::players(parts);
        let mut asked = if on || count > 1 { None } else { Some(self.studio.start_game()?) };
        if count > 1 {
            self.players = Some(Players::start(self.studio, &self.name, count)?);
        }
        // A small game speaks after 1 to 3 s or never (F85), a big map takes longer
        let mb = self.studio.file().and_then(|f| f.metadata().ok()).map_or(0, |m| m.len() >> 20);
        let mut limit = Duration::from_secs(15 + mb);
        if in_game.is_empty() {
            return self.quiet_seconds(limit);
        }
        let mut now: Option<usize> = None;
        let mut began = Instant::now();
        for (at, n) in in_game.iter().enumerate() {
            let part = &parts[n - 1];
            let mut files = vec![];
            loop {
                let Some(got) = self.next(limit, asked.as_mut())? else {
                    return Err(self.silent(now.map(|n| &parts[n - 1])));
                };
                let (m, word, text) = match got {
                    Got::Word(m, word, text) => (m, word, text),
                    Got::Answer(v) if v["isError"] == true => {
                        return Err(Stop::Dead(format!(
                            "the game does not start: {}",
                            crate::link::text(&v)
                        )));
                    }
                    Got::Answer(_) => {
                        asked = None;
                        continue;
                    }
                };
                if word == "nobody" {
                    return Err(Stop::Dead("no player came into the game within 30 s".into()));
                }
                if let Some(players) = self.players.as_ref().filter(|_| word == "there") {
                    let picture = self.job.path(&format!("shot{n}.png"));
                    files.extend(players.act(part, &text, &picture)?);
                    continue;
                }
                if m != *n || (word == "begins") == now.is_some() {
                    return Err(Stop::Dead(format!(
                        "the game speaks of part {m} ({word}) in the middle of part {n}"
                    )));
                }
                if word == "begins" {
                    now = Some(*n);
                    began = Instant::now();
                    limit = part.max + Duration::from_secs(20);
                    let mine = count == 1
                        && !matches!(
                            part.kind,
                            Kind::Server { .. } | Kind::Client { .. } | Kind::Wait { .. }
                        );
                    if mine {
                        let said = self.outside(*n, part, true)?;
                        self.over(*n, part, said, began)?;
                        if at + 1 < in_game.len() {
                            let code = format!(
                                "game:GetService(\"TestService\")[\"{}Server\"]:SetAttribute(\"over\", {n}) return 42",
                                self.name
                            );
                            self.in_game("Server", &code)?;
                        }
                        break;
                    }
                    continue;
                }
                self.ended(*n, part, word == "good", &text, began.elapsed().as_millis() as u64)?;
                self.ended.last_mut().unwrap().files = files;
                break;
            }
            now = None;
        }
        Ok(())
    }

    /// `noerrors` alone: the game runs, and nobody asks it anything. Its first 3 seconds are heard.
    fn quiet_seconds(&mut self, _limit: Duration) -> Result<(), Stop> {
        if self.players.is_none() {
            self.in_game("Client", "return 42")?;
        }
        while self.next(Duration::from_secs(3), None)?.is_some() {}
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
        Ok(match &part.kind {
            Kind::Wait { .. } => Ok((String::new(), vec![])),
            Kind::Studio { tool, args } => {
                self.studio.tool(tool, args.clone()).map(|v| (crate::link::text(&v), vec![]))
            }
            _ => Err(format!("part {n}: not built yet")),
        })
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
            return self.note(n, part, some(text), None, vec![], ms);
        }
        let mut cut = text.splitn(3, '\0');
        let (prints, error, way) =
            (cut.next().unwrap_or(""), cut.next().unwrap_or(text), cut.next().unwrap_or(""));
        let (error, line) = self.words(error);
        // Where it came from: the agent's own lines and the game's modules, our own frames left out
        let frames =
            way.lines().map(|l| self.words(l).0).filter(|l| !l.is_empty() && !l.contains(OURS));
        let mut frames: Vec<String> = frames.collect();
        frames.dedup();
        let error = match (line, frames.as_slice()) {
            (_, []) => error,
            (Some(line), [one]) if *one == format!("line {line}") => error,
            _ => format!("{error} (from {})", frames.join(" < ")),
        };
        if error.contains(OURS) {
            return Err(Stop::Dead(format!("kit's own code failed in part {n}: {error}")));
        }
        self.note(n, part, some(prints), Some(error), vec![], ms)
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
        let what = self
            .text
            .get(part.line.wrapping_sub(1))
            .map_or("", |l| l.trim_start_matches(['-', '@', ' ']))
            .trim()
            .to_string();
        self.ended.push(Ended { n, line: part.line, what, ms, value, error: error.clone(), files });
        match error {
            Some(e) if !part.go_on => Err(Stop::Over(Verdict::Fail, format!("part {n}, {e}"))),
            _ => Ok(()),
        }
    }

    fn words(&self, text: &str) -> (String, Option<usize>) {
        own_words(&self.name, self.shift, self.text.len(), text)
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
                    "line {}: this part never gives Studio back: a loop without task.wait()?",
                    p.line
                ),
            ),
            _ => Stop::Dead("Studio hangs".into()),
        }
    }
}

const OURS: &str = "kit's own line";

/// An error in the agent's own words: `line 12:` for our names of his code. Gives his first line, too. Our own lines become `OURS`.
fn own_words(name: &str, shift: usize, lines: usize, text: &str) -> (String, Option<usize>) {
    let (mut out, mut rest, mut first) = (String::new(), text, None);
    while let Some(at) = rest.find(name) {
        let head = rest[..at].trim_end_matches("[string \"").trim_end_matches("TestService.");
        out += head;
        rest = &rest[at + name.len()..];
        let game = rest.strip_prefix("Server").or(rest.strip_prefix("Client"));
        let tail = game.unwrap_or(rest);
        let tail = tail.strip_prefix("\"]").unwrap_or(tail);
        let Some(number) = tail.strip_prefix(':') else { continue };
        let digits = number.len() - number.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let line: usize = number[..digits].parse().unwrap_or(0);
        let line = line.saturating_sub(if game.is_some() { shift + 1 } else { 0 });
        rest = &number[digits..];
        if (1..=lines + 1).contains(&line) {
            first = first.or(Some(line));
            out += &format!("line {line}");
        } else {
            out += OURS;
        }
    }
    ((out + rest).trim().to_string(), first)
}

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
        match line {
            Line::Print(t) => match t.strip_prefix(&self.name).and_then(|t| t.strip_prefix('|')) {
                Some(ours) => return self.word(ours),
                None => self.write("", &t),
            },
            Line::More(t) => self.write("  ", &t),
            Line::Warning(t) => {
                self.warnings += 1;
                self.write("warning: ", &t);
            }
            Line::Error(t) => {
                self.write("error: ", &t);
                if !self.errors.contains(&t) && self.errors.len() < 50 {
                    self.errors.push(t);
                }
            }
            Line::Noise => self.noise += 1,
            _ => {}
        }
        None
    }

    fn write(&mut self, kind: &str, text: &str) {
        let _ = writeln!(self.said, "{kind}{text}");
    }

    /// `3|good|1|2|text`: piece 1 of 2. They come in order; the word is whole with its last piece.
    fn word(&mut self, line: &str) -> Option<(usize, String, String)> {
        let mut cut = line.splitn(5, '|');
        let mut field = || cut.next().unwrap_or_default();
        let (n, word, k, of, text) = (field(), field(), field(), field(), field());
        if k == "1" {
            self.pieces.clear();
        }
        self.pieces += text;
        (k == of).then(|| (n.parse().unwrap_or(0), word.into(), unescaped(&self.pieces)))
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
    let until = |p: &Part| matches!(&p.kind, Kind::Server { until: Some(u) } | Kind::Client { until: Some(u) } if u.contains("R["));
    parts.iter().any(|p| p.code.contains("R[") || until(p))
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
        Ear {
            name: "KITab".into(),
            pieces: String::new(),
            said: vec![],
            errors: vec![],
            warnings: 0,
            noise: 0,
        }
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
        assert_eq!(
            String::from_utf8(ear.said).unwrap(),
            "the game says something\nKITzz|3|good|2|3|of another try\n"
        );
    }

    #[test]
    fn a_text_as_luau_writes_it() {
        assert_eq!(quoted("a \"b\"\\\n\r\0é"), "\"a \\\"b\\\"\\\\\\n\\r\\0é\"");
    }

    /// Red when our own code could be taken for the agent's: every number that is none of his lines is called ours.
    #[test]
    fn an_error_speaks_of_the_agents_own_lines() {
        let words = |t: &str| own_words("KITab", 200, 9, t);
        assert_eq!(
            words("TestService.KITabServer:205: attempt to index nil"),
            ("line 4: attempt to index nil".into(), Some(4))
        );
        assert_eq!(
            words("[string \"KITab\"]:4: Expected 'end'"),
            ("line 4: Expected 'end'".into(), Some(4))
        );
        assert_eq!(
            words("ReplicatedStorage.Shop:7: nil"),
            ("ReplicatedStorage.Shop:7: nil".into(), None)
        );
        assert_eq!(
            words("TestService.KITabServer:31 function run"),
            (format!("{OURS} function run"), None)
        );
        assert_eq!(words("TestService.KITabClient:215").0, OURS);
    }

    /// Red when a click for player 2 stands on another line than in the agent's text, or when our own lines count as his.
    #[test]
    fn a_game_with_more_players_asks_for_a_hand() {
        let text = "--@ job a\n--@ game players=2\n--@ client player=2\nlocal a = 1\nreturn a\n--@ click \"Buy\" player=2 --@ shot --@ key W 1s\n--@ server\nreturn 5\n--@ wait 1s\n--@ job b\n--@ server\n--@ game";
        let parts = &crate::job::read(text).unwrap()[0].parts;
        let Ok(both) = Play::scripts("KITab", text.lines().count(), parts, &[2, 3, 4, 5, 6, 7])
        else {
            panic!("they are not too long")
        };
        let line = |side: usize, what: &str| {
            let at = both[side][2].find(what).unwrap_or_else(|| panic!("{what}"));
            both[side][2][..at].matches('\n').count()
        };
        assert_eq!(line(0, "KIT.hand(3, {kind=\"click\", player=2, words=\"Buy\""), 6);
        assert_eq!(line(0, "KIT.hand(4, {kind=\"picture\", player=1,"), 6, "three on one line");
        assert_eq!(line(0, "KIT.hand(5, {kind=\"key\", player=1, key=\"W\", hold=1"), 6);
        assert_eq!((line(1, "local a = 1"), line(0, "return 5")), (4, 8));
        assert!(!both[1][2].contains("KIT.hand("), "only the server asks");
        for (side, ours) in [(0, "KIT.log(\"KITab|hello|"), (1, "KIT.log(\"KITab|hello|")] {
            assert!(line(side, ours) > text.lines().count() + 1);
        }
        assert!(both[0][1].contains("{n=3,kind=\"server\",") && both[0][1].contains("player=2}"));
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
        let place = PathBuf::from(std::env::var_os("KIT_PLACE").unwrap());
        let mut studio = Studio::start(&home).unwrap();
        for (n, file) in (1..).zip(std::env::var("KIT_JOBS").unwrap().split(';')) {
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
                let (cpu, began) = (studio.cpu(), Instant::now());
                let opened = studio.open(&copy);
                let ready = began.elapsed().as_secs_f64();
                job.begin().unwrap();
                println!("===== {file}: {}", one.title);
                let end = opened.map_or_else(End::Dead, |()| studio.play(&job, &one.parts));
                let dead = matches!(end, End::Dead(_));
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
                    studio.cpu() - cpu,
                    studio.gb(),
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
