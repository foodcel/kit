//! A job's text to its parts. Everything that can be wrong with a call before Studio is asked is found here, and is `BAD`.
//! Called by `main.rs` (to answer BAD at once) and by the hub (to play the job). What agents may write is `PAGE.md`.
//!
//! The one idea: be generous. An option may stand anywhere on its line, also behind `until <Luau>`; quotes are optional
//! where nothing gets unclear; a wrong word gets the nearest right one back. Agents write what looks natural, and every
//! refusal costs them a turn.

use std::path::PathBuf;
use std::time::Duration;

/// One job: a question with a copy of its place, played by one Studio.
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    /// Its title for the answer and the board: the words behind `--@ job`, else the first comment, else its first line of code.
    pub title: String,
    /// The parts above the first `--@ job` line come first in every job.
    pub parts: Vec<Part>,
}

/// One part. `R[n]` in later code is the value of the job's n-th part.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub kind: Kind,
    /// The line of the `--@` in the agent's text, from 1. `code` begins on it.
    pub line: usize,
    /// The Luau behind it and under it, as it was sent. Mostly its first line is empty.
    pub code: String,
    /// `max=20s`: 30 s when nothing is said (and the part's own time on top: `wait 45s`), 30 minutes at most.
    pub max: Duration,
    /// `try`: its error does not end the job.
    pub go_on: bool,
    /// `measure`: frame times while it runs.
    pub measure: bool,
    /// `player=2`; 1 when nothing is said.
    pub player: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Edit,
    /// `until`: the Luau that must become true first.
    Server {
        until: Option<String>,
    },
    Client {
        until: Option<String>,
    },
    Game {
        /// 0: the server alone, nobody joins.
        players: u8,
        size: Option<(u32, u32)>,
        web: bool,
    },
    Key {
        /// The name in `Enum.KeyCode`: `W`, `Space`, `Return`, `One`.
        key: String,
        hold: Duration,
    },
    Type {
        text: String,
    },
    Click {
        target: Target,
        hover: bool,
    },
    Wait {
        time: Duration,
    },
    Shot {
        /// Empty when nothing is said.
        name: String,
        /// Always `Workspace`, `Workspace.A.B` or `PlayerGui.Shop.Buy`, a name with a space as it is: `Workspace.Big Door`.
        of: Vec<String>,
        to: Option<PathBuf>,
        light: bool,
    },
    NoErrors,
    /// `None`: the place file itself.
    Save {
        to: Option<PathBuf>,
    },
    Keep,
    Diff {
        other: PathBuf,
    },
    Tree,
    Pull {
        place: PathBuf,
        dry: bool,
    },
    Publish {
        place: u64,
        draft: bool,
    },
    Cloud {
        place: u64,
    },
    /// Any other tool of Studio's own link.
    Studio {
        tool: String,
        args: serde_json::Value,
    },
}

/// What a click means: words on the screen, or a path from the player's side in the form of `Shot::of`.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Words(String),
    Path(String),
}

/// Each word | what agents call it instead | the options only it has | its right form, as a refusal shows it.
const WORDS: &str = "\
job|title name||--@ job title
edit|change build||--@ edit, its code on the lines under it
server|run play lua luau code script exec eval assert check expect print return until waituntil waitfor||--@ server until <Luau> max=20s, its code on the lines under it
client|local localscript||--@ client player=2, its code on the lines under it
game|start launch players size web phone tablet device|players size web|--@ game players=2 size=844x390 web
key|press hold keypress keydown move walk||--@ key W 2s
type|input text write||--@ type hello world
click|tap button press||--@ click \"Buy\"
hover|mouse||--@ hover \"Buy\"
wait|sleep delay pause||--@ wait 3s
shot|screenshot screen picture image photo capture snapshot look|of to light|--@ shot name of=Workspace.Door to=door.png light
noerrors|errors error log logs console output||--@ noerrors
save|store write|to|--@ save out.rbxl
keep|stay hold||--@ keep
diff|compare||--@ diff other.rbxl
tree|list ls outline contents explorer dump read source sources scripts hierarchy||--@ tree
pull|sync|dry|--@ pull edited.rbxl dry
publish|upload deploy|draft|--@ publish 123456 draft
cloud|||--@ cloud 123456, its code on the lines under it
studio|tool mcp||--@ studio tool {\"name\": \"value\"}";
/// Options with a value. All others are one bare word.
const VALUED: &str = "max player players size of to";

#[cfg(test)]
pub fn read(text: &str) -> Result<Vec<Job>, String> {
    read_on(&[], text)
}

/// All jobs of a text. An error has a line for each mistake: where, what stands there, what is right.
/// `before` are j812's parts for `kit do j812`: its edits can be saved, its players are there.
pub fn read_on(before: &[Part], text: &str) -> Result<Vec<Job>, String> {
    let (mut wrong, mut unknown) = (vec![], false);
    let job = |title| Job { title, parts: vec![] };
    // Each with its line. The first is what stands above every `--@ job`
    let mut jobs = vec![(1, job(String::new()))];
    for (at, head, code) in cut(text.trim_start_matches('\u{feff}')) {
        let (word, rest) = head.split_once(char::is_whitespace).unwrap_or((head, ""));
        let word = word.trim_end_matches(':').to_lowercase();
        let row = rows().find(|r| r[0] == word);
        let mut line = Line { row: row.unwrap_or_default(), options: vec![], say: vec![] };
        if word == "job" {
            let title = unquote(&line.options(rest));
            jobs.push((at, job(title)));
        } else if row.is_some() {
            let part = line.part(rest, at, code);
            jobs.last_mut().unwrap().1.parts.push(part);
        } else if at > 0 {
            unknown = true;
            line.say.push(right_word(&word));
        }
        wrong.extend(line.say.into_iter().map(|say| (at, say)));
        if !has("edit server client cloud", &word) && !(row.is_none() && at > 0) {
            wrong.extend(dead(at, code));
        }
        let job = &mut jobs.last_mut().unwrap().1;
        if job.title.is_empty() {
            job.title = title_of(code);
        }
    }
    if jobs.len() > 2 && !before.is_empty() {
        let say = "a second job would meet what the first did in that one game. Right: one job, or all on the place";
        wrong.push((jobs[2].0, say.into()));
    }
    if jobs.len() > 1 {
        let shared = jobs.remove(0).1.parts;
        for (_, job) in &mut jobs {
            job.parts.splice(0..0, shared.clone());
        }
    }
    for (at, job) in &mut jobs {
        if job.title.is_empty() {
            job.title = plan(job);
        }
        if !unknown {
            wrong.extend(misfits(*at, before, &job.parts));
        }
    }
    wrong.sort();
    wrong.dedup(); // a part above all jobs was looked at once for each
    if wrong.is_empty() {
        return Ok(jobs.into_iter().map(|j| j.1).collect());
    }
    let lines = wrong.iter().map(|(at, say)| format!("line {at}: {say}"));
    let mut lines: Vec<_> = lines.take(10).collect();
    if wrong.len() > 10 {
        lines.push(format!("and {} more", wrong.len() - 10));
    }
    Err(lines.join("\n"))
}

/// The words of a job's parts for the board: `edit, server, shot`.
pub fn plan(job: &Job) -> String {
    let words = job.parts.iter().map(|part| match &part.kind {
        Kind::Click { hover: true, .. } => "hover".into(),
        // The kind's own name as it stands in the code: `Save { to: None }` is `save`
        kind => format!("{kind:?} ").to_lowercase().split(' ').take(1).collect(),
    });
    words.collect::<Vec<String>>().join(", ")
}

/// These start the game. What stands behind the first of them belongs to the game, too.
pub fn starts(kind: &Kind) -> bool {
    use Kind::*;
    matches!(
        kind,
        Server { .. }
            | Client { .. }
            | Game { .. }
            | Key { .. }
            | Type { .. }
            | Click { .. }
            | Wait { .. }
    )
}

/// Not for a game with `players=0`.
fn needs_a_player(part: &Part) -> bool {
    use Kind::*;
    match &part.kind {
        Client { .. } | Key { .. } | Type { .. } | Click { .. } => true,
        Shot { of, light, .. } => *light || !of.iter().any(|of| of.starts_with("Workspace")),
        Game { players: 0, size, .. } => size.is_some(),
        _ => part.player > 1,
    }
}

/// What only the whole job shows.
fn misfits(at: usize, before: &[Part], parts: &[Part]) -> Vec<(usize, String)> {
    if parts.is_empty() {
        return vec![(at, "this job has no part. Right: one under it, like --@ shot".into())];
    }
    let mut wrong = vec![];
    let all = || before.iter().chain(parts);
    let (mut players, mut saved, mut game) = (1, vec![], None);
    let nobody = all().any(|p| matches!(p.kind, Kind::Game { players: 0, .. }));
    for (n, part) in all().enumerate() {
        let mut say = |text: String| wrong.push((part.line, text));
        if nobody && n >= before.len() && needs_a_player(part) {
            say("this needs a player, and `players=0` is the server alone. Right: --@ game without it".into())
        }
        match &part.kind {
            Kind::Tree if n >= before.len() && parts.len() > 1 => {
                say("`tree` reads the file as it lies there and stands alone in its job. Right: --@ job of its own; in a changed place or a game ask with Luau: --@ server"
                    .into())
            }
            Kind::Game { players: p, .. } => {
                players = players.max(*p);
                match game.replace(n) {
                    Some(first) if first < before.len() && n >= before.len() => {
                        say("the job you go on with has its game already. Right: a new call with the place".into())
                    }
                    Some(_) if n >= before.len() => {
                        say("a second game in one job. Right: put it into a job of its own: --@ job phone".into())
                    }
                    _ => {}
                }
            }
            _ if n < before.len() => continue,
            Kind::Edit if before.iter().any(|p| starts(&p.kind)) => {
                say("`edit` comes before the game, and this job's game runs already. Right: a new call with the place, or --@ server"
                    .into())
            }
            Kind::Edit if all().take(n).any(|p| starts(&p.kind)) => {
                say("`edit` comes before the game, and a line above it has started the game. Right: move it up, or --@ server"
                    .into())
            }
            Kind::Save { to } if saved.contains(&to) => {
                say("a second `save` to the same file. Right: one, it is done at the end".into())
            }
            Kind::Save { to: None } if !all().any(|p| p.kind == Kind::Edit) => {
                say("`save` keeps what edit parts changed, here is none. Right: --@ edit above it"
                    .into())
            }
            Kind::Save { to } => saved.push(to),
            _ => {}
        }
        if part.player > players {
            let p = part.player;
            say(format!(
                "`player={p}`, but players={players}. Right: --@ game players={p} above it"
            ));
        }
    }
    wrong
}

/// The text cut at its `--@`: line, what stands behind it, code under it. Line 0 is above them all.
fn cut(text: &str) -> Vec<(usize, &str, &str)> {
    let (mut pieces, mut start, mut end) = (vec![(0, "", "")], 0, 0);
    for (n, row) in text.split_inclusive('\n').enumerate() {
        end += row.len();
        if let Some(heads) = row.trim_start().strip_prefix("--@") {
            // Several on one line come from a call in quotes: '--@ click "Next" --@ shot'
            pieces.extend(heads.split(" --@").map(|head| (n + 1, head.trim(), "")));
            start = end;
        }
        pieces.last_mut().unwrap().2 = &text[start..end];
    }
    if pieces.len() == 1 && !real(text).is_empty() {
        pieces[0].1 = "edit";
    }
    pieces
}

/// One line while it is read. What is still in `options` at the end does not belong there.
struct Line {
    row: [&'static str; 4],
    options: Vec<(String, String)>,
    say: Vec<String>,
}

impl Line {
    fn part(&mut self, rest: &str, line: usize, code: &str) -> Part {
        let word = self.row[0];
        let luau = rest.split_once("until").filter(|_| has("server client", word));
        let until = luau.map(|(_, luau)| self.luau(luau));
        // `--@ server return 1`: its code may begin on this very line
        let here = until.is_none() && has("edit server client", word);
        let (rest, first) = if here { self.ahead(rest) } else { (rest, String::new()) };
        if until.as_deref() == Some("") {
            self.need::<()>(None, "", "Luau expression behind `until`");
        }
        let text = self.options(luau.map_or(rest, |l| l.0));
        let bare = unquote(&text);
        let [web, dry, draft, light] = ["web", "dry", "draft", "light"].map(|o| self.flag(o));
        let [go_on, measure] = ["try", "measure"].map(|o| self.flag(o));
        let mut own = Duration::ZERO;
        let takes_none = has("edit server client noerrors keep tree", word);
        let mut left = if takes_none { &text } else { "" };
        let kind = match word {
            "type" => Kind::Type { text: self.words(bare) },
            "click" | "hover" => {
                let words = self.words(bare);
                let path = path(&words).filter(|_| words.contains('.'));
                let target = path.map_or(Target::Words(words), Target::Path);
                let hover = word == "hover";
                Kind::Click { target, hover }
            }
            "game" => {
                // A wrong number counts as 8, so that no `player=2` is called wrong, too
                let players = match self.take("players") {
                    None => 1,
                    Some(p) if p == "0" => 0,
                    Some(p) => self.count(&p).unwrap_or(8),
                };
                let size = self.take("size").map(|s| s + &text); // `844 x 390` is cut at its spaces
                if size.is_none() {
                    left = &text;
                }
                let what = "width x height in pixels, 7680x4320 at most";
                let size = size.map(|s| self.need(sides(&s), &s, what));
                Kind::Game { players, size, web }
            }
            "key" => {
                let (name, time) = text.split_once(' ').unwrap_or((&text, "100ms")); // a short press
                own = self.time(time);
                let what = "key. One a line, named as in Enum.KeyCode, like LeftShift";
                let (key, hold) = (self.need(key(&unquote(name)), name, what), own);
                Kind::Key { key, hold }
            }
            "wait" => {
                own = self.time(&bare);
                Kind::Wait { time: own }
            }
            "shot" => {
                let (mut name, mut of, mut to) = (bare, self.take("of"), self.take("to"));
                if of.is_none() && name.contains('.') && path(&name).is_some() {
                    of = Some(std::mem::take(&mut name)); // only its `of=` is missing
                } else if to.is_none() && name.ends_with(".png") {
                    to = Some(std::mem::take(&mut name));
                }
                let of = of.iter().flat_map(|of| of.split(','));
                let what = "path that begins with Workspace or PlayerGui";
                let of = of.map(|p| self.need(path(p), p, what)).collect();
                let to = to.map(|to| self.file(&to, "png"));
                Kind::Shot { name, of, to, light }
            }
            "save" => {
                let to = Some(bare).filter(|t| !t.is_empty());
                let to = to.or_else(|| self.take("to"));
                let to = to.map(|to| self.file(&to, "rbxl rbxlx rbx"));
                Kind::Save { to }
            }
            "diff" => {
                let other = self.words(bare).into();
                Kind::Diff { other }
            }
            "pull" => {
                let place = self.file(&bare, "rbxl rbxlx rbx");
                Kind::Pull { place, dry }
            }
            "publish" | "cloud" => {
                let place = bare.parse().ok().filter(|n| *n > 0);
                let place = self.need(place, &bare, "number of a place");
                if word == "cloud" && real(code).is_empty() {
                    self.need::<()>(None, "", "line of code under it");
                }
                match word {
                    "cloud" => Kind::Cloud { place },
                    _ => Kind::Publish { place, draft },
                }
            }
            "studio" => {
                let (tool, json) = text.split_at(text.find('{').unwrap_or(text.len()));
                let args = serde_json::from_str(if json.is_empty() { "{}" } else { json }).ok();
                let tool = unquote(tool.trim());
                let args = args.filter(|_| !tool.is_empty() && !tool.contains(' '));
                let args = self.need(args, &text, "name of a tool with JSON");
                Kind::Studio { tool, args }
            }
            "server" => Kind::Server { until },
            "client" => Kind::Client { until },
            "edit" => Kind::Edit,
            "keep" => Kind::Keep,
            "tree" => Kind::Tree,
            _ => Kind::NoErrors,
        };
        let usual = (own + Duration::from_secs(30)).min(Duration::from_secs(1800));
        let max = self.take("max").map_or(usual, |max| self.time(&max));
        let player = self.take("player").map_or(1, |p| self.count(&p).unwrap_or(1));
        self.nothing_left(left);
        let code = if line == 0 { code.into() } else { format!("{first}\n{code}") };
        Part { kind, line, code, max, go_on, measure, player }
    }

    /// Takes the options off a line, wherever they stand, and gives back the rest. Several spaces in a
    /// row become one, except in quotes.
    fn options(&mut self, text: &str) -> String {
        let mut all = tokens(text);
        let name = |t: &str| t.starts_with(char::is_uppercase) && !t.contains('='); // a `Street Light` is no option
        all.retain(|token| {
            let option = self.option(token);
            let of = self.options.iter().position(|o| o.0 == "of" && self.row[0] == "shot");
            let Some(of) = of.filter(|_| option.is_none() || name(token)) else {
                self.options.extend(option.clone());
                return option.is_none();
            };
            // `of=Workspace.Front Door`: a word behind a path belongs to it.
            if of + 1 == self.options.len() {
                self.options[of].1 += &format!(" {token}");
            } else {
                self.say(format!(
                    "`{token}` stands too far behind: the name of a picture comes before `of=`"
                ));
            }
            false
        });
        let rest = all.join(" ");
        let words = has("type click hover", self.row[0]) && unquote(&rest) == rest;
        if words && !rest.is_empty() && self.options.iter().any(|o| o.1.is_empty()) {
            self.say(format!("`{text}`: an option or a word? Put the words in quotes"));
        }
        rest
    }

    /// `--@ server try return 1 max=5s`: what stands before the code that begins on this line, and that code. Mostly there is none.
    fn ahead<'a>(&mut self, rest: &'a str) -> (&'a str, String) {
        let own =
            |t: &&str| has("try measure", t) || t.starts_with("max=") || t.starts_with("player=");
        let mut code = rest.trim_start();
        while let Some(option) = tokens(code).first().copied().filter(own) {
            code = code[option.len()..].trim_start();
        }
        // A title or a slip has none of these
        if !code.contains(['(', '=']) && !code.starts_with("return ") {
            return (rest, String::new());
        }
        (&rest[..rest.len() - code.len()], self.luau(code))
    }

    /// Takes the options off the end of Luau, only where they can not be Luau: ` max=1` never is, `try`
    /// can be a name where a value is missing.
    fn luau(&mut self, text: &str) -> String {
        let mut text = text.trim();
        while let [ahead @ .., last] = &tokens(text)[..]
            && !ahead.last().is_some_and(|t| has("and or not", t))
            && let Some(option) = self.option(last)
        {
            self.options.push(option);
            text = text[..text.len() - last.len()].trim_end();
        }
        text.into()
    }

    /// `max=20s`, `try`, and an `x=1` nobody knows where it can be nothing else: it is named later.
    fn option(&self, token: &str) -> Option<(String, String)> {
        let (key, value) = token.split_once('=').unwrap_or((token, ""));
        let (key, value) = (key.trim().to_lowercase(), value.trim());
        let bare = !token.contains('=');
        let own =
            has(self.row[2], &key) || self.row[0] != "job" && has("max try measure player", &key);
        let foreign = !bare && !has("job type click hover studio", self.row[0]);
        let foreign = foreign && key.chars().all(char::is_alphanumeric);
        let luau = value.starts_with('=') || value.ends_with([')', '}', ']']);
        let is_one = own && bare != has(VALUED, &key) || foreign;
        (is_one && !luau).then(|| (key, value.into()))
    }

    fn say(&mut self, what: String) {
        self.say.push(format!("{what}. Right: {}", self.row[3]));
    }

    /// The value, or the mistake that there is none.
    fn need<T: Default>(&mut self, value: Option<T>, text: &str, what: &str) -> T {
        match text {
            _ if value.is_some() => {}
            "" => self.say(format!("missing: a {what}")),
            _ => self.say(format!("`{text}` is no {what}")),
        }
        value.unwrap_or_default()
    }

    fn words(&mut self, text: String) -> String {
        let words = Some(text.clone()).filter(|t| !t.is_empty() && !t.starts_with('"'));
        self.need(words, &text, "text in one pair of quotes, or without any")
    }

    fn time(&mut self, text: &str) -> Duration {
        let units = [("ms", 1.), ("s", 1e3), ("sec", 1e3), ("m", 6e4), ("min", 6e4), ("", 1e3)];
        let number = |unit| text.strip_suffix(unit)?.trim().parse::<f64>().ok();
        let time = units.iter().find_map(|(unit, ms)| Some(number(*unit)? * ms));
        let time = time.filter(|ms| (1.0..=1.8e6).contains(ms));
        let time = time.map(|ms| Duration::from_millis(ms as u64));
        self.need(time, text, "time like 20s, 500ms or 2m, 30m at most")
    }

    fn count(&mut self, text: &str) -> Option<u8> {
        let count = text.parse().ok().filter(|n| (1..=8).contains(n));
        self.need(count, text, "number from 1 to 8, Studio has no more players");
        count
    }

    fn file(&mut self, text: &str, endings: &str) -> PathBuf {
        let ending = text.rsplit('.').next().unwrap().to_lowercase();
        let file = has(endings, &ending).then(|| text.into());
        self.need(file, text, &format!("file that ends in .{}", endings.replace(' ', ", .")))
    }

    fn take(&mut self, key: &str) -> Option<String> {
        let at = self.options.iter().position(|o| o.0 == key)?;
        Some(unquote(&self.options.remove(at).1))
    }

    fn flag(&mut self, key: &str) -> bool {
        let flag = self.options.iter().any(|o| o.0 == key && o.1.is_empty());
        flag && self.take(key).is_some()
    }

    fn nothing_left(&mut self, rest: &str) {
        let options = std::mem::take(&mut self.options).into_iter();
        let left: String = options.map(|(key, value)| format!("{key}={value} ")).collect();
        let left = left + rest;
        if !left.is_empty() {
            self.say(format!("`{}` does not belong here", left.trim()));
        }
    }
}

fn rows() -> impl Iterator<Item = [&'static str; 4]> {
    let row = |row: &'static str| row.split('|').collect::<Vec<_>>().try_into().unwrap();
    WORDS.lines().map(row)
}

fn has(list: &str, word: &str) -> bool {
    list.split(' ').any(|w| w == word && !w.is_empty())
}

/// `Workspace.A`, `PlayerGui.A`. What stands in StarterGui is seen by a player as his copy in PlayerGui.
fn path(text: &str) -> Option<String> {
    let text = unquote(text.trim());
    let lower = text.to_ascii_lowercase();
    let mut path = lower.as_str();
    for front in ["game.", "players.", "localplayer."] {
        path = path.strip_prefix(front).unwrap_or(path);
    }
    let roots =
        [("workspace", "Workspace"), ("playergui", "PlayerGui"), ("startergui", "PlayerGui")];
    let (rest, root) = roots.iter().find_map(|(r, root)| Some((path.strip_prefix(r)?, root)))?;
    let rest = &text[text.len() - rest.len()..];
    let whole =
        rest.is_empty() || rest.starts_with('.') && !rest.split('.').skip(1).any(str::is_empty);
    whole.then(|| format!("{root}{rest}"))
}

/// The limits are those of Studio's own Device Simulator.
fn sides(text: &str) -> Option<(u32, u32)> {
    let text = text.to_lowercase().replace(' ', "");
    let (width, height) = text.split_once('x')?;
    let (width, height) = (width.parse().ok()?, height.parse().ok()?);
    ((1..=7680).contains(&width) && (1..=4320).contains(&height)).then_some((width, height))
}

fn key(text: &str) -> Option<String> {
    let name = text.to_lowercase().replace("enum.keycode.", "").replace("arrow", "");
    let short = [("enter", "return"), ("esc", "escape"), ("ctrl", "leftcontrol")];
    let short = short.iter().chain(&[("shift", "leftshift"), ("alt", "leftalt")]);
    let name = short.clone().find(|s| s.0 == name).map_or(name.as_str(), |s| s.1);
    // The number of a key with one character is that character: `1` is One, `/` is Slash
    let sign = name.chars().next().filter(|c| c.is_ascii() && name.len() == 1);
    let mut keys = rbx_reflection_database::get().unwrap().enums["KeyCode"].items.iter();
    let key =
        keys.find(|(k, n)| k.eq_ignore_ascii_case(name) || sign.is_some_and(|c| c as u32 == **n));
    Some(key?.0.to_string())
}

fn right_word(word: &str) -> String {
    // How many letters are left between the same beginning and the same end
    let far = |name: &str| {
        let same = (1..=name.len()).take_while(|n| word.get(..*n) == name.get(..*n)).count();
        let end = (0..name.len()).rev().take_while(|n| word.ends_with(&name[*n..])).count();
        name.len().max(word.len()).saturating_sub(same + end)
    };
    let near = rows().filter(|r| far(r[0]) <= 2 && word.len() > 3).min_by_key(|r| far(r[0]));
    let names: Vec<_> = rows().map(|r| r[0]).collect();
    match rows().find(|r| has(r[1], word)).or(near) {
        _ if has("test tests spec specs", word) => {
            let right = "write it as code: --@ server, then a loop over the spec modules";
            format!("there is no part `{word}`. Right: {right}")
        }
        Some(row) => format!("there is no part `{word}`. Right: {}", row[3]),
        None => format!("there is no part `{word}`. There are: {}", names.join(", ")),
    }
}

/// Cut at spaces, but not in quotes and not around `=` and `,`.
fn tokens(text: &str) -> Vec<&str> {
    let (mut all, mut start, mut quote) = (vec![], 0, None);
    for (at, c) in text.char_indices() {
        let (before, rest) = (text[start..at].trim(), &text[at + c.len_utf8()..]);
        if matches!(c, '"' | '\'') && (quote == Some(c) || quote.is_none() && rest.contains(c)) {
            quote = if quote.is_none() { Some(c) } else { None };
        }
        let joined = before.ends_with(['=', ',']) || rest.trim_start().starts_with(['=', ',']);
        if c.is_whitespace() && quote.is_none() && !joined {
            all.push(before);
            start = at;
        }
    }
    all.push(text[start..].trim());
    all.retain(|t| !t.is_empty());
    all
}

/// Without the one pair of quotes around it, if there is one.
fn unquote(text: &str) -> String {
    let inner = |q: char| text.strip_prefix(q)?.strip_suffix(q);
    let inner = inner('"').or_else(|| inner('\''));
    inner.filter(|t| !t.contains(&text[..1])).unwrap_or(text).into()
}

/// The code from its first line that is neither empty nor a comment.
fn real(code: &str) -> &str {
    let code = code.trim_start();
    match code.strip_prefix("--") {
        Some(long) if long.starts_with("[[") => real(long.split_once("]]").unwrap_or_default().1),
        Some(comment) => real(comment.split_once('\n').unwrap_or_default().1),
        None => code,
    }
}

/// The mistake of code that stands where none runs.
fn dead(at: usize, code: &str) -> Option<(usize, String)> {
    let first = real(code).lines().next()?.trim_end();
    let at = at + 1 + code[..code.len() - real(code).len()].matches('\n').count();
    Some((
        at,
        format!(
            "`{first}` stands under no part that runs code. Right: put --@ server above line {at}"
        ),
    ))
}

/// The first comment, else the first line of code.
fn title_of(code: &str) -> String {
    let comments = code.lines().filter_map(|l| l.trim().strip_prefix("--"));
    let mut comments = comments.map(|l| l.trim_matches(['-', '[', ']', '!', ' ']));
    let comment = comments.find(|l| !l.is_empty());
    comment.or(real(code).lines().next()).unwrap_or("").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(text: &str) -> Part {
        let before = (!text.contains("game")).then_some(game(8)); // its second game would be wrong
        let mut jobs = read_on(before.as_slice(), text).unwrap_or_else(|e| panic!("{text}\n{e}"));
        jobs.remove(0).parts.remove(0)
    }

    fn game(players: u8) -> Part {
        read(&format!("--@ game players={players}")).unwrap().remove(0).parts.remove(0)
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    /// The example of PAGE.md, and every heredoc and one-line call of seventeen agents who knew one of its forms.
    /// Wrong are 9 times `test`, 4 times two games in one job, 2 times code under `noerrors`, once a remark in the text.
    #[test]
    fn what_agents_wrote() {
        let (mut good, mut bad) = (0, vec![]);
        for name in "../../PAGE w1 w2 w3 w4 w5 x1 x2 x3 x4 y1 y2 y3 z1 z2 z3 p1 p2".split(' ') {
            let page = std::fs::read_to_string(format!("tests/texts/{name}.md"))
                .unwrap()
                .replace("\r\n", "\n");
            let heredocs =
                page.split("<<'EOF'\n").skip(1).map(|t| t.split("EOF\n").next().unwrap());
            let lines = page
                .lines()
                .filter_map(|l| l.strip_prefix("kit do ")?.split_once('\'')?.1.strip_suffix('\''));
            for text in heredocs.chain(lines.filter(|l| l.starts_with("--@"))) {
                match read(text) {
                    Ok(jobs) => {
                        good += 1;
                        // Not one letter of the code is lost, and every line number is the agent's
                        for part in jobs.iter().flat_map(|j| &j.parts) {
                            let under: String =
                                text.split_inclusive('\n').skip(part.line).collect();
                            let below = part.code.split_once('\n').filter(|_| part.line > 0);
                            let code = below.map_or(&*part.code, |(_, below)| below);
                            assert!(under.starts_with(code));
                            assert!(
                                under[code.len()..].is_empty()
                                    || under[code.len()..].starts_with("--@")
                            );
                            if let Kind::Server { until: Some(u) }
                            | Kind::Client { until: Some(u) } = &part.kind
                            {
                                assert!(!u.contains("max=") && !u.ends_with("try"), "{u}");
                            }
                        }
                    }
                    Err(e) => bad.push(format!("{name} {e}")),
                }
            }
        }
        println!("{good} right, wrong:\n{}", bad.join("\n"));
        let count = |what: &str| bad.iter().filter(|b| b.contains(what)).count();
        let found = ["no part `test`", "a second game", "`assert(", "`why: "].map(count);
        assert_eq!((found, bad.len(), good), ([9, 4, 2, 1], 16, 293));
    }

    #[test]
    fn options_and_luau() {
        for (line, until, max, go_on) in [
            (
                "--@ server until workspace.Door.Open.Value max=20s",
                "workspace.Door.Open.Value",
                20,
                false,
            ),
            ("  --@Server MAX = 2m try until a.b == 1", "a.b == 1", 120, true),
            ("--@ server: until x.Value try max=20", "x.Value", 20, true),
            ("--@ server until x == try", "x == try", 30, false),
            ("--@ server until x ~= nil and try", "x ~= nil and try", 30, false),
            ("--@ server until f({ max=20 })", "f({ max=20 })", 30, false),
            ("--@ server until f{ max=20}", "f{ max=20}", 30, false),
            ("--@ server until x.y==20", "x.y==20", 30, false),
            ("--@ server until x.Name == \"a max=3\"", "x.Name == \"a max=3\"", 30, false),
        ] {
            let part = one(line);
            assert_eq!(part.kind, Kind::Server { until: Some(until.into()) }, "{line}");
            assert_eq!((part.max, part.go_on), (secs(max), go_on), "{line}");
        }
        assert_eq!(one("--@ client until x player=2").player, 2);
        assert_eq!(one("--@ wait 45s").max, secs(75));
        assert_eq!(one("--@ wait 30m").max, secs(1800));
        assert_eq!(one("--@ wait 500ms").kind, Kind::Wait { time: Duration::from_millis(500) });
    }

    #[test]
    fn natural_forms() {
        // Code on the line of its part, its options before or behind it
        let here = one("--@ server try return workspace.Door.Value max=5s");
        assert_eq!(here.code, "return workspace.Door.Value\n");
        assert_eq!((here.go_on, here.max), (true, secs(5)));
        assert_eq!(
            one("--@ server workspace.A.Value=5\nreturn 1").code,
            "workspace.A.Value=5\nreturn 1"
        );
        for size in ["844x390", "844 x 390", "844X390", "\"844x390\""] {
            let kind = one(&format!("--@ game web size={size} players=2")).kind;
            assert_eq!(
                kind,
                Kind::Game { players: 2, size: Some((844, 390)), web: true },
                "{size}"
            );
        }
        for (text, right) in [
            ("w", "W"),
            ("space", "Space"),
            ("Enter", "Return"),
            ("Enum.KeyCode.E", "E"),
            ("1", "One"),
        ] {
            assert_eq!(
                one(&format!("--@ key {text} 2 s")).kind,
                Kind::Key { key: right.into(), hold: secs(2) }
            );
        }
        assert_eq!(one("--@ key W").max, Duration::from_millis(30_100));
        let click = |text: &str| match one(&format!("--@ click {text}")).kind {
            Kind::Click { target: Target::Words(w), .. } => format!("words {w}"),
            Kind::Click { target: Target::Path(p), .. } => p,
            _ => unreachable!(),
        };
        for text in [
            "Buy now",
            "\"Buy now\"",
            "'Buy now' try",
            "Buy now max=5s",
            "player=2 Buy now",
            "try \"Buy now\"",
        ] {
            assert_eq!(click(text), "words Buy now", "{text}");
        }
        assert_eq!(click("Don't try. Game. Over"), "words Don't try. Game. Over");
        assert_eq!(click("StarterGui.Shop.Buy"), "PlayerGui.Shop.Buy");
        for front in ["", "LocalPlayer.", "game.Players.LocalPlayer.", "game.players.localPlayer."]
        {
            assert_eq!(click(&format!("{front}PlayerGui.Shop.Buy")), "PlayerGui.Shop.Buy");
        }
        let shot = |name: &str, of: &[&str], to: Option<&str>, light| Kind::Shot {
            name: name.into(),
            of: of.iter().map(|p| p.to_string()).collect(),
            to: to.map(Into::into),
            light,
        };
        let door = ["Workspace.Door", "Workspace.Big Door"];
        assert_eq!(
            one("--@ shot red one of=workspace.Door, \"game.Workspace.Big Door\" light").kind,
            shot("red one", &door, None, true)
        );
        assert_eq!(
            one("--@ shot of=workspace.Door,Workspace.Big Door to=a.png").kind,
            shot("", &door, Some("a.png"), false)
        );
        assert_eq!(
            one("--@ shot lamp of=Workspace.Town.Street Light light").kind,
            shot("lamp", &["Workspace.Town.Street Light"], None, true)
        );
        assert_eq!(one("--@ shot Workspace.Door").kind, shot("", &door[..1], None, false));
        assert_eq!(one("--@ shot a.png").kind, shot("", &[], Some("a.png"), false));
        assert_eq!(one("--@ type  a = b, \"c\"").kind, Kind::Type { text: "a = b, \"c\"".into() });
        let studio =
            Kind::Studio { tool: "find".into(), args: serde_json::json!({"a": {"b": "max=1"}}) };
        assert_eq!(one("--@ studio find {\"a\": {\"b\": \"max=1\"}} max=5s").kind, studio);
        assert_eq!(
            one("--@ save My Town.rbxl").kind,
            Kind::Save { to: Some("My Town.rbxl".into()) }
        );
        assert_eq!(
            one("--@ pull edited.rbxl dry").kind,
            Kind::Pull { place: "edited.rbxl".into(), dry: true }
        );
    }

    #[test]
    fn jobs_and_titles() {
        let jobs = read("--@ edit\nlocal a = 1\n\n--@ job red\n-- why\n--@ shot\n--@ JOB\n--@ client\n -- is it blue?\nreturn 1").unwrap();
        assert_eq!(jobs[0].title, "red");
        assert_eq!(
            (jobs[1].title.as_str(), plan(&jobs[1])),
            ("is it blue?", "edit, client".into())
        );
        assert_eq!(jobs[1].parts[0].code, "\nlocal a = 1\n\n");
        let code = &read("\u{feff}return 1\r\n").unwrap()[0];
        assert_eq!(
            (code.title.as_str(), &code.parts[0].kind, code.parts[0].line),
            ("return 1", &Kind::Edit, 0)
        );
        assert_eq!(
            plan(&read("--@ click \"Next\" --@ hover X --@ shot --@ noerrors").unwrap()[0]),
            "click, hover, shot, noerrors"
        );
        assert!(read_on(&[game(1)], "--@ game").unwrap_err().contains("a new call with the place"));
        let start = &read("--@ server\n--@ client\n--@ wait 5s player=1").unwrap()[0];
        assert_eq!(start.parts[0].kind, Kind::Server { until: None });
        // Going on from j812: its edits can be saved, its second player is there
        let before = read("--@ edit\nx()\n--@ game players=2").unwrap().remove(0).parts;
        assert!(read_on(&before, "--@ shot player=2\n--@ noerrors\n--@ save").is_ok());
    }

    /// Run with `--nocapture` to read every sentence as an agent gets it.
    #[test]
    fn mistakes() {
        for (text, parts) in [
            ("", &["line 1: this job has no part"][..]),
            ("--@ screenshot", &["line 1: there is no part `screenshot`. Right: --@ shot"]),
            ("--@ run\nreturn 1", &["`run`. Right: --@ server"]),
            ("--@ play", &["`play`. Right: --@ server"]),
            ("--@ srever\n--@ save", &["line 1: there is no part `srever`. Right: --@ server"]),
            ("--@ test Shop", &["`test`. Right: write it as code: --@ server"]),
            (
                "--@ game size=9x9\n--@ job a\n--@ game players=2\n--@ shot player=2",
                &["line 3: a second game in one job"],
            ),
            ("--@ tree\n--@ shot", &["line 1: `tree` reads the file"]),
            ("--@ tree Workspace", &["`Workspace` does not belong here"]),
            ("--@ banana", &["There are: job, edit"]),
            ("return 1\n--@ shot", &["line 1: `return 1` stands under no part"]),
            (
                "--@ job a\n\n-- fine\nreturn 1\n--@ shot",
                &["line 4: `return 1` stands under no part"],
            ),
            ("--@ job a\n--@ job b\n--@ shot", &["line 1: this job has no part"]),
            (
                "--@ game\n--@ noerrors\nassert(x)",
                &[
                    "line 3: `assert(x)` stands under no part that runs code. Right: put --@ server above line 3",
                ],
            ),
            ("--@ key ü", &["`ü` is no key"]),
            ("--@ wait", &["missing: a time"]),
            ("--@ key W 2 hours", &["`2 hours` is no time"]),
            ("--@ key LeftShift+W 2s", &["`LeftShift+W` is no key. One a line"]),
            ("--@ server max=2h", &["`2h` is no time"]),
            ("--@ server max=31m", &["30m at most"]),
            ("--@ server until max=5s", &["missing: a Luau expression"]),
            ("--@ server until x maxx=5s", &["`maxx=5s` does not belong here"]),
            ("--@ server does it open", &["`does it open` does not belong"]),
            ("--@ server\nx()\n--@ save", &["line 3: `save` keeps what"]),
            (
                "--@ edit\nx()\n--@ wait 3s\n--@ edit\ny()",
                &["line 4: `edit` comes before the game"],
            ),
            ("--@ edit\n--@ save\n--@ save", &["line 3: a second `save`"]),
            ("--@ edit\n--@ save size=1x1", &["line 2: `size=1x1` does not belong here"]),
            ("--@ save out.txt", &["`out.txt`"]),
            ("--@ publish draft", &["missing: a number of a place"]),
            ("--@ cloud 5", &["missing: a line of code"]),
            ("--@ game players=2\n--@ shot player=3", &["line 2: `player=3`, but players=2"]),
            (
                "--@ client\nx()\n--@ game players=0 size=9x9\n--@ server\nx()\n--@ shot\n--@ shot of=Workspace.A",
                &[
                    "line 1: this needs a player",
                    "line 3: this needs a player",
                    "line 6: this needs a player",
                ],
            ),
            (
                "--@ game players=9 size=844\n--@ client player=2",
                &["`844` is no width", "`9` is no number"],
            ),
            ("--@ click Buy try", &["Put the words in quotes"]),
            ("--@ click \"Buy\" \"Sell\"", &["one pair of quotes"]),
            ("--@ shot a of=Workspace.Big light Door", &["`Door` stands too far behind"]),
            ("--@ shot of=Door light=no", &["`Door` is no path", "`light=no`"]),
            ("--@ studio find {a}", &["is no name of a tool with JSON"]),
        ] {
            let said = read(text).expect_err(text);
            println!("{text}\n    {}\n", said.replace('\n', "\n    "));
            assert_eq!(said.lines().count(), parts.len(), "{text}\n{said}");
            parts.iter().for_each(|p| assert!(said.contains(p), "{text}\n{said}"));
        }
        let many = read(&"--@ wait\n".repeat(13)).unwrap_err();
        assert!(many.lines().count() == 11 && many.ends_with("and 3 more"), "{many}");
    }
}
