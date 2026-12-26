//! Roblox's servers: `--@ publish` sends a place file, `--@ cloud` runs code in a saved place. The hub calls `send`, and
//! once more when `yes` or `no` has come.
//!
//! The one idea: what changes a live game happens once or not at all. `once` is written before the request leaves. From
//! then on `open` stays true until Roblox has surely refused, and while it is true an error says "may have", never "not".

use crate::folder::append;
use crate::job::{Kind, Part};
use crate::{place, win};
use rbx_dom_weak::{WeakDom, types::SharedString};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const SECOND: Duration = Duration::from_millis(if cfg!(test) { 50 } else { 1000 });
/// For what is only asked when the main thing is over. In a test it is long, too: curl may need a second to start on a full PC.
const AFTER: Duration = Duration::from_secs(if cfg!(test) { 5 } else { 20 });
/// An upload cut off after the usual 30 s would only leave a "may be live" behind.
const UPLOAD: Duration = Duration::from_secs(600);
const RIGHTS: &str = "asset:read, universe:publish, universe-places:write, universe.place.luau-execution-session:write";
/// curl's exits before anything has left (F192).
const NOT_LEFT: [i32; 8] = [1, 3, 5, 6, 7, 26, 35, 60];
/// These and all classes under them (F190).
const ONLY_STUDIO: [&str; 5] =
    ["PartOperation", "SurfaceAppearance", "EditableMesh", "EditableImage", "BaseWrap"];
/// The owner's rule (F113). It goes when a test place has shown that players can enter such a file.
const PREVIEW: &str = "a job with `edit` parts has saved this file, so Studio's preview version wrote it, and nobody has proven yet that players can play such a file.";
/// The prints of all such files that ever left a job, one a line: `publish` knows them again in any other job.
const BY_STUDIO: &str = "by-studio";

/// A test talks to its own server, or to none.
fn server(home: &Path) -> String {
    if cfg!(test) {
        return text(&home.join("server"));
    }
    "https://apis.roblox.com".into()
}

/// What a part returned and printed, or the error of the agent's own code, with his line number. `None`: it waits for the
/// owner's yes. The outer error is the whole sentence for the agent.
type Sent = Result<Option<Result<String, String>>, String>;

/// Plays a `publish` or `cloud` part; `file` is the name of the place in the job's folder. `r` is what the parts before
/// returned, for `R` in the code: each a Luau expression on one line, `nil` for none.
pub fn send(home: &Path, job: &Path, part: &Part, file: &str, r: &[String]) -> Sent {
    let (Kind::Publish { place, .. } | Kind::Cloud { place }) = part.kind else {
        return Err("this part is not for Roblox's servers.".into());
    };
    let (key, end) = (read_key(home), Instant::now() + part.max);
    let mut web = Web { home, job, part, place, key, end, open: false, doubt: String::new() };
    let result = match part.kind {
        _ if web.key.is_empty() => Err(format!("there is no Roblox key. {}", web.owner())),
        Kind::Publish { draft, .. } => web.publish(file, draft),
        _ => web.cloud(r),
    };
    let doubt = &web.doubt;
    result.map_err(|why| match web.open {
        true => format!("{doubt}. {why} kit does not repeat it: look there first."),
        false => format!("Nothing was sent: {why}"),
    })
}

/// This place, which Studio has written, is about to leave its job for a file of the agent.
pub fn written_by_studio(home: &Path, place: &Path) -> std::io::Result<()> {
    let print = SharedString::new(fs::read(place)?).hash();
    append(&home.join(BY_STUDIO), &format!("{print}\n"))
}

/// Empty if there is none. A quote or a line break in it would become an option of its own for curl.
fn read_key(home: &Path) -> String {
    let all = text(&home.join("key"));
    let json: Value = serde_json::from_str(&all).unwrap_or_default();
    let key = json["apiKey"].as_str().unwrap_or(&all);
    let bad = |c: char| !c.is_ascii_graphic() || "\"\\{}".contains(c);
    if key.contains(bad) { "" } else { key }.into()
}

/// A file somebody wrote by hand, maybe with Notepad's mark in front; empty if there is none.
fn text(file: &Path) -> String {
    let text = fs::read_to_string(file).unwrap_or_default();
    text.trim_start_matches('\u{feff}').trim().into()
}

fn tell<T>(what: &str, result: std::io::Result<T>) -> Result<T, String> {
    result.map_err(|e| format!("cannot {what}: {e}."))
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

/// `assets/1/versions/41` and `41` are both 41.
fn number(value: &Value) -> Option<u64> {
    value.as_str()?.rsplit('/').next()?.parse().ok()
}

/// Roblox's words in an answer; its servers have several ways to put them.
fn words(answer: &Value) -> &str {
    let ways = ["/message", "/errors/0/message", "/error/message", "/title"];
    let word = ways.iter().find_map(|w| answer.pointer(w)?.as_str());
    word.unwrap_or("no reason given")
}

/// Half a sentence on what stays as it was when a place is not published by Studio (F190); empty if it has none of that.
/// A child reads the file: a damaged one would end the hub at each of its starts (F118).
fn left_out(place: &Path) -> String {
    let look = if cfg!(test) { place::answer } else { place::ask };
    match look("only_studio", &[place]) {
        Ok(found) if found == "" => String::new(),
        Ok(found) => format!(
            ". Roblox does not take changes to its {} this way: publish those from Studio",
            found.as_str().unwrap_or_default()
        ),
        Err(_) => ". kit could not look for unions in it, which only Studio can publish".into(),
    }
}

/// `2 UnionOperation, 1 WrapLayer`, for that child.
pub fn only_studio(place: &WeakDom) -> String {
    let known = rbx_reflection_database::get_bundled();
    let mut found = BTreeMap::new();
    for thing in place.descendants() {
        let class = known.classes.get(thing.class.as_str());
        let mut above = class.into_iter().flat_map(|c| known.superclasses_iter(c));
        if above.any(|c| ONLY_STUDIO.contains(&c.name)) {
            *found.entry(thing.class.as_str()).or_insert(0) += 1;
        }
    }
    let found: Vec<_> = found.iter().map(|(class, n)| format!("{n} {class}")).collect();
    found.join(", ")
}

/// One part on its way. No `Debug`: the key must not be printable.
struct Web<'a> {
    home: &'a Path,
    job: &'a Path,
    part: &'a Part,
    place: u64,
    key: String,
    end: Instant,
    open: bool,
    doubt: String,
}

impl Web<'_> {
    fn owner(&self) -> String {
        format!(
            "The owner makes one at https://create.roblox.com/dashboard/credentials with the rights {RIGHTS} and puts it into {}",
            self.home.join("key").display()
        )
    }

    fn publish(&mut self, file: &str, draft: bool) -> Sent {
        self.end += UPLOAD;
        let place = self.place;
        let name = self.job.file_name().unwrap_or_default().to_string_lossy();
        let number: u64 = name.parse().map_err(|_| "this job has no number.")?;
        // Two uploads at once can get the same version number (F190). The last line is the last job that sent there.
        let folder = self.home.join("published");
        tell("make `published`", fs::create_dir_all(&folder))?;
        let (mut log, jobs) = self.notes(&folder.join(place.to_string()))?;
        let last = jobs.lines().last().map_or(0, |l| l.parse().unwrap_or(0));
        if last > number {
            return Err(format!("the newer job {last} has sent its file there."));
        }
        // Held until it is sent: nobody can put another file under the owner's yes.
        let mut held = tell("open the place file", win::open_unwritten(&self.job.join(file)))?;
        let mut bytes = Vec::new();
        tell("read the place file", held.read_to_end(&mut bytes))?;
        let print = SharedString::new(bytes.clone()).hash().to_string();
        let known = text(&self.home.join(BY_STUDIO)).lines().any(|l| l == print);
        if !draft && (known || file.starts_with("saved")) {
            return Err(format!("{PREVIEW} Right: --@ publish {place} draft"));
        }
        let kind = match &bytes {
            b if b.starts_with(b"<roblox!") => "application/octet-stream",
            b if b.starts_with(b"<roblox") => "application/xml",
            _ => return Err(format!("{file} is no .rbxl or .rbxlx.")),
        };
        let state = if draft { "saved, not live" } else { "live" };
        let studio = left_out(&self.job.join(file));
        let mb = bytes.len() as f64 / 1e6;
        let say = format!("Send this place file ({mb:.1} MB) to place {place}: {state}{studio}");
        if !self.allowed(if draft { "draft" } else { "publish" }, &say, bytes)? {
            return Ok(None);
        }

        let before = self.versions()?[0].0;
        self.once(format!("May be {state} in place {place}: its newest version was {before}"))?;
        tell("note the job", writeln!(log, "{number}"))?;
        let version = self.upload(file, kind, draft);
        if version.is_err() && self.open {
            self.end = Instant::now() + AFTER;
            let now = self.versions().map(|v| v[0].0.to_string());
            self.doubt += &format!(", now it is {}", now.unwrap_or("unknown".into()));
        } else if version.is_err() {
            tell("note the job", writeln!(log, "{last}"))?;
        }
        let (version, live) = version?;
        let say = match draft {
            true => format!("saved as version {version}, not live (newest before: {before})"),
            false if live == version => format!("version {version} is live (was {before})"),
            false => format!(
                "version {version} went live (was {before}), but somebody has sent version {live} since: players get that one"
            ),
        };
        Ok(Some(Ok(say + &studio)))
    }

    /// Sends the file, waits until Roblox has worked through it, and until the place's list of versions shows it. Its
    /// version, and the newest one that is live.
    fn upload(&mut self, file: &str, kind: &str, draft: bool) -> Result<(u64, u64), String> {
        let place = self.place;
        let request = json!({"assetId": place, "assetType": "Place", "published": !draft});
        let request = format!("request={request}");
        let form = format!(
            "request = PATCH\nform-string = {request:?}\nform = \"fileContent=@{file};type={kind}\""
        );
        let mut answer = self.call(&format!("assets/v1/assets/{place}"), &form)?;
        let path = answer["path"].as_str().unwrap_or_default().to_string();
        while answer["done"] != true {
            self.wait(SECOND / 2)?;
            answer = self.call(&format!("assets/v1/{path}"), "")?;
        }
        if answer["error"].is_object() {
            self.open = false;
            return Err(format!("Roblox did not take the file: {}.", words(&answer)));
        }
        let version = number(&answer["response"]["revisionId"]);
        let version = version.ok_or("Roblox's answer names no version.")?;
        self.end = Instant::now() + AFTER; // the list may lag behind
        loop {
            let all = self.versions().unwrap_or_default();
            if all.contains(&(version, !draft)) {
                return Ok((version, all.iter().find(|v| v.1).map_or(0, |v| v.0)));
            }
            let why = format!("Roblox took it as version {version} but does not list it so.");
            self.wait(SECOND).map_err(|_| why)?;
        }
    }

    fn cloud(&mut self, r: &[String]) -> Sent {
        let place = self.place;
        let code = format!("local R={{{}}} {}", r.join(","), self.part.code);
        let say = format!("Run in place {place}, with the game's real saved data:\n{code}");
        if !self.allowed("cloud", &say, vec![])? {
            return Ok(None);
        }

        // On no page of Roblox's, but it answered on 23 Dec 2026. Null: no such place.
        let game = self.call(&format!("universes/v1/places/{place}/universe"), "")?;
        let game = game["universeId"].as_u64();
        let game = game.ok_or_else(|| format!("Roblox knows no place {place}."))?;
        // Empty lines in front make Roblox count as the agent does. The comment keeps them from being trimmed.
        let script = format!("--[[]]{}{code}", "\n".repeat(self.part.line - 1));
        let time = self.part.max.as_secs().max(1);
        let body = json!({"script": script, "timeout": format!("{time}s")}).to_string();
        tell("write cloud.json", fs::write(self.job.join("cloud.json"), body))?;
        self.once(format!("May have run in place {place} and changed its saved data"))?;
        let url = format!("cloud/v2/universes/{game}/places/{place}/luau-execution-session-tasks");
        let body = "header = \"content-type: application/json\"\ndata-binary = \"@cloud.json\"";
        let mut task = self.call(&url, body)?;
        let path = task["path"].as_str().unwrap_or_default();
        let version = path.split('/').nth(5).unwrap_or("unknown").to_string();
        let url = format!("cloud/v2/{path}");

        // Roblox itself ends the code after `time`; its server needs some seconds to start (F187).
        self.end = Instant::now() + Duration::from_secs(time) + 30 * SECOND;
        while !matches!(task["state"].as_str(), Some("COMPLETE" | "FAILED" | "CANCELLED")) {
            self.wait(SECOND)?;
            task = self.call(&url, "")?;
        }
        if task["state"] != "COMPLETE" {
            return Ok(Some(Err(words(&task).into())));
        }
        self.end = Instant::now() + AFTER;
        let logs = self.call(&format!("{url}/logs"), "").unwrap_or_default();
        let mut said = vec![format!("ran in version {version}")];
        for chunk in list(&logs["luauExecutionSessionTaskLogs"]) {
            said.extend(list(&chunk["messages"]).filter_map(|p| p.as_str().map(String::from)));
        }
        // The code has run by now, so trouble with its prints is only a line among them.
        if logs.is_null() || logs["nextPageToken"].as_str().is_some_and(|t| !t.is_empty()) {
            said.push("(kit could not get all prints)".into());
        }
        said.extend(list(&task["output"]["results"]).map(Value::to_string));
        Ok(Some(Ok(said.join("\n"))))
    }

    /// Is the owner's yes there, for exactly this: does it hold the print of what is asked now? If he was not asked yet, or something else, this asks him.
    fn allowed(&self, what: &str, say: &str, mut sent: Vec<u8>) -> Result<bool, String> {
        let place = self.place;
        if self.job.join("no").exists() {
            return Err("the owner said no.".into());
        }
        self.still_here(&text(&self.job.join("once")))?; // after a crash: nobody is asked about what is out already
        // The print is of the whole question, so a late click on an old one cannot count for this one. With the line: the
        // same part twice in a job is two questions.
        sent.extend(format!("{} {what} {place} {say}", self.part.line).bytes());
        let print = SharedString::new(sent).hash().to_string();
        let asks = json!({"what": what, "place": place, "say": say, "file": print}).to_string();
        let asked = fs::read_to_string(self.job.join("asks")).is_ok_and(|a| a == asks);
        let yes = self.job.join("yes");
        let answered = yes.exists();
        if asked && text(&yes) == print {
            return Ok(true);
        }
        // Asked and not answered: nothing is touched, his yes may come this very moment. Else it was a yes to something else, and
        // the board hides a question that has a `yes`: the job would wait for ever.
        if answered || !asked {
            self.use_up_yes()?;
            tell("ask the owner", fs::write(self.job.join("asks"), asks))?;
        }
        Ok(false)
    }

    /// `once`: what stands in that file. An error if this part went out before.
    fn still_here(&self, once: &str) -> Result<(), String> {
        let line = format!("line {}: ", self.part.line);
        let before = once.lines().find(|l| l.starts_with(&line));
        before.map_or(Ok(()), |b| Err(format!("this part went out before. {b}.")))
    }

    fn use_up_yes(&self) -> Result<(), String> {
        let _ = fs::remove_file(self.job.join("asks"));
        let _ = fs::remove_file(self.job.join("yes"));
        match self.job.join("yes").exists() {
            true => Err("cannot take away the used `yes`.".into()),
            false => Ok(()),
        }
    }

    /// The last step before something leaves. `once` gets a line for each part that went out, `doubt`: what the hub says
    /// when it finds the job after a crash.
    fn once(&mut self, doubt: String) -> Result<(), String> {
        let (mut once, text) = self.notes(&self.job.join("once"))?;
        self.still_here(&text)?;
        let line = writeln!(once, "line {}: {doubt}", self.part.line);
        tell("write `once`", line.and_then(|()| once.sync_all()))?;
        self.doubt = doubt;
        self.use_up_yes()
    }

    /// A file with one line for each thing that went out, and its text. It is ours alone until it is dropped.
    fn notes(&self, path: &Path) -> Result<(File, String), String> {
        let mut open = OpenOptions::new();
        open.read(true).append(true).create(true);
        let mut file = tell("open kit's notes", open.open(path))?;
        while let Err(e) = file.try_lock() {
            if let TryLockError::Error(e) = e {
                return Err(format!("cannot lock kit's notes: {e}."));
            }
            let busy = |end| format!("another job is still sending to this place. {end}");
            self.wait(SECOND / 5).map_err(busy)?;
        }
        let mut text = String::new();
        tell("read kit's notes", file.read_to_string(&mut text))?;
        Ok((file, text))
    }

    /// Number and "is it published", the newest first; never empty.
    fn versions(&mut self) -> Result<Vec<(u64, bool)>, String> {
        let answer = self.call(&format!("assets/v1/assets/{}/versions", self.place), "")?;
        let read = |v: &Value| Some((number(&v["path"])?, v["published"] == true));
        let mut all: Vec<_> = list(&answer["assetVersions"]).filter_map(read).collect();
        all.sort_by(|a, b| b.cmp(a));
        match all.is_empty() {
            true => Err(format!("Roblox names no version of place {}.", self.place)),
            false => Ok(all),
        }
    }

    /// Ends early, with the reason, when somebody wants a stop or the time is over.
    fn wait(&self, time: Duration) -> Result<(), String> {
        let until = Instant::now() + time;
        loop {
            if self.job.join("stop").exists() {
                return Err("Stopped.".into());
            } else if Instant::now() >= self.end {
                return Err("The time was over.".into());
            } else if Instant::now() >= until {
                return Ok(());
            }
            std::thread::sleep(time.min(Duration::from_millis(50)));
        }
    }

    /// One request; without `write` (more lines for curl) it only reads. Reading is repeated after any trouble, writing
    /// only if surely nothing has happened (F192).
    fn call(&mut self, path: &str, write: &str) -> Result<Value, String> {
        let mut pause = SECOND;
        loop {
            self.wait(Duration::ZERO)?;
            self.open |= !write.is_empty();
            let (exit, text) = self.curl(path, write)?;
            let (body, end) = text.rsplit_once('\n').unwrap_or_default();
            let (status, retry_after) = end.split_once(' ').unwrap_or_default();
            let status = status.parse().ok().filter(|_| exit == 0).unwrap_or(0);
            let answer: Value = serde_json::from_str(body).unwrap_or_default();
            if (200..300).contains(&status) && !answer.is_null() {
                return Ok(answer);
            }
            let refused = (400..499).contains(&status) && status != 408;
            if !write.is_empty() && (refused || NOT_LEFT.contains(&exit)) {
                self.open = false;
            }
            let said = match &answer {
                Value::Null => body.trim().chars().take(200).collect(),
                answer => words(answer).to_string(),
            };
            let time = retry_after.parse().map_or(pause, |s: u32| s.max(1) * SECOND);
            let why = match status {
                0 => format!("The connection to Roblox failed ({said})."),
                401 | 403 => format!(
                    "Roblox refuses the key ({status}: {said}): expired, revoked, or no right to this place. {}",
                    self.owner()
                ),
                429 => format!("Roblox's limit is reached, it takes no more for {time:?}."),
                _ => format!("Roblox answered {status}: {said}."),
            };
            let again = status == 429 || !refused && pause <= 4 * SECOND;
            if !again || self.open && !write.is_empty() || Instant::now() + time >= self.end {
                return Err(why);
            }
            self.wait(time).map_err(|end| format!("{why} {end}"))?;
            pause = (2 * pause).min(60 * SECOND);
        }
    }

    /// Runs curl once: its exit code and the answer, with its own complaints and a last line "status retry-after".
    fn curl(&self, path: &str, write: &str) -> Result<(i32, String), String> {
        // Everything goes in by standard input: no other process can read the key there.
        let mut curl = Command::new("curl");
        curl.args(["-q", "-K", "-"]).current_dir(self.job);
        curl.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = tell("run curl, a part of Windows", curl.spawn())?;
        let (server, key) = (server(self.home), &self.key);
        let more = if write.is_empty() { "max-time = 20" } else { write };
        let options = format!(
            "url = \"{server}/{path}\"\nheader = \"x-api-key: {key}\"\n{more}\ngloboff\nsilent\nshow-error\n\
             stderr = -\nconnect-timeout = 10\nwrite-out = \"\\n%{{http_code}} %header{{retry-after}}\"\n"
        );
        // A curl that is dead already shows in its exit code.
        let _ = child.stdin.take().unwrap().write_all(options.as_bytes());
        let mut out = child.stdout.take().unwrap();
        let reader = std::thread::spawn(move || {
            let mut text = Vec::new();
            out.read_to_end(&mut text).map(|_| text)
        });
        let exit = loop {
            if let Some(exit) = tell("wait for curl", child.try_wait())? {
                break exit.code().unwrap_or(-1);
            }
            if let Err(why) = self.wait(Duration::from_millis(10)) {
                let _ = child.kill().and_then(|()| child.wait());
                return Err(why);
            }
        };
        let text = tell("read from curl", reader.join().unwrap())?;
        // One bad byte must not cost the whole answer (F208). A server that repeats the key must not get it into ours.
        Ok((exit, String::from_utf8_lossy(&text).replace(key, "(key)")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rbx_dom_weak::InstanceBuilder;
    use std::io::{BufRead, BufReader};
    use std::net::{TcpListener, TcpStream};
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::thread::{scope, sleep, spawn};

    const KEY: &str = "RBX-secret/key+0123456789==";
    // With the PC full a curl alone took more than five seconds
    const LIVE: &str = "--@ publish 7 max=30s";
    const DRAFT: &str = "--@ publish 7 draft max=30s";
    const CLOUD: &str = "--@ cloud 7 max=30s\nlocal a = 1\nerror('boom')";

    /// A home, and a server that plays Roblox: place 7 has version 40, each upload makes one more; a task fails in the
    /// agent's line 12. A test puts its own answers in front of these.
    struct Fake {
        home: PathBuf,
        seen: &'static Mutex<Vec<String>>,
    }

    /// Method and path begin with this: then this, and it is used up. "" cuts the connection, "hang" never answers.
    type Rule = (&'static str, &'static str);

    impl Fake {
        fn new(name: &str, rules: &[Rule]) -> Fake {
            let name = format!("kit-cloud-{}-{name}", std::process::id());
            let home = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&home);
            fs::create_dir_all(home.join("jobs")).unwrap();
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = format!("http://{}", listener.local_addr().unwrap());
            fs::write(home.join("server"), address).unwrap();
            fs::write(home.join("key"), format!("\u{feff}{{\"apiKey\":\"{KEY}\"}}\r\n")).unwrap();
            let seen: &Mutex<Vec<String>> = Box::leak(Box::default());
            let rules: &Mutex<Vec<Rule>> = Box::leak(Box::new(rules.to_vec().into()));
            spawn(move || {
                for stream in listener.incoming() {
                    spawn(move || answer(stream.unwrap(), seen, rules));
                }
            });
            Fake { home, seen }
        }

        fn job(&self, number: u32) -> PathBuf {
            let job = self.home.join(format!("jobs/{number}"));
            if !job.exists() {
                fs::create_dir(&job).unwrap();
                fs::write(job.join("place.rbxl"), place(&[])).unwrap();
            }
            job
        }

        fn read(&self, number: u32, name: &str) -> String {
            fs::read_to_string(self.job(number).join(name)).unwrap_or_default()
        }

        /// This text on line `line` of the agent's, with the file of this name.
        fn part(&self, job: u32, line: usize, text: &str, file: &str) -> Sent {
            let text = "\n".repeat(line - 1) + text;
            let part = crate::job::read(&text).unwrap().remove(0).parts.remove(0);
            let r = ["Vector3.new(1, 2, 3)".into(), "nil".into()];
            send(&self.home, &self.job(job), &part, file, &r)
        }

        fn send(&self, number: u32, text: &str) -> Sent {
            self.part(number, 10, text, "place.rbxl")
        }

        /// What the board does: the print of the question goes into `yes`.
        fn yes(&self, number: u32) {
            let asks: Value = serde_json::from_str(&self.read(number, "asks")).unwrap();
            fs::write(self.job(number).join("yes"), asks["file"].as_str().unwrap()).unwrap();
        }

        /// Asks, and nothing goes out; gets the yes, sends.
        fn with_yes(&self, number: u32, text: &str) -> Result<Result<String, String>, String> {
            let before = self.writes();
            assert!(self.send(number, text)?.is_none() && self.writes() == before);
            self.yes(number);
            self.send(number, text).map(|said| said.expect("the yes was there"))
        }

        /// Sends into a server that hangs; `then` runs when it does, and the job is stopped.
        fn stopped(&self, request: &str, then: impl FnOnce()) -> String {
            assert!(self.send(1, LIVE).unwrap().is_none());
            self.yes(1);
            scope(|s| {
                let sending = s.spawn(|| self.send(1, LIVE));
                while self.count(request) == 0 {
                    sleep(Duration::from_millis(5));
                }
                then();
                fs::write(self.job(1).join("stop"), "").unwrap();
                sending.join().unwrap().unwrap_err()
            })
        }

        fn count(&self, start: &str) -> usize {
            self.seen.lock().unwrap().iter().filter(|r| r.starts_with(start)).count()
        }

        fn writes(&self) -> usize {
            self.count("PATCH") + self.count("POST")
        }

        /// The last request that wrote.
        fn sent(&self) -> String {
            let seen = self.seen.lock().unwrap();
            seen.iter().rfind(|r| r.starts_with('P')).unwrap().clone()
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.home);
        }
    }

    fn place(classes: &[&str]) -> Vec<u8> {
        let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
        for class in classes {
            dom.insert(dom.root_ref(), InstanceBuilder::new(*class));
        }
        let mut bytes = Vec::new();
        rbx_binary::to_writer(&mut bytes, &dom, dom.root().children()).unwrap();
        bytes
    }

    fn answer(mut stream: TcpStream, seen: &Mutex<Vec<String>>, rules: &Mutex<Vec<Rule>>) {
        let mut input = BufReader::new(stream.try_clone().unwrap());
        let (mut head, mut length) = (String::new(), 0);
        while !head.ends_with("\r\n\r\n") {
            if input.read_line(&mut head).unwrap_or(0) == 0 {
                return;
            }
            let last = head.lines().last().unwrap().to_lowercase();
            length = last.strip_prefix("content-length: ").map_or(length, |l| l.parse().unwrap());
        }
        let mut body = vec![0; length];
        input.read_exact(&mut body).unwrap();
        assert!(head.contains(&format!("x-api-key: {KEY}\r\n")), "{head}");
        seen.lock().unwrap().push(format!("{head}{}", String::from_utf8_lossy(&body)));
        let mut rules = rules.lock().unwrap();
        let rule = rules.iter().position(|r| head.starts_with(r.0)).map(|n| rules.remove(n).1);
        drop(rules);
        let mut versions = vec![json!({"path": "assets/7/versions/40", "published": true})];
        for upload in seen.lock().unwrap().iter().filter(|r| r.starts_with("PATCH")) {
            let path = format!("assets/7/versions/{}", 40 + versions.len());
            let live = upload.contains(r#""published":true"#);
            versions.push(json!({ "path": path, "published": live }));
        }
        let newest = (39 + versions.len()).to_string();
        let task = "universes/5/places/7/versions/41/luau-execution-sessions/s/tasks/t";
        let prints = json!([{"messages": ["one", "two\nlines"]}]);
        let boom = json!({"message": "TaskScript:12: boom"});
        let usual = [
            ("/assets/7", json!({"path": "operations/o1"})),
            ("/o1", json!({"done": true, "response": {"revisionId": newest}})),
            ("/versions", json!({ "assetVersions": versions })),
            ("/universe", json!({"universeId": 5})),
            ("-tasks", json!({"path": task, "state": "QUEUED"})),
            ("/logs", json!({ "luauExecutionSessionTaskLogs": prints })),
            ("/tasks/t", json!({"path": task, "state": "FAILED", "error": boom})),
        ];
        let path = head.split(' ').nth(1).unwrap();
        let usual = usual.iter().find(|(end, _)| path.ends_with(end));
        let reply = match rule {
            Some("hang") => return sleep(Duration::from_secs(60)),
            Some("") => return,
            Some(reply) => reply.into(),
            None => format!("200 OK\r\n\r\n{}", usual.unwrap().1),
        };
        let reply = reply.replacen("\r\n", "\r\nConnection: close\r\n", 1);
        let _ = write!(stream, "HTTP/1.1 {reply}");
        // Windows turns a plain close into a reset now and then, and curl calls that a failure
        let _ = stream.shutdown(std::net::Shutdown::Write);
        let _ = std::io::copy(&mut input, &mut std::io::sink());
    }

    fn has(text: &str, parts: &[&str]) {
        for part in parts {
            assert!(text.contains(part), "no {part:?} in: {text}");
        }
    }

    /// An error of the way, not of the agent's code.
    fn fails(sent: Result<impl std::fmt::Debug, String>, parts: &[&str]) {
        has(&sent.unwrap_err(), parts);
    }

    #[test]
    fn publish_goes_live_or_only_saves_and_never_twice() {
        let fake = Fake::new("good", &[]);
        assert_eq!(fake.with_yes(1, LIVE).unwrap().unwrap(), "version 41 is live (was 40)");
        has(&fake.sent(), &[r#""published":true"#, "application/octet-stream", "<roblox!"]);
        assert!(!fake.job(1).join("yes").exists(), "the yes counts once");
        fails(fake.send(1, LIVE), &["Nothing was sent", "went out before", "was 40"]);
        assert!(!fake.job(1).join("asks").exists(), "nobody is asked about what is out already");
        assert_eq!(fake.writes(), 1);
        let draft = fake.with_yes(2, DRAFT).unwrap().unwrap();
        assert_eq!(draft, "saved as version 42, not live (newest before: 41)");
    }

    #[test]
    fn cloud_brings_back_everything_with_the_agents_line() {
        let done = "200 OK\r\n\r\n{\"state\":\"COMPLETE\",\"output\":{\"results\":[5,{\"a\":1}]}}";
        let fake = Fake::new("cloud", &[("GET /cloud", done)]);
        let said = "ran in version 41\none\ntwo\nlines\n5\n{\"a\":1}";
        assert_eq!(fake.with_yes(1, CLOUD).unwrap().unwrap(), said);
        assert_eq!(fake.with_yes(2, CLOUD).unwrap().unwrap_err(), "TaskScript:12: boom");
        // `error('boom')` is line 12 for the agent; it must be line 12 of what Roblox gets.
        let script = || {
            let body = fake.sent().split_once("\r\n\r\n").unwrap().1.to_string();
            let body: Value = serde_json::from_str(&body).unwrap();
            assert_eq!(body["timeout"], "30s");
            body["script"].as_str().unwrap().to_string()
        };
        assert_eq!(script().lines().nth(9), Some("local R={Vector3.new(1, 2, 3),nil} "));
        assert_eq!(script().lines().nth(11), Some("error('boom')"));
        // In the first line of the text the comment stands before it. And the same part on another line is another question.
        let top = || fake.part(2, 1, CLOUD, "place.rbxl").unwrap();
        assert!(top().is_none());
        fake.yes(2);
        assert!(top().is_some());
        has(&script(), &["--[[]]local R={Vector3.new(1, 2, 3),nil} \nlocal a"]);
    }

    /// Not a yes from before the question, not one to another file or another way (a late click on the old question), and no `no`.
    #[test]
    fn only_a_yes_to_exactly_this_counts() {
        let fake = Fake::new("yes", &[]);
        assert!(fake.send(1, LIVE).unwrap().is_none());
        // The board is reading the question: it is not taken away and asked anew, a yes that comes meanwhile would go with it.
        let board = win::open_unwritten(&fake.job(1).join("asks")).unwrap();
        assert!(fake.send(1, LIVE).unwrap().is_none());
        drop(board);
        fake.yes(1);
        let late = fake.read(1, "yes");
        for (bytes, text) in [(place(&[]), DRAFT), (place(&["Folder"]), LIVE)] {
            fs::write(fake.job(1).join("place.rbxl"), bytes).unwrap();
            for wrong in [&late, "", &late] {
                fs::write(fake.job(1).join("yes"), wrong).unwrap();
                assert!(fake.send(1, text).unwrap().is_none());
                assert!(!fake.job(1).join("yes").exists(), "the board hides it");
            }
            // For "publish" the board says "It goes live"
            let what = if text == DRAFT { "draft" } else { "publish" };
            has(&fake.read(1, "asks"), &[&format!(r#""what":"{what}""#)]);
        }
        fake.yes(1);
        fs::write(fake.job(1).join("no"), "").unwrap();
        fails(fake.send(1, LIVE), &["Nothing was sent", "said no"]);
        assert_eq!(fake.writes(), 0);
    }

    /// He said yes to one file; another one lies there before curl reads it.
    #[test]
    fn the_file_under_the_yes_cannot_be_changed() {
        let fake = Fake::new("held", &[("GET", "hang")]);
        let place = fake.job(1).join("place.rbxl");
        let error = fake.stopped("GET", || assert!(fs::write(place, "<roblox!two").is_err()));
        has(&error, &["Nothing was sent", "Stopped"]);
    }

    #[test]
    fn what_the_preview_studio_wrote_does_not_go_live() {
        let fake = Fake::new("preview", &[]);
        let saved = fake.job(1).join("saved.rbxl");
        fs::write(&saved, place(&[])).unwrap();
        let send = |text| fake.part(1, 1, text, "saved.rbxl");
        fails(send(LIVE), &["Nothing was sent", "--@ publish 7 draft"]);
        assert!(send(DRAFT).unwrap().is_none(), "a draft may be asked for");
        // It went to a file of the agent, who sends that in as a place of its own
        written_by_studio(&fake.home, &saved).unwrap();
        fails(fake.send(2, LIVE), &["Nothing was sent", "--@ publish 7 draft"]);
        fs::write(fake.job(3).join("place.rbxl"), place(&["Folder"])).unwrap();
        assert!(fake.send(3, LIVE).unwrap().is_none(), "no Studio has written this one");
    }

    #[test]
    fn what_else_went_live_and_what_did_not_is_named() {
        let newer = "200 OK\r\n\r\n{\"assetVersions\":[{\"path\":\"42\",\"published\":true},{\"path\":\"41\",\"published\":true}]}";
        let fake = Fake::new("unions", &[]);
        let classes = ["UnionOperation", "Part", "WrapLayer", "UnionOperation"];
        fs::write(fake.job(1).join("place.rbxl"), place(&classes)).unwrap();
        let end = "is live (was 40). Roblox does not take changes to its 2 UnionOperation, 1 WrapLayer this way: publish those from Studio";
        has(&fake.with_yes(1, LIVE).unwrap().unwrap(), &[end]);
        let xml = r#"<roblox version="4"><Item class="WrapLayer" referent="a"></Item></roblox>"#;
        for (name, text, said) in
            [("a.rbxlx", xml, "1 WrapLayer"), ("b.rbxl", "<roblox!hm", "could not look")]
        {
            let file = fake.home.join(name);
            fs::write(&file, text).unwrap();
            has(&left_out(&file), &[said]);
        }
        let list = "GET /assets/v1/assets/7/versions";
        let before = "200 OK\r\n\r\n{\"assetVersions\":[{\"path\":\"40\",\"published\":true}]}";
        let fake = Fake::new("newer", &[(list, before), (list, newer)]);
        let said = fake.with_yes(1, LIVE).unwrap().unwrap();
        has(&said, &["version 41 went live (was 40)", "sent version 42"]);
    }

    /// Each of these may have done its work before the answer was lost.
    #[test]
    fn a_lost_answer_is_never_sent_again() {
        for answer in ["", "500 No\r\n\r\n", "200 OK\r\n\r\nhm"] {
            let fake = Fake::new("unclear", &[("PATCH", answer), ("POST", answer)]);
            let maybe = ["May be live", "was 40, now it is 41", "does not repeat"];
            fails(fake.with_yes(1, LIVE), &maybe);
            fails(fake.with_yes(2, CLOUD), &["May have run", "does not repeat"]);
            assert_eq!(fake.writes(), 2, "{answer}");
        }
        let fake = Fake::new("lost", &[("GET /assets/v1/operations", "403 No\r\n\r\n{}")]);
        fails(fake.with_yes(1, LIVE), &["May be live", "refuses the key"]);
        let unlisted = "200 OK\r\n\r\n{\"assetVersions\":[{\"path\":\"assets/7/versions/41\"}]}";
        let fake = Fake::new("unlisted", &[("GET /assets/v1/assets/7/versions", unlisted); 999]);
        fails(fake.with_yes(1, LIVE), &["May be live", "as version 41 but"]);
    }

    #[test]
    fn a_refusal_is_no_maybe() {
        let broken = "200 OK\r\n\r\n{\"done\":true,\"error\":{\"message\":\"bad file\"}}";
        let refused = "400 No\r\n\r\n{\"message\":\"hm\"}";
        let fake = Fake::new("refused", &[("PATCH", broken), ("PATCH", refused)]);
        fails(fake.with_yes(5, LIVE), &["Nothing was sent", "bad file"]);
        fails(fake.with_yes(6, LIVE), &["Nothing was sent", "400: hm"]);
        fake.with_yes(4, LIVE).expect("5 and 6 have sent nothing, so 4 is not too old").unwrap();
        fails(fake.with_yes(3, LIVE), &["Nothing was sent", "newer job 4"]);
        fs::write(fake.job(8).join("place.rbxl"), "PK").unwrap();
        fails(fake.send(8, LIVE), &["no .rbxl"]);
        fs::write(fake.home.join("server"), "http://127.0.0.1:1").unwrap(); // nobody listens there
        fails(fake.with_yes(9, LIVE), &["Nothing was sent", "failed (curl: (7)"]);
    }

    #[test]
    fn limits_are_waited_for_inside_max() {
        let soon = "429 Slow\r\nretry-after: 3\r\n\r\n{}";
        let fake = Fake::new("limit", &[("POST", soon), ("POST", soon), ("GET /cloud", soon)]);
        fake.with_yes(1, CLOUD).unwrap().unwrap_err();
        assert_eq!(fake.writes(), 3);
        let fake = Fake::new("late", &[("POST", "429 Slow\r\nretry-after: 3252\r\n\r\n{}")]);
        fails(fake.with_yes(1, CLOUD), &["Nothing was sent", "limit", "162.6s"]);
        assert_eq!(fake.writes(), 1);
        // "Again at once", without end: the pause grew until this died. Now its time runs out, maybe in the middle of a try.
        let again = ("POST", "429 Slow\r\nretry-after: 0\r\n\r\n{}");
        let short = CLOUD.replace("30s", "3s");
        Fake::new("at-once", &[again; 200]).with_yes(1, &short).unwrap_err();
    }

    #[test]
    fn a_stop_ends_every_wait() {
        let fake = Fake::new("stop", &[("PATCH", "hang")]);
        let began = Instant::now();
        let error = fake.stopped("PATCH", || {
            // While job 1 sends, job 2 must wait for the place.
            fake.job(2); // here, or two threads make it at once
            scope(|s| {
                let two = s.spawn(|| fake.send(2, LIVE));
                sleep(Duration::from_millis(100));
                assert!(!two.is_finished() && !fake.job(2).join("asks").exists());
                fs::write(fake.job(2).join("stop"), "").unwrap();
                fails(two.join().unwrap(), &["Nothing was sent", "another job", "Stopped"]);
            });
        });
        has(&error, &["May be live", "now it is unknown", "Stopped"]);
        assert!(began.elapsed() < Duration::from_secs(30), "half as long as the server hangs");
    }

    #[test]
    fn a_bad_key_says_where_it_belongs() {
        let refused = "401 No\r\n\r\n{\"errors\":[{\"message\":\"Invalid API Key\"}]}";
        let fake = Fake::new("key", &[("GET", refused)]);
        let file = fake.home.join("key");
        let place = file.to_str().unwrap();
        fails(fake.with_yes(1, LIVE), &["Invalid API Key", "asset:read", place]);
        for bad in ["", "a\"\nurl = \"http://x", "{\"key\":\"a\"}", "two words"] {
            fs::write(&file, bad).unwrap();
            fails(fake.send(3, LIVE), &["Nothing was sent", "no Roblox key", place]);
        }
    }

    /// Not when the server repeats it in a refusal, not to who lists the programs of this PC, not into kit's folder.
    #[test]
    fn the_key_never_gets_out() {
        let echo = "400 No\r\n\r\n{\"message\":\"RBX-secret/key+0123456789== is odd\"}";
        let fake = Fake::new("leak", &[("PATCH", "hang"), ("POST", echo)]);
        let error = fake.with_yes(2, CLOUD).unwrap_err();
        assert!(error.contains("(key) is odd") && !error.contains(KEY), "{error}");
        let error = fake.stopped("PATCH", || {
            let all = "(Get-CimInstance Win32_Process -Filter \"name='curl.exe'\").CommandLine";
            let all = Command::new("powershell").args(["-NoProfile", "-Command", all]).output();
            let all = String::from_utf8_lossy(&all.unwrap().stdout).to_string();
            assert!(all.contains("-q -K -") && !all.contains(KEY), "{all}");
        });
        assert!(!error.contains(KEY), "{error}");
        let mut folders = vec![fake.home.clone()];
        while let Some(folder) = folders.pop() {
            for file in fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()) {
                if file.is_dir() {
                    folders.push(file);
                } else if !file.ends_with("key") {
                    let text = fs::read(&file).unwrap();
                    assert!(!String::from_utf8_lossy(&text).contains(KEY), "{}", file.display());
                }
            }
        }
    }
}
