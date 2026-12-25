//! Reads kit's folder. Everything here is plain Rust: no window, no Windows.
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const OTHER: &str = "Other";
const HOUR: i64 = 3_600_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Job {
    pub id: u64,
    pub title: String,
    pub chat: String,
    pub game: String,
    pub folder: String,
    pub does: String,
    pub at: usize,
    pub of: usize,
    /// So often the same error, and not passed since. 0: not stuck.
    pub again: usize,
    pub since: i64,
    pub gb: f64,
    pub steps: Vec<String>,
    /// The file, and when it was made if it is from the run before.
    pub picture: Option<(PathBuf, Option<i64>)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub running: Vec<Job>,
    pub waiting: Vec<(String, usize)>,
    pub finished: usize,
    pub failed: usize,
    pub load: Load,
    /// Local time minus world time, in ms.
    pub zone: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Load {
    pub total: f64,
    pub stay_free: f64,
    /// When, GB used, GB of the Studios: the mean of five minutes each.
    pub bins: Vec<(i64, f64, f64)>,
    pub used: f64,
    pub studios: f64,
}

/// Text that is missing or something else is "", a number 0.
fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}
fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], |a| a)
}

#[derive(Default)]
struct Run {
    picture: Option<(PathBuf, i64)>,
    why: String,
    n: usize,
    first: i64,
    last: i64,
}

/// Today's file: read once, then only its new end.
#[derive(Default)]
struct Day {
    file: PathBuf,
    read: u64,
    done: [usize; 24],
    failed: [usize; 24],
    runs: HashMap<String, Run>,
}

impl Day {
    fn more(&mut self, file: PathBuf, zone: i64) {
        let size = fs::metadata(&file).map_or(0, |m| m.len());
        if file != self.file || size < self.read {
            *self = Day { file, ..Default::default() };
        }
        let mut new = Vec::new();
        let Ok(mut f) = fs::File::open(&self.file) else { return };
        if f.seek(SeekFrom::Start(self.read)).is_err() || f.read_to_end(&mut new).is_err() {
            return;
        }
        // A line that is still being written stays for the next time.
        let whole = new.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        self.read += whole as u64;
        for line in new[..whole].split(|b| *b == b'\n') {
            if let Ok(v) = serde_json::from_slice(line) {
                self.add(&v, zone);
            }
        }
    }

    fn add(&mut self, l: &Value, zone: i64) {
        let (ended, verdict) = (num(&l["ended"]) as i64, text(&l["verdict"]));
        if ended <= 0 || (verdict != "OK" && verdict != "FAIL") {
            return;
        }
        let hour = ((ended + zone).div_euclid(HOUR) % 24) as usize;
        self.done[hour] += 1;
        let run = self.runs.entry(key(l)).or_default();
        if let Some(p) = l["picture"].as_str() {
            run.picture = Some((p.into(), ended));
        }
        if verdict == "OK" {
            run.n = 0;
            return;
        }
        self.failed[hour] += 1;
        // The same mistake again: numbers in it do not make it another one.
        let why =
            text(&l["why"]).lines().next().unwrap_or("").replace(|c: char| c.is_ascii_digit(), "");
        if run.n == 0 || run.why != why {
            (run.n, run.first, run.why) = (0, ended, why);
        }
        (run.n, run.last) = (run.n + 1, ended);
    }
}

fn key(call: &Value) -> String {
    format!("{}\n{}\n{}", text(&call["chat"]), text(&call["place"]), text(&call["title"]))
}

#[derive(Default)]
pub struct Reader {
    home: PathBuf,
    now: Value,
    chats: Value,
    chats_at: Option<(std::time::SystemTime, u64)>,
    /// `call.json` and the steps never change: each is read once.
    calls: HashMap<u64, (Value, Vec<String>)>,
    day: Day,
}

impl Reader {
    pub fn new(home: PathBuf) -> Self {
        Reader { home, ..Default::default() }
    }

    pub fn read(&mut self, now: i64, zone: i64) -> Data {
        match fs::read(self.home.join("now.json")) {
            // Half written: what was known stays.
            Ok(b) => self.now = serde_json::from_slice(&b).unwrap_or_else(|_| self.now.take()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => self.now = Value::Null,
            Err(_) => {}
        }
        let chats = self.home.join("example.json");
        let stamp = fs::metadata(&chats).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        if stamp != self.chats_at
            && let Ok(v) = serde_json::from_slice::<Value>(&fs::read(&chats).unwrap_or_default())
        {
            (self.chats, self.chats_at) = (v["chats"].clone(), stamp);
        }
        self.day.more(self.home.join("days").join(format!("{}.jsonl", date(now + zone))), zone);

        let said = self.now.clone();
        let mut running: Vec<Job> = list(&said["studios"])
            .iter()
            .filter(|s| num(&s["job"]) > 0.0 && s["state"] != "closes")
            .map(|s| self.job(s, now))
            .collect();
        running.sort_by_cached_key(|j| (j.game == OTHER, j.game.to_lowercase(), j.since, j.id));
        running.dedup_by_key(|j| j.id);
        let mut waiting: Vec<(String, usize)> = Vec::new();
        for w in list(&said["waiting"]) {
            let on = lacks(w["why"].as_str().unwrap_or(""));
            match waiting.iter_mut().find(|(o, _)| *o == on) {
                Some((_, n)) => *n += 1,
                None => waiting.push((on, 1)),
            }
        }
        let own = fs::read_to_string(self.home.join("load.json")).ok();
        let load = own.and_then(|t| load(&t)).or_else(|| load(include_str!("../load.json")));
        let hour = ((now + zone).div_euclid(HOUR) % 24) as usize;
        Data {
            running,
            waiting,
            finished: self.day.done[hour],
            failed: self.day.failed[hour],
            load: load.unwrap_or_default(),
            zone,
        }
    }

    fn job(&mut self, s: &Value, now: i64) -> Job {
        let id = num(&s["job"]) as u64;
        let dir = self.home.join("jobs").join(id.to_string());
        if !self.calls.contains_key(&id)
            && let Ok(call) = serde_json::from_slice::<Value>(
                &fs::read(dir.join("call.json")).unwrap_or_default(),
            )
            && let Ok(code) = fs::read(dir.join("job.luau"))
        {
            if self.calls.len() > 2000 {
                self.calls.clear();
            }
            let steps = steps(&String::from_utf8_lossy(&code), num(&call["nth_job"]) as usize);
            self.calls.insert(id, (call, steps));
        }
        let (call, steps) = self.calls.get(&id).cloned().unwrap_or_default();
        let chat = &self.chats[call["chat"].as_str().unwrap_or("")];
        let run = self.day.runs.get(&key(&call));
        let stuck = run.filter(|r| r.n >= 3 && r.last - r.first >= HOUR / 3 && now - r.last < HOUR);
        let or = |a: String, b: &str| if a.is_empty() { b.to_string() } else { a };
        let part =
            or(text(&s["part"]), if s["state"] == "starts" { "Studio starts" } else { "plays" });
        let (at, of, does) = step(&part);
        Job {
            id,
            title: or(text(&call["title"]), &format!("Job {id}")),
            chat: text(&chat["title"]),
            game: or(text(&chat["project"]), OTHER),
            folder: call["cwd"]
                .as_str()
                .unwrap_or("")
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or("")
                .to_string(),
            does,
            at,
            of,
            again: stuck.map_or(0, |r| r.n),
            since: Some(num(&s["since"]) as i64)
                .filter(|t| *t > 0)
                .unwrap_or(num(&call["sent"]) as i64),
            gb: num(&s["gb"]),
            steps,
            picture: own_picture(&dir).map(|p| (p, None)).or_else(|| {
                run?.picture.clone().filter(|p| p.0.exists()).map(|(p, t)| (p, Some(t)))
            }),
        }
    }
}

fn own_picture(dir: &Path) -> Option<PathBuf> {
    let files = fs::read_dir(dir).ok()?.flatten().map(|f| f.path());
    let is = |p: &PathBuf| {
        p.extension()
            .is_some_and(|e| ["png", "jpg", "jpeg"].iter().any(|x| e.eq_ignore_ascii_case(x)))
    };
    files.filter(is).max_by_key(|p| (fs::metadata(p).and_then(|m| m.modified()).ok(), p.clone()))
}

fn load(json: &str) -> Option<Load> {
    const BIN: i64 = 300_000;
    let v: Value = serde_json::from_str(json).ok()?;
    let points: Vec<_> = list(&v["points"])
        .iter()
        .map(|p| (num(&p[0]) as i64, num(&p[1]), num(&p[3])))
        .filter(|p| p.0 > 0)
        .collect();
    let last = *points.last()?;
    let mut bins: Vec<(i64, f64, f64, f64)> = Vec::new();
    for (t, used, studios) in points {
        let t = t - t % BIN;
        match bins.last_mut().filter(|b| b.0 == t) {
            Some(b) => (b.1, b.2, b.3) = (b.1 + used, b.2 + studios, b.3 + 1.0),
            None => bins.push((t, used, studios, 1.0)),
        }
    }
    let bins = bins.into_iter().map(|(t, u, s, n)| (t, u / n, (s / n).min(u / n))).collect();
    Some(Load {
        total: num(&v["total"]).max(1.0),
        stay_free: num(&v["stay_free"]),
        bins,
        used: last.1,
        studios: last.2.min(last.1),
    })
}

/// What the line waits for, out of kit's words.
fn lacks(why: &str) -> String {
    let needs = why.strip_prefix("needs ").unwrap_or("");
    let unit = needs.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.').trim_start();
    if unit.starts_with("GB") {
        "for memory".into()
    } else if unit.starts_with("more Studio") {
        "for a free Studio".into()
    } else if why.starts_with("the processor") {
        "for the processor".into()
    } else if why.starts_with("its Studio starts") {
        "for a Studio to start".into()
    } else if why.is_empty() {
        String::new()
    } else {
        format!("({why})")
    }
}

/// `3 of 5: click "Buy"`: where a job is, how many steps it has, what it does.
fn step(part: &str) -> (usize, usize, String) {
    let cut = || {
        let (n, what) = part.split_once(": ")?;
        let (at, of) = n.split_once(" of ")?;
        Some((at.parse().ok()?, of.parse().ok()?, say(what)))
    };
    cut()
        .filter(|s: &(usize, usize, String)| s.0 >= 1 && s.0 <= s.1)
        .unwrap_or_else(|| (0, 0, upper(part)))
}

/// The steps of the `nth` job of a text: its lines that begin with `--@`.
fn steps(code: &str, nth: usize) -> Vec<String> {
    let (mut all, mut named) = (vec![Vec::new()], false);
    for w in code
        .lines()
        .filter_map(|l| l.trim().strip_prefix("--@"))
        .map(str::trim)
        .filter(|w| !w.is_empty())
    {
        if ["job", "title", "name"].contains(&word(w)) {
            if named || !all[0].is_empty() {
                all.push(Vec::new());
            }
            named = true;
        } else {
            all.last_mut().unwrap().push(say(w));
        }
    }
    let nth = if nth < all.len() { nth } else { 0 };
    all.swap_remove(nth)
}

fn word(t: &str) -> &str {
    &t[..t.find(|c: char| !c.is_alphanumeric()).unwrap_or(t.len())]
}
fn upper(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// kit's words for a step, as a person says them (`SAY` in app/page.js).
fn say(t: &str) -> String {
    let (w, rest) = (word(t), t[word(t).len()..].trim());
    let bare = rest.trim_matches('"');
    let option = |name: &str| {
        rest.split_whitespace().find_map(|p| p.strip_prefix(name)).unwrap_or("1").to_string()
    };
    let until = |r: &str| {
        format!(
            "Waits until {}",
            r.split_whitespace().filter(|p| !p.starts_with("max=")).collect::<Vec<_>>().join(" ")
        )
    };
    // "5s" is read as "5 s".
    let apart = |s: &str| {
        s.find(|c: char| c.is_alphabetic())
            .filter(|i| *i > 0)
            .map_or(s.to_string(), |i| format!("{} {}", &s[..i], &s[i..]))
    };
    match w {
        "edit" | "change" | "build" => "Edits the place".into(),
        "until" | "waituntil" | "waitfor" => until(rest),
        "server" | "run" | "play" | "lua" | "luau" | "code" | "script" | "exec" | "eval"
        | "assert" | "check" | "expect" | "print" | "return" => {
            rest.strip_prefix("until ").map_or("Runs a check on the server".into(), until)
        }
        "client" | "local" | "localscript" => rest.split_once("until ").map_or_else(
            || format!("Runs a check as player {}", option("player=")),
            |(_, r)| until(r),
        ),
        "game" | "start" | "launch" => match option("players=").as_str() {
            "1" => "Starts the game".into(),
            n => format!("Starts the game with {n} players"),
        },
        "key" | "press" | "hold" | "keypress" | "keydown" | "move" | "walk" if !rest.is_empty() => {
            let mut p = rest.split_whitespace();
            let k = p.next().unwrap_or("");
            p.next()
                .filter(|t| t.starts_with(|c: char| c.is_ascii_digit()))
                .map_or(format!("Presses {k}"), |t| format!("Holds {k} for {}", apart(t)))
        }
        "type" | "input" | "text" if !rest.is_empty() => format!("Types “{bare}”"),
        "click" | "tap" | "button" if !rest.is_empty() => format!("Clicks “{bare}”"),
        "hover" | "mouse" if !rest.is_empty() => format!("Points at “{bare}”"),
        "wait" | "sleep" | "delay" | "pause" => format!("Waits {}", apart(rest)),
        "shot" | "screenshot" | "screen" | "picture" | "image" | "photo" | "capture"
        | "snapshot" | "look" => "Takes a picture".into(),
        "noerrors" | "errors" | "error" | "log" | "logs" | "console" | "output" => {
            "Looks for errors".into()
        }
        "save" | "store" | "write" => "Saves the place".into(),
        "keep" | "stay" => "Keeps the game open".into(),
        "diff" | "compare" => "Compares two places".into(),
        "tree" | "list" | "ls" | "outline" | "contents" | "explorer" | "dump" | "read"
        | "source" | "sources" | "scripts" | "hierarchy" => "Reads the place".into(),
        "pull" | "sync" => "Takes the edits home".into(),
        "publish" | "upload" | "deploy" => {
            if rest.contains("draft") { "Saves a draft on Roblox" } else { "Publishes" }.into()
        }
        "cloud" => "Runs in Roblox's cloud".into(),
        "studio" | "tool" | "mcp" if !rest.is_empty() => {
            format!("Uses {}", rest.split_whitespace().next().unwrap_or("").replace('_', " "))
        }
        _ => upper(t),
    }
}

/// Year-month-day of a local time in ms (days to a date: Howard Hinnant's `civil_from_days`).
pub fn date(local: i64) -> String {
    let z = local.div_euclid(24 * HOUR) + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2))
}

pub fn span(ms: i64) -> String {
    let s = (ms.max(0) + 500) / 1000;
    match s {
        0..60 => format!("{s} s"),
        60..3600 => format!("{} min", s / 60),
        _ => format!("{} h {:02} min", s / 3600, s % 3600 / 60),
    }
}
pub fn hour(local: i64) -> String {
    let h = local.div_euclid(HOUR) % 24;
    format!("{} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "am" } else { "pm" })
}
pub fn clock(local: i64) -> String {
    hour(local).replacen(' ', &format!(":{:02} ", local.div_euclid(60_000) % 60), 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kit-a-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("jobs/7")).unwrap();
        fs::create_dir_all(d.join("days")).unwrap();
        d
    }

    #[test]
    fn half_written_files_keep_what_was_known() {
        let h = home("half");
        let mut r = Reader::new(h.clone());
        assert_eq!(r.read(0, 0).running, []);
        fs::write(h.join("now.json"), r#"{"studios":[{"job":7,"part":"3 of 5: click \"Buy\"","since":5},{"job":8},{"state":"empty"},null,4]}"#).unwrap();
        fs::write(h.join("jobs/7/call.json"), r#"{"title":"Cars"#).unwrap();
        let d = r.read(0, 0);
        assert_eq!(
            d.running
                .iter()
                .map(|j| (j.title.as_str(), j.at, j.of, j.does.as_str()))
                .collect::<Vec<_>>(),
            [("Job 8", 0, 0, "Plays"), ("Job 7", 3, 5, "Clicks “Buy”")]
        );
        fs::write(h.join("now.json"), r#"{"studios":[{"jo"#).unwrap();
        fs::write(
            h.join("jobs/7/call.json"),
            r#"{"title":"Cars stop","chat":"c","cwd":"C:\\p\\City"}"#,
        )
        .unwrap();
        fs::write(
            h.join("jobs/7/job.luau"),
            "--@ job Cars\n--@ game players=2\nx()\n --@ key W 5s\n",
        )
        .unwrap();
        fs::write(h.join("example.json"), r#"{"chats":{"c":{"title":"Lights","project":"City"}}}"#)
            .unwrap();
        let d = r.read(0, 0);
        assert_eq!(d.running.len(), 2);
        let j = &d.running[0];
        assert_eq!(
            (&*j.title, &*j.chat, &*j.game, &*j.folder),
            ("Cars stop", "Lights", "City", "City")
        );
        assert_eq!(j.steps, ["Starts the game with 2 players", "Holds W for 5 s"]);
        fs::write(h.join("example.json"), r#"{"chats":{"c"#).unwrap();
        assert_eq!(r.read(0, 0).running[0].game, "City");
        fs::remove_dir_all(h).unwrap();
    }

    #[test]
    fn a_day_counts_whole_lines_of_this_hour() {
        let h = home("day");
        let (file, now) = (h.join("days/2026-12-25.jsonl"), 1_798_200_000_000 + 40 * 60_000);
        assert_eq!(date(now), "2026-12-25");
        let line = |min: i64, verdict: &str| {
            format!(
                "{{\"job\":1,\"title\":\"t\",\"chat\":\"c\",\"ended\":{},\"verdict\":\"{verdict}\",\"why\":\"got {min}\"}}\n",
                1_798_200_000_000 + min * 60_000
            )
        };
        fs::write(
            &file,
            line(-5, "OK")
                + &line(1, "FAIL")
                + "rubbish\n{}\n"
                + &line(12, "FAIL")
                + &line(30, "FAIL")[..40],
        )
        .unwrap();
        fs::write(h.join("now.json"), r#"{"studios":[{"job":7}]}"#).unwrap();
        fs::write(h.join("jobs/7/call.json"), r#"{"title":"t","chat":"c"}"#).unwrap();
        fs::write(h.join("jobs/7/job.luau"), "").unwrap();
        let mut r = Reader::new(h.clone());
        let d = r.read(now, 0);
        assert_eq!((d.finished, d.failed, d.running[0].again), (2, 2, 0));
        fs::write(
            &file,
            line(-5, "OK")
                + &line(1, "FAIL")
                + "rubbish\n{}\n"
                + &line(12, "FAIL")
                + &line(30, "FAIL"),
        )
        .unwrap();
        let d = r.read(now, 0);
        assert_eq!((d.finished, d.failed, d.running[0].again), (3, 3, 3));
        fs::remove_dir_all(h).unwrap();
    }

    #[test]
    fn words() {
        assert_eq!(
            lacks("needs 1 more Studio, 0 to give: Studio lets this PC open 12 at most"),
            "for a free Studio"
        );
        assert_eq!(lacks("needs 1.3 GB of memory, 0.4 to give"), "for memory");
        assert_eq!(say("client player=2 until x.Value max=3s"), "Waits until x.Value");
        assert_eq!(say("wait 5s"), "Waits 5 s");
        assert_eq!(say(""), "");
        assert_eq!(step("9 of 5: game").1, 0);
        assert_eq!(
            (span(59_400), span(60_000), span(3_720_000)),
            ("59 s".into(), "1 min".into(), "1 h 02 min".into())
        );
        assert_eq!((clock(0), clock(13 * HOUR + 300_000)), ("12:00 am".into(), "1:05 pm".into()));
        assert_eq!(steps("--@ job a\n--@ game\n--@ job b\n--@ shot x\n", 1), ["Takes a picture"]);
    }
}
