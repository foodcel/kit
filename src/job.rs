//! A job's text to its parts. Everything that can be wrong with a call before Studio is asked is found here, and is `BAD`.
//! Called by `main.rs` (to answer BAD at once) and by the hub (to play the job). What agents may write is `PAGE.md`.
//!
//! The one idea: be generous. An option may stand anywhere on its line, also behind `until <Luau>`; quotes are optional
//! where nothing gets unclear; a wrong word gets the nearest right one back. Agents write what looks natural, and every
//! refusal costs them a turn.

use crate::window;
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
    /// `max=20s`, 30 minutes at most. 30 s when nothing is said, and twice the part's own time on top: so long takes `wait 45s` in a slow game.
    pub max: Duration,
    /// `try`: its error does not end the job.
    pub go_on: bool,
    /// `measure`: frame times while it runs.
    pub measure: bool,
    /// `player=2`; 1 when nothing is said.
    pub player: u8,
}

/// `until`: the Luau that must become true first.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Edit,
    Server { until: Option<String> },
    Client { until: Option<String> },
    // `players` 0: the server alone, nobody joins.
    Game { players: u8, size: Option<(u32, u32)>, web: bool },
    // The name in `Enum.KeyCode`: `W`, `Space`, `Return`, `One`.
    Key { key: String, hold: Duration },
    Type { text: String },
    Click { target: Target, hover: bool },
    Wait { time: Duration },
    // `name` is empty when nothing is said. `of` is always like `Workspace`, `Workspace.A.Big Door` or `PlayerGui.Shop.Buy`.
    Shot { name: String, of: Vec<String>, to: Option<PathBuf> },
    NoErrors,
    // `None`: the place file itself.
    Save { to: Option<PathBuf> },
    Keep,
    Diff { other: PathBuf },
    Tree,
    Pull { place: PathBuf, dry: bool },
    Publish { place: u64, draft: bool },
    Cloud { place: u64 },
    // Any other tool of Studio's own link.
    Studio { tool: String, args: serde_json::Value },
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
shot|screenshot screen picture image photo capture snapshot look|of to|--@ shot name of=Workspace.Door to=door.png
noerrors|errors error log logs console output||--@ noerrors
save|store write|to|--@ save out.rbxl
keep|stay hold||--@ keep
diff|compare||--@ diff other.rbxl
tree|list ls outline contents explorer dump read source sources scripts hierarchy||--@ tree
pull|sync|dry|--@ pull edited.rbxl dry
publish|upload deploy|draft|--@ publish 123456 draft
cloud|||--@ cloud 123456, its code on the lines under it
studio|tool mcp||--@ studio insert_asset {\"assetId\": 123}";
/// The tools of Studio's link that stay inside our copy. Of the others some are kit's own work, and some upload to the owner's account, ask
/// Roblox with his login or open his live places. One that Roblox adds is refused until somebody has looked at it.
const INSIDE: &str = "insert_asset search_asset search_game_tree inspect_instance script_search script_grep script_read multi_edit \
character_navigation user_keyboard_input user_mouse_input screen_capture video_capture get_console_output get_studio_state \
get_best_practices list_roblox_skills get_roblox_skill";

#[cfg(test)]
pub fn read(text: &str) -> Result<Vec<Job>, String> {
    read_on(&[], text)
}

/// All jobs of a text. An error has a line for each mistake: where, what stands there, what is right.
/// `before` are j812's parts for `kit do j812`: its edits can be saved, its players are there.
pub fn read_on(before: &[Part], text: &str) -> Result<Vec<Job>, String> {
    let (mut wrong, mut unknown) = (vec![], false);
    // Each with its line. The first is what stands above every `--@ job`
    let mut jobs = vec![(1, Job { title: String::new(), parts: vec![] })];
    for (at, head, code) in cut(text.trim_start_matches('\u{feff}')) {
        let (word, rest) = head.split_once(char::is_whitespace).unwrap_or((head, ""));
        let word = word.trim_end_matches(':').to_lowercase();
        let row = rows().find(|r| r[0] == word);
        let mut line = Line { row: row.unwrap_or_default(), options: vec![], say: vec![] };
        if word == "job" {
            jobs.push((at, Job { title: unquote(&line.options(rest)), parts: vec![] }));
        } else if row.is_some() {
            jobs.last_mut().unwrap().1.parts.push(line.part(rest, at, code));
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
        jobs.iter_mut().for_each(|(_, job)| _ = job.parts.splice(0..0, shared.clone()));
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
    let more = (wrong.len() > 10).then(|| format!("and {} more", wrong.len() - 10));
    Err(lines.take(10).chain(more).collect::<Vec<_>>().join("\n"))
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
    let acts = matches!(kind, Key { .. } | Type { .. } | Click { .. } | Wait { .. });
    acts || matches!(kind, Server { .. } | Client { .. } | Game { .. })
}

/// Not for a game with `players=0`.
fn needs_a_player(part: &Part) -> bool {
    use Kind::*;
    match &part.kind {
        Client { .. } | Key { .. } | Type { .. } | Click { .. } => true,
        Shot { of, .. } => of.is_empty() || of.iter().any(|of| !of.starts_with("Workspace")),
        Game { players: 0, size, .. } => size.is_some(),
        _ => part.player > 1,
    }
}

/// What only the whole job shows. `before` has passed already.
fn misfits(at: usize, before: &[Part], parts: &[Part]) -> Vec<(usize, String)> {
    if parts.is_empty() {
        return vec![(at, "this job has no part. Right: one under it, like --@ shot".into())];
    }
    let mut wrong = vec![];
    let any = |parts: &[Part], is: fn(&Kind) -> bool| parts.iter().any(|p| is(&p.kind));
    let both = |is| any(before, is) || any(parts, is);
    let game = |kind: &Kind| matches!(kind, Kind::Game { .. });
    let more = window::game(&[before, parts].concat()).0 > 1;
    for (n, part) in parts.iter().enumerate() {
        let above = &parts[..n];
        let of_more = more && (any(before, starts) || any(&parts[..=n], starts));
        let mut say = |text: &str| wrong.push((part.line, text.to_string()));
        if both(|k| matches!(k, Kind::Game { players: 0, .. })) && needs_a_player(part) {
            say("this needs a player, `players=0` has none. Right: --@ game without it");
        }
        match &part.kind {
            Kind::Tree if parts.len() > 1 => say(
                "`tree` reads the file as it lies there and stands alone in its job. Right: --@ job of its own; in a changed place or a game ask with Luau: --@ server",
            ),
            // What a game with more players can not do. Said here, before a Studio with a window has started for it (11 s)
            Kind::Game { players: 2.., size: Some(_), .. } => {
                say("`players=` and `size=` need a job each")
            }
            Kind::Keep if more => {
                say("`keep` does not go with more players. Right: all parts in this job")
            }
            Kind::Studio { .. } if of_more => {
                say("Studio's tools do not reach a game with more players")
            }
            Kind::Shot { of, .. } if of_more && !of.is_empty() => say(
                "`of=` does not aim in a game with more players. Right: --@ client turns the camera, then --@ shot without it",
            ),
            Kind::Game { .. } if any(before, game) => {
                say("the job you go on with has its game already. Right: a new call with the place")
            }
            Kind::Game { .. } if any(above, game) => {
                say("a second game in one job. Right: put it into a job of its own: --@ job phone")
            }
            Kind::Edit if any(before, starts) => say(
                "`edit` comes before the game, and this job's game runs already. Right: a new call with the place, or --@ server",
            ),
            Kind::Edit if any(above, starts) => say(
                "`edit` comes before the game, and a line above it has started the game. Right: move it up, or --@ server",
            ),
            // Studio's preview version writes the file of such a job (cloud.rs knows it again when it is published later)
            Kind::Publish { draft: false, .. } if both(|k| *k == Kind::Edit) => say(
                "`publish` sends no edits live: nobody has proven yet that players can play what Studio's preview version saves. Right: `draft` behind it",
            ),
            Kind::Save { to: None } if !both(|k| *k == Kind::Edit) => {
                say("`save` keeps what edit parts changed, here is none. Right: --@ edit above it")
            }
            Kind::Save { .. } if above.iter().any(|p| p.kind == part.kind) => {
                say("a second `save` to the same file. Right: one, it is done at the end")
            }
            _ => {}
        }
        let (p, players) = (part.player, window::game(before.iter().chain(&parts[..=n])).0.max(1));
        if p > players {
            say(&format!(
                "`player={p}`, but players={players}. Right: --@ game players={p} above it"
            ));
        }
    }
    wrong
}

/// Surely too big for one Roblox script (F130): refused at hand-in before any copy. `play.rs` still checks the whole script.
pub fn too_big(parts: &[Part]) -> Option<String> {
    let (mut server, mut client) = (0, 0);
    for p in parts {
        let (Kind::Server { until } | Kind::Client { until }) = &p.kind else { continue };
        let code = p.code.trim_end_matches('\n');
        let code = until.as_ref().and_then(|_| code.strip_prefix('\n')).unwrap_or(code);
        let n = code.len() + until.as_ref().map_or(0, String::len);
        if matches!(p.kind, Kind::Server { .. }) { server += n } else { client += n }
    }
    let side = [("server", server), ("client", client)].into_iter().find(|(_, n)| *n > 190_000)?.0;
    Some(format!(
        "the {side} parts are too long together: a script in Roblox takes 200,000 letters"
    ))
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
        let [web, dry, draft] = ["web", "dry", "draft"].map(|o| self.flag(o));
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
                Kind::Click { target, hover: word == "hover" }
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
                Kind::Key { key: self.need(key(&unquote(name)), name, what), hold: own }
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
                let what = "path that begins with Workspace, PlayerGui or Character";
                let of = of.map(|p| self.need(path(p), p, what)).collect();
                let to = to.map(|to| self.file(&to, "png"));
                Kind::Shot { name, of, to }
            }
            "save" => {
                let to = Some(bare).filter(|t| !t.is_empty()).or_else(|| self.take("to"));
                Kind::Save { to: to.map(|to| self.file(&to, "rbxl rbxlx rbx")) }
            }
            "diff" => Kind::Diff { other: self.words(bare).into() },
            "pull" => Kind::Pull { place: self.file(&bare, "rbxl rbxlx rbx"), dry },
            "publish" | "cloud" => {
                let place = bare.parse().ok().filter(|n| *n > 0);
                let place = self.need(place, &bare, "number of a place");
                if word == "publish" {
                    Kind::Publish { place, draft }
                } else {
                    let code = Some(()).filter(|()| !real(code).is_empty());
                    self.need(code, "", "line of code under it");
                    Kind::Cloud { place }
                }
            }
            "studio" => {
                let (tool, json) = text.split_at(text.find('{').unwrap_or(text.len()));
                let args = serde_json::from_str(if json.is_empty() { "{}" } else { json }).ok();
                let tool = unquote(tool.trim());
                let args = args.filter(|_| !tool.is_empty() && !tool.contains(' '));
                let args = self.need(args, &text, "name of a tool with JSON");
                if !tool.is_empty() && !INSIDE.split(' ').any(|t| t == tool) {
                    self.say(format!("`{tool}` could reach out of this copy, and code stands under edit, server or client. Tools that stay inside: {INSIDE}"));
                }
                Kind::Studio { tool, args }
            }
            "server" => Kind::Server { until },
            "client" => Kind::Client { until },
            "edit" => Kind::Edit,
            "keep" => Kind::Keep,
            "tree" => Kind::Tree,
            "noerrors" => Kind::NoErrors,
            _ => unreachable!("`{word}` stands in WORDS and nothing is made of it here"),
        };
        let usual = own * 2 + Duration::from_secs(30);
        let max = self.take("max").map_or(usual, |max| self.time(&max));
        if word == "cloud" && max > Duration::from_secs(300) {
            self.say("Roblox ends such code after 5 minutes, so max=5m is the most".into()); // F184
        }
        let player = self.take("player").map_or(1, |p| self.count(&p).unwrap_or(1));
        self.nothing_left(left);
        let code = if line == 0 { code.into() } else { format!("{first}\n{code}") };
        Part { kind, line, code, max, go_on, measure, player }
    }

    /// Takes the options off a line, wherever they stand, and gives back the rest: `door of=Workspace.Big Door max=5s` is `door`, with
    /// two options. Several spaces in a row become one, except in quotes.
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
        let luau = luau && self.row[0] != "shot"; // `of=Workspace.Post[1]` is a path
        // These have a value, all others are one bare word
        let is_one = own && bare != has("max player players size of to", &key) || foreign;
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
        self.options.iter().any(|o| o.0 == key && o.1.is_empty()) && self.take(key).is_some()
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

/// `Workspace.A`, `PlayerGui.A`, `Character.A`: the player's own. What stands in StarterGui is seen by a player as his copy in PlayerGui.
fn path(text: &str) -> Option<String> {
    let text = unquote(text.trim());
    let lower = text.to_ascii_lowercase();
    let mut path = lower.as_str();
    for front in ["game.", "players.", "localplayer."] {
        path = path.strip_prefix(front).unwrap_or(path);
    }
    let mut roots = ["Workspace", "PlayerGui", "StarterGui", "Character"].into_iter();
    let root = roots.find(|r| path.starts_with(&r.to_lowercase()))?;
    let rest = &text[text.len() - path.len() + root.len()..];
    let whole =
        rest.is_empty() || rest.starts_with(['.', '[']) && !rest[1..].split('.').any(str::is_empty);
    whole.then(|| root.replace("Starter", "Player") + rest)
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
    let right = format!("Right: put --@ server above line {at}");
    Some((at, format!("`{first}` stands under no part that runs code. {right}")))
}

/// The first comment (`--!strict` is none), else the first line of code.
fn title_of(code: &str) -> String {
    let comments = code.lines().filter_map(|l| l.trim().strip_prefix("--"));
    let mut comments = comments.map(|l| l.trim_matches(['-', '[', ']', ' ']));
    let comment = comments.find(|l| !l.is_empty() && !l.starts_with('!'));
    comment.or(real(code).lines().next()).unwrap_or("").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(text: &str) -> Part {
        let before = text.contains("player=").then_some(game(8));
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
            let page = std::fs::read_to_string(format!("tests/texts/{name}.md")).unwrap();
            let page = page.replace("\r\n", "\n");
            let heredocs = page.split("<<'EOF'\n").skip(1).filter_map(|t| t.split("EOF\n").next());
            let quoted = page.lines().filter_map(|l| l.strip_prefix("kit do ")?.split_once('\''));
            let lines = quoted.filter_map(|(_, text)| text.strip_suffix('\''));
            for text in heredocs.chain(lines.filter(|l| l.starts_with("--@"))) {
                let read = read(text).map_err(|e| bad.push(format!("{name} {e}")));
                let Ok(jobs) = read else { continue };
                good += 1;
                // Not one letter of the code is lost, and every line number is the agent's
                for part in jobs.iter().flat_map(|j| &j.parts) {
                    let under: String = text.split_inclusive('\n').skip(part.line).collect();
                    let below = part.code.split_once('\n').filter(|_| part.line > 0);
                    let rest = under.strip_prefix(below.map_or(&*part.code, |b| b.1)).unwrap();
                    assert!(rest.is_empty() || rest.starts_with("--@"));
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
            ("--@ server until x.Door.Open.Value max=20s", "x.Door.Open.Value", 20, false),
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
        assert_eq!(one("--@ wait 45s").max, secs(120));
        assert_eq!(one("--@ wait 30m").max, secs(3630));
        assert_eq!(one("--@ key W").max, Duration::from_millis(30_200));
        // Code on the line of its part, its options before or behind it
        let here = one("--@ server try return workspace.Door.Value max=5s");
        assert_eq!(here.code, "return workspace.Door.Value\n");
        assert_eq!((here.go_on, here.max), (true, secs(5)));
        assert_eq!(one("--@ server A.Value=5\nreturn 1").code, "A.Value=5\nreturn 1");
    }

    #[test]
    fn natural_forms() {
        let is = |text: &str, kind: Kind| assert_eq!(one(&format!("--@ {text}")).kind, kind);
        is("wait 500ms", Kind::Wait { time: Duration::from_millis(500) });
        for size in ["844x390", "844 x 390", "844X390", "\"844x390\""] {
            let kind = Kind::Game { players: 1, size: Some((844, 390)), web: true };
            is(&format!("game web size={size}"), kind);
        }
        is("game players=2", Kind::Game { players: 2, size: None, web: false });
        for text in ["w W", "space Space", "Enter Return", "Enum.KeyCode.E E", "1 One"] {
            let (text, key) = text.split_once(' ').unwrap();
            is(&format!("key {text} 2 s"), Kind::Key { key: key.into(), hold: secs(2) });
        }
        let click = |text: &str, target| is(text, Kind::Click { target, hover: false });
        let quoted = "\"Buy now\"|'Buy now' try|try \"Buy now\"";
        for text in "Buy now|Buy now max=5s|player=2 Buy now".split('|').chain(quoted.split('|')) {
            click(&format!("click {text}"), Target::Words("Buy now".into()));
        }
        click("click Don't try. Game. Over", Target::Words("Don't try. Game. Over".into()));
        for front in "PlayerGui StarterGui LocalPlayer.PlayerGui game.Players.LocalPlayer.PlayerGui game.players.localPlayer.PlayerGui".split(' ') {
            click(&format!("click {front}.Shop.Buy"), Target::Path("PlayerGui.Shop.Buy".into()));
        }
        let shot = |text: &str, name: &str, of: &[&str], to: Option<&str>| {
            let of = of.iter().map(|p| p.to_string()).collect();
            is(text, Kind::Shot { name: name.into(), of, to: to.map(Into::into) });
        };
        let door = ["Workspace.Door", "Workspace.Big Door"];
        let lamp = ["Workspace.Town.Street Light"];
        let two = "shot red one of=workspace.Door, \"game.Workspace.Big Door\"";
        shot(two, "red one", &door, None);
        shot("shot of=workspace.Door,Workspace.Big Door to=a.png", "", &door, Some("a.png"));
        shot("shot lamp of=Workspace.Town.Street Light try", "lamp", &lamp, None);
        shot("shot Workspace.Door", "", &door[..1], None);
        shot("shot hat of=game.Players.LocalPlayer.Character.Hat", "hat", &["Character.Hat"], None);
        shot("shot a.png", "", &[], Some("a.png"));
        let posts = ["Workspace.Post[1]", "Workspace.Post[2]"];
        shot("shot posts of=Workspace.Post[1],Workspace.Post[2]", "posts", &posts, None);
        let front = ["Workspace.House[\"Front Door\"]", "Workspace[\"Big Door\"]"];
        shot(&format!("shot of={} to=a.png", front.join(",")), "", &front, Some("a.png"));
        is("type  a = b, \"c\"", Kind::Type { text: "a = b, \"c\"".into() });
        let studio =
            Kind::Studio { tool: "multi_edit".into(), args: serde_json::json!({"a": "max=1"}) };
        is("studio multi_edit {\"a\": \"max=1\"} max=5s", studio);
        is("save My Town.rbxl", Kind::Save { to: Some("My Town.rbxl".into()) });
        is("pull edited.rbxl dry", Kind::Pull { place: "edited.rbxl".into(), dry: true });
    }

    #[test]
    fn jobs_and_titles() {
        let jobs = read("--@ edit\nlocal a = 1\n\n--@ job red\n-- why\n--@ shot\n--@ JOB\n--@ client\n--!strict\n -- is it blue?\nreturn 1").unwrap();
        assert_eq!(jobs[0].title, "red");
        assert_eq!((&*jobs[1].title, &*plan(&jobs[1])), ("is it blue?", "edit, client"));
        assert_eq!(jobs[1].parts[0].code, "\nlocal a = 1\n\n");
        let code = &read("\u{feff}return 1\r\n").unwrap()[0];
        assert_eq!((&*code.title, &*plan(code), code.parts[0].line), ("return 1", "edit", 0));
        let call = &read("--@ click \"Next\" --@ hover X --@ shot --@ noerrors").unwrap()[0];
        assert_eq!(plan(call), "click, hover, shot, noerrors");
        assert!(read_on(&[game(1)], "--@ game").unwrap_err().contains("a new call with the place"));
        // Going on from j812: its edits can be saved, its second player is there
        let before = read("--@ edit\nx()\n--@ game players=2").unwrap().remove(0).parts;
        assert!(read_on(&before, "--@ shot player=2\n--@ noerrors\n--@ save").is_ok());
    }

    /// Text, and what its lines of answer hold, one behind each `|`. `--nocapture` shows every sentence as an agent gets it.
    #[test]
    fn mistakes() {
        for (text, parts) in [
            ("", "line 1: this job has no part"),
            ("--@ screenshot", "line 1: there is no part `screenshot`. Right: --@ shot"),
            ("--@ run\nreturn 1", "`run`. Right: --@ server"),
            ("--@ srever\n--@ save", "line 1: there is no part `srever`. Right: --@ server"),
            ("--@ test Shop", "`test`. Right: write it as code: --@ server"),
            ("--@ banana", "There are: job, edit"),
            ("--@ game size=9x9\n--@ job a\n--@ game", "line 3: a second game in one job"),
            ("--@ tree\n--@ shot", "line 1: `tree` reads the file"),
            ("return 1\n--@ shot", "line 1: `return 1` stands under no part"),
            ("--@ job a\n\n-- fine\nreturn 1\n--@ shot", "line 4: `return 1` stands under no part"),
            ("--@ job a\n--@ job b\n--@ shot", "line 1: this job has no part"),
            ("--@ noerrors\nassert(x)", "runs code. Right: put --@ server above line 2"),
            ("--@ key ü", "`ü` is no key"),
            ("--@ wait", "missing: a time"),
            ("--@ key LeftShift+W 2s", "`LeftShift+W` is no key. One a line"),
            ("--@ server max=31m", "`31m` is no time like 20s, 500ms or 2m, 30m at most"),
            ("--@ server until max=5s", "missing: a Luau expression"),
            ("--@ server until x maxx=5s", "`maxx=5s` does not belong here"),
            ("--@ server does it open", "`does it open` does not belong"),
            ("--@ server\nx()\n--@ save", "line 3: `save` keeps what"),
            ("--@ edit\nx()\n--@ wait 3s\n--@ edit\ny()", "line 4: `edit` comes before the game"),
            ("--@ edit\n--@ save\n--@ save", "line 3: a second `save`"),
            ("--@ edit\n--@ save size=1x1", "line 2: `size=1x1` does not belong here"),
            ("--@ save out.txt", "`out.txt`"),
            ("--@ publish draft", "missing: a number of a place"),
            ("--@ cloud 5", "missing: a line of code"),
            ("--@ cloud 5 max=6m\nx()", "Roblox ends such code after 5 minutes"),
            ("--@ edit\nx()\n--@ publish 5", "line 3: `publish` sends no edits live"),
            ("--@ game players=2\n--@ shot player=3", "line 2: `player=3`, but players=2"),
            ("--@ key W\n--@ game players=0\n--@ shot", "line 1: this needs|line 3: this needs"),
            ("--@ game players=0 size=9x9\n--@ shot of=Workspace.A", "line 1: this needs a player"),
            ("--@ game players=9\n--@ shot player=2", "`9` is no number"),
            ("--@ game players=2 size=9x9", "line 1: `players=` and `size=`"),
            (
                "--@ game players=2\n--@ shot of=Workspace.A\n--@ keep",
                "line 2: `of=`|line 3: `keep`",
            ),
            ("--@ server\n--@ game players=2\n--@ studio inspect_instance", "line 3: Studio's"),
            ("--@ game size=844", "`844` is no width"),
            ("--@ click Buy try", "Put the words in quotes"),
            ("--@ click \"Buy\" \"Sell\"", "one pair of quotes"),
            ("--@ shot a of=Workspace.Big try Door", "`Door` stands too far behind"),
            ("--@ shot of=Door light=no", "`Door` is no path|`light=no`"),
            ("--@ studio multi_edit {a}", "is no name of a tool with JSON"),
            ("--@ studio open_place {\"place_id\": 1}", "`open_place` could reach out"),
        ] {
            let said = read(text).expect_err(text);
            println!("{text}\n    {}\n", said.replace('\n', "\n    "));
            assert_eq!(said.lines().count(), parts.split('|').count(), "{text}\n{said}");
            parts.split('|').for_each(|p| assert!(said.contains(p), "{text}\n{said}"));
        }
        let many = read(&"--@ wait\n".repeat(13)).unwrap_err();
        assert!(many.lines().count() == 11 && many.ends_with("and 3 more"), "{many}");
    }

    #[test]
    fn too_big_only_refuses_what_roblox_cannot_hold() {
        let big = |text: &str| too_big(&read(text).unwrap()[0].parts);
        let a = |n| "a".repeat(n);
        assert_eq!(big(&format!("--@ server\n{}\n\n", a(189_999))), None); // 190,000 with leading \n
        assert_eq!(big(&format!("--@ server\n{}\n--@ client\n{}", a(189_999), a(189_999))), None);
        assert_eq!(big(&format!("--@ edit\n{}", a(300_000))), None);
        assert_eq!(
            big(&format!("--@ server\n{}", a(190_000))),
            Some(
                "the server parts are too long together: a script in Roblox takes 200,000 letters"
                    .into()
            )
        );
        assert_eq!(
            big(&format!("--@ client\n{}\n--@ client\n{}", a(100_000), a(90_000))),
            Some(
                "the client parts are too long together: a script in Roblox takes 200,000 letters"
                    .into()
            )
        );
        assert_eq!(big(&format!("--@ server until {}\n{}", a(100_000), a(90_000))), None);
        assert_eq!(
            big(&format!("--@ server until {}\n{}", a(100_000), a(90_001))),
            Some(
                "the server parts are too long together: a script in Roblox takes 200,000 letters"
                    .into()
            )
        );
        // Server before client, as `play.rs` checks them.
        assert!(
            big(&format!("--@ client\n{}\n--@ server\n{}", a(190_001), a(190_001)))
                .unwrap()
                .starts_with("the server parts")
        );
    }
}
