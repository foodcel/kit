//! Roblox's servers: `--@ publish` sends a place file, `--@ cloud` runs code in a saved place. The hub calls `send`, and
//! once more when `yes` or `no` has come.
//!
//! The one idea: what changes a live game happens once or not at all. `once` is written before the request leaves. From
//! then on `open` stays true until Roblox has surely refused, and while it is true an error says "may have", never "not".

use crate::job::{Kind, Part};
use crate::win;
use rbx_dom_weak::types::SharedString;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// What a part brings back. The error of a `cloud` part already carries the agent's own line number.
#[derive(Debug, Default)]
pub struct Sent {
    /// "version 41 is live (was 40)", "ran in version 41"
    pub say: String,
    pub values: Vec<Value>,
    pub prints: Vec<String>,
    pub error: Option<String>,
}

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
const DONE: [&str; 3] = ["COMPLETE", "FAILED", "CANCELLED"];

/// A test talks to its own server, or to none.
fn server(home: &Path) -> String {
    if cfg!(test) {
        return text(&home.join("server"));
    }
    "https://apis.roblox.com".into()
}

/// Plays a `publish` or `cloud` part; `file` is the name of the place in the job's folder. `None`: it waits for the
/// owner's yes. `r` is what the parts before returned, for `R` in the code: each a Luau expression on one line, `nil` for
/// none. An error is the whole sentence for the agent.
pub fn send(
    home: &Path,
    job: &Path,
    part: &Part,
    file: &str,
    r: &[String],
) -> Result<Option<Sent>, String> {
    let mut web = Web {
        home,
        job,
        part,
        key: read_key(home),
        end: Instant::now() + part.max,
        open: false,
        doubt: String::new(),
    };
    let result = match part.kind {
        _ if web.key.is_empty() => Err(format!("there is no Roblox key. {}", web.owner())),
        Kind::Publish { place, draft } => web.publish(file, place, draft),
        Kind::Cloud { place } => web.cloud(place, r),
        _ => Err("this part is not for Roblox's servers.".into()),
    };
    let doubt = &web.doubt;
    result.map_err(|why| match web.open {
        true => format!("{doubt}. {why} kit does not repeat it: look there first."),
        false => format!("Nothing was sent: {why}"),
    })
}

/// This place, which Studio has written, is about to leave its job for a file of the agent.
pub fn written_by_studio(home: &Path, place: &Path) -> std::io::Result<()> {
    let line = format!("{}\n", SharedString::new(fs::read(place)?).hash());
    let mut list = OpenOptions::new().create(true).append(true).open(home.join(BY_STUDIO))?;
    list.write_all(line.as_bytes())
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
fn left_out(place: &[u8]) -> String {
    let dom = match place.starts_with(b"<roblox!") {
        true => rbx_binary::from_reader(place).ok(),
        false => rbx_xml::from_reader_default(place).ok(),
    };
    let Some(dom) = dom else {
        return ". kit could not look for unions in it, which only Studio can publish".into();
    };
    let known = rbx_reflection_database::get_bundled();
    let mut found = BTreeMap::new();
    for thing in dom.descendants() {
        let class = known.classes.get(thing.class.as_str());
        let mut above = class.into_iter().flat_map(|c| known.superclasses_iter(c));
        if above.any(|c| ONLY_STUDIO.contains(&c.name)) {
            *found.entry(thing.class.as_str()).or_insert(0) += 1;
        }
    }
    if found.is_empty() {
        return String::new();
    }
    let found: Vec<_> = found.iter().map(|(class, n)| format!("{n} {class}")).collect();
    let found = found.join(", ");
    format!(". Roblox does not take changes to its {found} this way: publish those from Studio")
}

/// One part on its way. No `Debug`: the key must not be printable.
struct Web<'a> {
    home: &'a Path,
    job: &'a Path,
    part: &'a Part,
    key: String,
    end: Instant,
    open: bool,
    doubt: String,
}

impl Web<'_> {
    fn owner(&self) -> String {
        let file = self.home.join("key");
        let file = file.display();
        format!(
            "The owner makes one at https://create.roblox.com/dashboard/credentials with the rights {RIGHTS} and puts it into {file}"
        )
    }

    fn publish(&mut self, file: &str, place: u64, draft: bool) -> Result<Option<Sent>, String> {
        self.end += UPLOAD;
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
        let studio = left_out(&bytes);
        let mb = bytes.len() as f64 / 1e6;
        let say = format!("Send this place file ({mb:.1} MB) to place {place}: {state}{studio}");
        if !self.allowed(if draft { "draft" } else { "publish" }, place, &say, bytes)? {
            return Ok(None);
        }

        let before = self.versions(place)?[0].0;
        let doubt = format!("May be {state} in place {place}: its newest version was {before}");
        self.once(doubt)?;
        tell("note the job", writeln!(log, "{number}"))?;
        let version = self.upload(file, kind, place, draft);
        if version.is_err() && self.open {
            self.end = Instant::now() + AFTER;
            let now = self.versions(place).map(|v| v[0].0.to_string());
            self.doubt += &format!(", now it is {}", now.unwrap_or("unknown".into()));
        } else if version.is_err() {
            tell("note the job", writeln!(log, "{last}"))?;
        }
        let (version, live) = version?;
        let say = match draft {
            true => {
                format!("saved as version {version}, not live (newest before: {before}){studio}")
            }
            false if live != version => format!(
                "version {version} went live (was {before}), but somebody has sent version {live} since: players get that one{studio}"
            ),
            false => format!("version {version} is live (was {before}){studio}"),
        };
        Ok(Some(Sent { say, ..Sent::default() }))
    }

    /// Sends the file, waits until Roblox has worked through it, and until the place's list of versions shows it. Its
    /// version, and the newest one that is live.
    fn upload(
        &mut self,
        file: &str,
        kind: &str,
        place: u64,
        draft: bool,
    ) -> Result<(u64, u64), String> {
        let request = json!({"assetId": place, "assetType": "Place", "published": !draft});
        let request = format!("request={request}");
        let form = format!("form = \"fileContent=@{file};type={kind}\"");
        let form = format!("request = PATCH\nform-string = {request:?}\n{form}");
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
            let all = self.versions(place).unwrap_or_default();
            if all.contains(&(version, !draft)) {
                return Ok((version, all.iter().find(|v| v.1).map_or(0, |v| v.0)));
            }
            let why = format!("Roblox took it as version {version} but does not list it so.");
            self.wait(SECOND).map_err(|_| why)?;
        }
    }

    fn cloud(&mut self, place: u64, r: &[String]) -> Result<Option<Sent>, String> {
        let code = format!("local R={{{}}} {}", r.join(","), self.part.code);
        if r.iter().any(|value| value.contains(['\n', '\r'])) {
            return Err("a value in R has a line break, the line numbers would be wrong.".into());
        }
        let say = format!("Run in place {place}, with the game's real saved data:\n{code}");
        if !self.allowed("cloud", place, &say, vec![])? {
            return Ok(None);
        }

        // On no page of Roblox's, but it answered on 23 Dec 2026. Null: no such place.
        let game = self.call(&format!("universes/v1/places/{place}/universe"), "")?;
        let game = game["universeId"].as_u64();
        let game = game.ok_or_else(|| format!("Roblox knows no place {place}."))?;
        // Empty lines in front make Roblox count as the agent does. The comment keeps them from being trimmed.
        let script = format!("--[[]]{}{code}", "\n".repeat(self.part.line - 1));
        let time = self.part.max.as_secs().clamp(1, 300); // F184
        let body = json!({"script": script, "timeout": format!("{time}s")}).to_string();
        let file = self.job.join("cloud.json");
        tell("write cloud.json", fs::write(file, body))?;
        let doubt = format!("May have run in place {place} and changed its saved data");
        self.once(doubt)?;
        let url = format!("cloud/v2/universes/{game}/places/{place}/luau-execution-session-tasks");
        let body = "header = \"content-type: application/json\"\ndata-binary = \"@cloud.json\"";
        let mut task = self.call(&url, body)?;
        let path = task["path"].as_str().unwrap_or_default();
        let version = path.split('/').nth(5).unwrap_or("unknown").to_string();
        let url = format!("cloud/v2/{path}");

        // Roblox itself ends the code after `time`; its server needs some seconds to start (F187).
        self.end = Instant::now() + Duration::from_secs(time) + 30 * SECOND;
        while !DONE.iter().any(|s| task["state"] == *s) {
            self.wait(SECOND)?;
            task = self.call(&url, "")?;
        }
        self.end = Instant::now() + AFTER;
        let logs = self.call(&format!("{url}/logs"), "").unwrap_or_default();
        let chunks = list(&logs["luauExecutionSessionTaskLogs"]);
        let prints = chunks.flat_map(|c| list(&c["messages"]));
        let prints = prints.filter_map(|p| p.as_str().map(String::from));
        let mut prints: Vec<_> = prints.collect();
        // The code has run by now, so trouble with its prints is only a line among them.
        if logs.is_null() || !matches!(logs["nextPageToken"].as_str(), None | Some("")) {
            prints.push("(kit could not get all prints)".into());
        }
        let failed = task["state"] != "COMPLETE";
        Ok(Some(Sent {
            say: format!("ran in version {version}"),
            values: list(&task["output"]["results"]).cloned().collect(),
            prints,
            error: failed.then(|| words(&task).into()),
        }))
    }

    /// Is the owner's yes there, for exactly this: does it hold the print of what is asked now? If he was not asked yet, or something else, this asks him.
    fn allowed(
        &self,
        what: &str,
        place: u64,
        say: &str,
        mut sent: Vec<u8>,
    ) -> Result<bool, String> {
        if self.job.join("no").exists() {
            return Err("the owner said no.".into());
        }
        // The print is of the whole question, so a late click on an old one cannot count for this one. With the line: the
        // same part twice in a job is two questions.
        sent.extend(format!("{} {what} {place} {say}", self.part.line).bytes());
        let print = SharedString::new(sent).hash().to_string();
        let asks = json!({"what": what, "place": place, "say": say, "file": print}).to_string();
        if fs::read_to_string(self.job.join("asks")).is_ok_and(|a| a == asks) {
            let yes = self.job.join("yes");
            if text(&yes) == print {
                return Ok(true);
            } else if yes.exists() {
                // The board hides a question that has a `yes`, so a wrong one would keep the job waiting for ever.
                tell("take away a wrong `yes`", fs::remove_file(yes))?;
            }
            return Ok(false);
        }
        self.use_up_yes()?; // it was for something else
        tell("ask the owner", fs::write(self.job.join("asks"), asks))?;
        Ok(false)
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
        let line = format!("line {}: ", self.part.line);
        if let Some(before) = text.lines().find(|l| l.starts_with(&line)) {
            return Err(format!("this part went out before. {before}."));
        }
        tell("write `once`", writeln!(once, "{line}{doubt}").and_then(|()| once.sync_all()))?;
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
    fn versions(&mut self, place: u64) -> Result<Vec<(u64, bool)>, String> {
        let answer = self.call(&format!("assets/v1/assets/{place}/versions"), "")?;
        let read = |v: &Value| Some((number(&v["path"])?, v["published"] == true));
        let mut all: Vec<_> = list(&answer["assetVersions"]).filter_map(read).collect();
        all.sort_by(|a, b| b.cmp(a));
        match all.is_empty() {
            true => Err(format!("Roblox names no version of place {place}.")),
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
            let nothing_happened = refused || NOT_LEFT.contains(&exit);
            if nothing_happened && !write.is_empty() {
                self.open = false;
            }
            let mut said = words(&answer).to_string();
            if answer.is_null() {
                said = body.trim().chars().take(200).collect();
            }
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
    use rbx_dom_weak::{InstanceBuilder, WeakDom};
    use std::io::{BufRead, BufReader};
    use std::net::{TcpListener, TcpStream};
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::thread::{sleep, spawn};

    const KEY: &str = "RBX-secret/key+0123456789==";
    const LIVE: Kind = Kind::Publish { place: 7, draft: false };
    const DRAFT: Kind = Kind::Publish { place: 7, draft: true };
    const CLOUD: Kind = Kind::Cloud { place: 7 };

    /// A home, and a server that plays Roblox: place 7 has version 40; an upload makes 41; a task fails in the agent's
    /// line 12. A test puts its own answers in front of these.
    struct Fake {
        home: PathBuf,
        seen: Arc<Mutex<Vec<String>>>,
    }

    /// Method and path begin with this: then this, and it is used up. "" cuts the connection, "hang" never answers.
    type Rule = (&'static str, &'static str);

    impl Fake {
        fn new(name: &str, rules: &[Rule]) -> Fake {
            let home =
                std::env::temp_dir().join(format!("kit-cloud-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&home);
            fs::create_dir_all(home.join("jobs")).unwrap();
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            fs::write(home.join("server"), format!("http://{}", listener.local_addr().unwrap()))
                .unwrap();
            fs::write(home.join("key"), format!("\u{feff}{{\"apiKey\":\"{KEY}\"}}\r\n")).unwrap();
            let seen = Arc::new(Mutex::new(Vec::new()));
            let (log, rules) = (seen.clone(), Arc::new(Mutex::new(rules.to_vec())));
            spawn(move || {
                for stream in listener.incoming() {
                    let (log, rules) = (log.clone(), rules.clone());
                    spawn(move || answer(stream.unwrap(), &log, &rules));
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

        fn send(&self, number: u32, kind: Kind) -> Result<Option<Sent>, String> {
            send(
                &self.home,
                &self.job(number),
                &part(kind),
                "place.rbxl",
                &["Vector3.new(1, 2, 3)".into(), "nil".into()],
            )
        }

        /// What the board does: the print of the question goes into `yes`.
        fn yes(&self, number: u32) {
            let asks = fs::read_to_string(self.job(number).join("asks")).unwrap();
            let asks: Value = serde_json::from_str(&asks).unwrap();
            fs::write(self.job(number).join("yes"), asks["file"].as_str().unwrap()).unwrap();
        }

        /// Asks, gets the yes, sends.
        fn with_yes(&self, number: u32, kind: Kind) -> Result<Sent, String> {
            assert!(self.send(number, kind.clone())?.is_none());
            self.yes(number);
            self.send(number, kind).map(|sent| sent.expect("the yes was there"))
        }

        fn count(&self, start: &str) -> usize {
            self.seen.lock().unwrap().iter().filter(|r| r.starts_with(start)).count()
        }

        fn writes(&self) -> usize {
            self.count("PATCH") + self.count("POST")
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

    fn part(kind: Kind) -> Part {
        let max = Duration::from_secs(5);
        Part {
            kind,
            line: 10,
            code: "\nlocal a = 1\nerror('boom')".into(),
            max,
            go_on: false,
            measure: false,
            player: 1,
        }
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
        let request = format!("{head}{}", String::from_utf8_lossy(&body));
        assert!(head.contains(&format!("x-api-key: {KEY}\r\n")), "{head}");
        let published = request.contains(r#""published":true"#);
        let rule = {
            let mut rules = rules.lock().unwrap();
            let found = rules.iter().position(|r| head.starts_with(r.0));
            found.map(|i| rules.remove(i).1)
        };
        let uploads = {
            let mut seen = seen.lock().unwrap();
            seen.push(request);
            let sent = seen.iter().filter(|r| r.starts_with("PATCH"));
            sent.map(|r| r.contains(r#""published":true"#)).collect::<Vec<_>>()
        };
        let task = "universes/5/places/7/versions/41/luau-execution-sessions/s/tasks/t";
        let ok = |body: String| format!("200 OK\r\n\r\n{body}");
        let versions = || {
            let new = uploads.iter().enumerate().rev();
            let new = new.map(
                |(i, p)| json!({"path": format!("assets/7/versions/{}", 41 + i), "published": p}),
            );
            let old = json!({"path": "assets/7/versions/40", "published": true});
            json!({"assetVersions": new.chain([old]).collect::<Vec<_>>()}).to_string()
        };
        let reply = match rule {
            Some("hang") => return sleep(Duration::from_secs(60)),
            Some("") => return,
            Some(reply) => reply.to_string(),
            None if head.starts_with("PATCH /assets/v1/assets/7 ") => {
                ok(r#"{"path":"operations/o1"}"#.into())
            }
            None if head.contains("/operations/o1 ") => {
                let response = json!({"revisionId": (40 + uploads.len()).to_string(), "isPublished": published});
                ok(json!({"path": "operations/o1", "done": true, "response": response}).to_string())
            }
            None if head.contains("/assets/7/versions ") => ok(versions()),
            None if head.contains("/v1/places/7/universe ") => ok(r#"{"universeId":5}"#.into()),
            None if head.starts_with("POST") => {
                ok(json!({"path": task, "state": "QUEUED"}).to_string())
            }
            None if head.contains("/logs ") => {
                ok(json!({"luauExecutionSessionTaskLogs": [{"messages": ["one", "two\nlines"]}]})
                    .to_string())
            }
            None if head.contains("/tasks/t ") => ok(json!({"path": task, "state": "FAILED",
                "error": {"code": "SCRIPT_ERROR", "message": "TaskScript:12: boom"}})
            .to_string()),
            None => "404 Not Found\r\n\r\n{\"message\":\"nothing here\"}".into(),
        };
        let _ =
            write!(stream, "HTTP/1.1 {}", reply.replacen("\r\n", "\r\nConnection: close\r\n", 1));
        // Windows turns a plain close into a reset now and then, and curl calls that a failure
        let _ = stream.shutdown(std::net::Shutdown::Write);
        let _ = std::io::copy(&mut input, &mut std::io::sink());
    }

    fn has(text: &str, parts: &[&str]) {
        for part in parts {
            assert!(text.contains(part), "no {part:?} in: {text}");
        }
    }

    #[test]
    fn publish_goes_live_or_only_saves() {
        let fake = Fake::new("good", &[]);
        assert_eq!(fake.with_yes(1, LIVE).unwrap().say, "version 41 is live (was 40)");
        assert_eq!(
            fake.with_yes(2, DRAFT).unwrap().say,
            "saved as version 42, not live (newest before: 41)"
        );
        let seen = fake.seen.lock().unwrap();
        let sent = seen.iter().find(|r| r.starts_with("PATCH")).unwrap();
        has(
            sent,
            &["multipart/form-data", r#""published":true"#, "application/octet-stream", "<roblox!"],
        );
    }

    #[test]
    fn cloud_brings_back_everything_with_the_agents_line() {
        let done = r#"200 OK

{"state":"COMPLETE","output":{"results":[5,{"a":[1]}]}}"#;
        let fake = Fake::new("cloud", &[("GET /cloud", done)]);
        let ran = fake.with_yes(1, CLOUD).unwrap();
        assert_eq!(json!(ran.values), json!([5, {"a": [1]}]));
        assert_eq!((ran.say.as_str(), ran.error), ("ran in version 41", None));
        assert_eq!(ran.prints, ["one", "two\nlines"]);
        assert_eq!(fake.with_yes(2, CLOUD).unwrap().error.unwrap(), "TaskScript:12: boom");
        // `error('boom')` is line 12 for the agent; it must be line 12 of what Roblox gets.
        let sent = || -> Value {
            let seen = fake.seen.lock().unwrap();
            let last = seen.iter().rfind(|r| r.starts_with("POST")).unwrap();
            serde_json::from_str(last.split("\r\n\r\n").nth(1).unwrap()).unwrap()
        };
        let body = sent();
        assert_eq!(body["script"].as_str().unwrap().lines().nth(11), Some("error('boom')"));
        let first = body["script"].as_str().unwrap().lines().nth(9);
        assert_eq!(first, Some("local R={Vector3.new(1, 2, 3),nil} "));
        assert_eq!(body["timeout"], "5s");
        // In the first line of the text the comment stands before it
        let mut top = part(CLOUD);
        top.line = 1;
        let ask = || send(&fake.home, &fake.job(3), &top, "place.rbxl", &["5".into()]).unwrap();
        assert!(ask().is_none());
        fake.yes(3);
        ask();
        assert!(sent()["script"].as_str().unwrap().starts_with("--[[]]local R={5} \nlocal a"));
    }

    #[test]
    fn nothing_goes_without_the_yes() {
        let fake = Fake::new("yes", &[]);
        for kind in [LIVE, CLOUD] {
            assert!(fake.send(1, kind.clone()).unwrap().is_none());
            assert!(fake.send(1, kind).unwrap().is_none());
        }
        fs::write(fake.job(2).join("yes"), "").unwrap(); // nobody was asked yet
        assert!(fake.send(2, LIVE).unwrap().is_none());
        assert!(fake.send(2, LIVE).unwrap().is_none());
        fake.yes(2);
        fs::write(fake.job(2).join("no"), "").unwrap();
        has(&fake.send(2, LIVE).unwrap_err(), &["Nothing was sent", "said no"]);
        assert_eq!(fake.writes(), 0);
    }

    #[test]
    fn the_yes_is_for_this_file_place_and_way() {
        let fake = Fake::new("print", &[]);
        let place = fake.job(1).join("place.rbxl");
        for (bytes, kind) in [("<roblox!two", LIVE), ("<roblox!one", DRAFT)] {
            fs::write(&place, "<roblox!one").unwrap();
            assert!(fake.send(1, LIVE).unwrap().is_none());
            fake.yes(1);
            fs::write(&place, bytes).unwrap();
            assert!(fake.send(1, kind.clone()).unwrap().is_none());
            assert!(fake.send(1, kind).unwrap().is_none(), "the old yes is gone");
        }
        assert_eq!(fake.writes(), 0);
    }

    /// The owner clicks on what his board still shows, while something else is asked already.
    #[test]
    fn a_late_yes_does_not_count() {
        let fake = Fake::new("late-yes", &[]);
        assert!(fake.send(1, LIVE).unwrap().is_none());
        fake.yes(1);
        let late = fs::read(fake.job(1).join("yes")).unwrap();
        assert!(fake.send(1, DRAFT).unwrap().is_none());
        for wrong in [b"", late.as_slice()] {
            fs::write(fake.job(1).join("yes"), wrong).unwrap();
            assert!(fake.send(1, DRAFT).unwrap().is_none());
            assert!(!fake.job(1).join("yes").exists(), "the board must show the question again");
        }
        assert_eq!(fake.writes(), 0);
        let asks = fs::read_to_string(fake.job(1).join("asks")).unwrap();
        has(&asks, &[r#""what":"draft""#]); // for "publish" the board says "It goes live"
        fake.yes(1);
        assert!(fake.send(1, DRAFT).unwrap().is_some());
        assert!(fake.send(2, LIVE).unwrap().is_none());
        has(&fs::read_to_string(fake.job(2).join("asks")).unwrap(), &[r#""what":"publish""#]);
    }

    /// He said yes to one file; another one lies there before curl reads it.
    #[test]
    #[cfg(windows)]
    fn the_file_under_the_yes_cannot_be_changed() {
        let fake = Fake::new("held", &[("GET", "hang")]);
        assert!(fake.send(1, LIVE).unwrap().is_none());
        fake.yes(1);
        std::thread::scope(|s| {
            let sending = s.spawn(|| fake.send(1, LIVE));
            while fake.count("GET") == 0 {
                sleep(Duration::from_millis(5));
            }
            assert!(fs::write(fake.job(1).join("place.rbxl"), "<roblox!two").is_err());
            fs::write(fake.job(1).join("stop"), "").unwrap();
            has(&sending.join().unwrap().unwrap_err(), &["Nothing was sent", "Stopped"]);
        });
    }

    #[test]
    fn the_same_part_twice_is_two_questions() {
        let fake = Fake::new("twice", &[]);
        fake.with_yes(1, CLOUD).unwrap();
        let mut second = part(CLOUD);
        second.line = 20;
        let again =
            |r: &str| send(&fake.home, &fake.job(1), &second, "place.rbxl", &[r.into()]).unwrap();
        assert!(again("nil").is_none());
        let asks = fs::read_to_string(fake.job(1).join("asks")).unwrap();
        second.line = 30;
        let third = send(&fake.home, &fake.job(1), &second, "place.rbxl", &["nil".into()]);
        assert!(third.unwrap().is_none());
        assert_ne!(asks, fs::read_to_string(fake.job(1).join("asks")).unwrap());
    }

    #[test]
    fn what_the_preview_studio_wrote_does_not_go_live() {
        let fake = Fake::new("preview", &[]);
        fs::write(fake.job(1).join("saved.rbxl"), place(&[])).unwrap();
        let send = |kind| send(&fake.home, &fake.job(1), &part(kind), "saved.rbxl", &[]);
        has(&send(LIVE).unwrap_err(), &["Nothing was sent", "--@ publish 7 draft"]);
        assert!(send(DRAFT).unwrap().is_none(), "a draft may be asked for");
        // It went to a file of the agent, who sends that in as a place of its own
        written_by_studio(&fake.home, &fake.job(1).join("saved.rbxl")).unwrap();
        has(&fake.send(2, LIVE).unwrap_err(), &["Nothing was sent", "--@ publish 7 draft"]);
        fs::write(fake.job(3).join("place.rbxl"), place(&["Folder"])).unwrap();
        assert!(fake.send(3, LIVE).unwrap().is_none(), "no Studio has written this one");
    }

    #[test]
    fn a_version_sent_right_after_ours_is_named() {
        let list = |n: &str| format!("200 OK\r\n\r\n{{\"assetVersions\":[{n}]}}");
        let one = |n| format!("{{\"path\":\"assets/7/versions/{n}\",\"published\":true}}");
        let before = list(&one(40)).leak();
        let after = list(&[one(42), one(41), one(40)].join(",")).leak();
        let path = "GET /assets/v1/assets/7/versions";
        let fake = Fake::new("newer", &[(path, before), (path, after)]);
        has(&fake.with_yes(1, LIVE).unwrap().say, &["version 41 went live", "sent version 42"]);
    }

    #[test]
    fn what_only_studio_can_publish_is_named() {
        let fake = Fake::new("unions", &[]);
        let classes = ["UnionOperation", "Part", "WrapLayer", "UnionOperation"];
        fs::write(fake.job(1).join("place.rbxl"), place(&classes)).unwrap();
        let end = "is live (was 40). Roblox does not take changes to its 2 UnionOperation, 1 WrapLayer this way: publish those from Studio";
        has(&fake.with_yes(1, LIVE).unwrap().say, &[end]);
        let xml =
            r#"<roblox version="4"><Item class="SurfaceAppearance" referent="a"></Item></roblox>"#;
        has(&left_out(xml.as_bytes()), &["1 SurfaceAppearance"]);
        has(&left_out(b"<roblox!hm"), &["could not look"]);
    }

    #[test]
    fn never_twice() {
        let fake = Fake::new("once", &[]);
        fake.with_yes(1, LIVE).unwrap();
        assert!(!fake.job(1).join("yes").exists(), "the yes counts once");
        has(
            &fake.with_yes(1, LIVE).unwrap_err(),
            &["Nothing was sent", "went out before", "was 40"],
        );
        assert_eq!(fake.writes(), 1);
    }

    /// Each of these may have done its work before the answer was lost.
    #[test]
    fn a_lost_answer_is_never_sent_again() {
        for (name, answer) in [("cut", ""), ("500", "500 No\r\n\r\n"), ("odd", "200 OK\r\n\r\nhm")]
        {
            let fake = Fake::new(name, &[("PATCH", answer), ("POST", answer)]);
            has(
                &fake.with_yes(1, LIVE).unwrap_err(),
                &["May be live", "was 40, now it is 41", "does not repeat"],
            );
            has(&fake.with_yes(2, CLOUD).unwrap_err(), &["May have run", "does not repeat"]);
            assert_eq!(fake.writes(), 2, "{name}");
        }
        let fake = Fake::new("lost", &[("GET /assets/v1/operations", "403 No\r\n\r\n{}")]);
        has(&fake.with_yes(1, LIVE).unwrap_err(), &["May be live", "refuses the key"]);
        let unlisted = "200 OK\r\n\r\n{\"assetVersions\":[{\"path\":\"assets/7/versions/41\"}]}";
        let rules = vec![("GET /assets/v1/assets/7/versions", unlisted); 999];
        let fake = Fake::new("unlisted", &rules);
        has(&fake.with_yes(1, LIVE).unwrap_err(), &["May be live", "as version 41 but"]);
    }

    #[test]
    fn a_refusal_is_no_maybe() {
        let broken = "200 OK\r\n\r\n{\"done\":true,\"error\":{\"message\":\"bad file\"}}";
        let fake = Fake::new(
            "refused",
            &[("PATCH", broken), ("PATCH", "400 No\r\n\r\n{\"message\":\"hm\"}")],
        );
        has(&fake.with_yes(5, LIVE).unwrap_err(), &["Nothing was sent", "bad file"]);
        has(&fake.with_yes(6, LIVE).unwrap_err(), &["Nothing was sent", "400: hm"]);
        fake.with_yes(4, LIVE).expect("5 and 6 have sent nothing, so 4 is not too old");
        has(&fake.with_yes(3, LIVE).unwrap_err(), &["Nothing was sent", "newer job 4"]);
        fs::write(fake.job(8).join("place.rbxl"), "PK").unwrap();
        has(&fake.send(8, LIVE).unwrap_err(), &["no .rbxl"]);
        fs::write(fake.home.join("server"), "http://127.0.0.1:1").unwrap(); // nobody listens there
        has(&fake.with_yes(9, LIVE).unwrap_err(), &["Nothing was sent", "failed (curl: (7)"]);
    }

    #[test]
    fn limits_are_waited_for_inside_max() {
        let soon = "429 Slow\r\nretry-after: 3\r\n\r\n{}";
        let fake = Fake::new("limit", &[("POST", soon), ("POST", soon), ("GET /cloud", soon)]);
        fake.with_yes(1, CLOUD).unwrap();
        assert_eq!(fake.writes(), 3);
        let fake = Fake::new("late", &[("POST", "429 Slow\r\nretry-after: 3252\r\n\r\n{}")]);
        has(&fake.with_yes(1, CLOUD).unwrap_err(), &["Nothing was sent", "limit", "162.6s"]);
        assert_eq!(fake.writes(), 1);
        // "Again at once", without end: the pause grew until this died. Now its time runs out, maybe in the middle of a try.
        let again = ("POST", "429 Slow\r\nretry-after: 0\r\n\r\n{}");
        Fake::new("at-once", &[again; 200]).with_yes(1, CLOUD).unwrap_err();
    }

    #[test]
    fn a_stop_ends_every_wait() {
        let fake = Fake::new("stop", &[("PATCH", "hang")]);
        assert!(fake.send(1, LIVE).unwrap().is_none());
        fake.yes(1);
        let began = Instant::now();
        std::thread::scope(|s| {
            s.spawn(|| {
                while fake.writes() == 0 {
                    sleep(Duration::from_millis(5));
                }
                // While job 1 sends, job 2 must wait for the place.
                let two = s.spawn(|| fake.send(2, LIVE));
                sleep(Duration::from_millis(100));
                assert!(!two.is_finished() && !fake.job(2).join("asks").exists());
                fs::write(fake.job(2).join("stop"), "").unwrap();
                has(
                    &two.join().unwrap().unwrap_err(),
                    &["Nothing was sent", "another job", "Stopped"],
                );
                fs::write(fake.job(1).join("stop"), "").unwrap();
            });
            has(&fake.send(1, LIVE).unwrap_err(), &["May be live", "now it is unknown", "Stopped"]);
        });
        assert!(began.elapsed() < Duration::from_secs(30), "half as long as the server hangs");
    }

    #[test]
    fn a_bad_key_says_where_it_belongs() {
        let refused = "401 No\r\n\r\n{\"errors\":[{\"message\":\"Invalid API Key\"}]}";
        let fake = Fake::new("key", &[("GET", refused), ("POST", refused)]);
        let place = fake.home.join("key");
        let place = place.to_str().unwrap();
        has(
            &fake.with_yes(1, LIVE).unwrap_err(),
            &["Nothing was sent", "Invalid API Key", "asset:read", place],
        );
        has(&fake.with_yes(2, CLOUD).unwrap_err(), &["Nothing was sent", "Invalid API Key", place]);
        for bad in ["", "a\"\nurl = \"http://x", "{\"key\":\"a\"}", "two words"] {
            fs::write(place, bad).unwrap();
            has(&fake.send(3, LIVE).unwrap_err(), &["Nothing was sent", "no Roblox key", place]);
        }
        fs::remove_file(place).unwrap();
        has(&fake.send(3, CLOUD).unwrap_err(), &["Nothing was sent", "no Roblox key", place]);
    }

    /// The server repeats the key in its refusal, and meanwhile this looks at the command line of every curl on the machine.
    #[test]
    fn the_key_never_gets_out() {
        let echo = "400 No\r\n\r\n{\"message\":\"RBX-secret/key+0123456789== is odd\"}";
        let fake = Fake::new("leak", &[("PATCH", "hang"), ("POST", echo)]);
        let error = fake.with_yes(2, CLOUD).unwrap_err();
        has(&error, &["(key) is odd"]);
        assert!(!error.contains(KEY));
        assert!(fake.send(1, LIVE).unwrap().is_none());
        fake.yes(1);
        std::thread::scope(|s| {
            let sending = s.spawn(|| fake.send(1, LIVE));
            while fake.count("PATCH") == 0 {
                sleep(Duration::from_millis(5));
            }
            let mut curls = 0;
            for process in fs::read_dir("/proc").into_iter().flatten().flatten() {
                let read = |f| fs::read(process.path().join(f)).unwrap_or_default();
                let line = String::from_utf8_lossy(&read("cmdline")).to_string();
                if line.starts_with("curl\0") {
                    curls += 1;
                    assert!(!(line + &String::from_utf8_lossy(&read("environ"))).contains(KEY));
                }
            }
            assert!(curls > 0 || !cfg!(target_os = "linux"));
            fs::write(fake.job(1).join("stop"), "").unwrap();
            assert!(!sending.join().unwrap().unwrap_err().contains(KEY));
        });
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
