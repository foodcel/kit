//! kit: jobs in Roblox Studio for many agents at once. What an agent sees of it is PAGE.md, and nothing else.
//!
//! The commands. `kit do` makes the jobs' folders, sees that a hub works (`hub.rs`), waits for the answers and prints them.
//! The one idea: a call may die at any moment. The jobs go on without it, and the same call sent again finds them.

#![allow(dead_code)] // until all parts are there

mod answer;
mod cloud;
mod folder;
mod hub;
mod job;
mod line;
mod link;
mod log;
mod save;
mod studio;
mod win;

use answer::{Answer, Shown, Verdict};
use folder::{Call, Folder, Home, Made, Write, copy_whole, now_ms};
use job::{Job, Kind};
use serde_json::Value;
use std::fs::{self, File};
use std::io::{IsTerminal, Read, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

/// Agents' shells give up after 60 s (F198): before that the call says WAIT.
const PATIENCE: Duration = Duration::from_secs(50);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match words[..] {
        ["do", ..] => ask(&args[1..]),
        ["wait", ..] => numbers(&args[1..]).and_then(|(home, jobs)| wait(&home, jobs, "")),
        ["stop", ..] => numbers(&args[1..]).and_then(|(home, jobs)| stop(&home, jobs)),
        ["list"] => Home::open().map(|home| (Verdict::Ok, list(&home), vec![])),
        ["hub", source] => {
            return Home::open()
                .and_then(|h| hub::run(h, Path::new(source)))
                .map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS);
        }
        [] | ["help" | "--help" | "-h"] => {
            Ok((Verdict::Ok, include_str!("../PAGE.md").into(), vec![]))
        }
        [other, ..] => Err(format!(
            "kit has no command {other:?}: do, wait, stop or list. `kit` alone prints the page"
        )),
    };
    let (verdict, text, read) =
        done.unwrap_or_else(|why| (Verdict::Bad, format!("1 BAD\n{why}\n"), vec![]));
    let mut out = std::io::stdout();
    if out
        .write_all(text.as_bytes())
        .and_then(|()| out.flush())
        .is_ok()
    {
        // Only now has somebody read it. Dies the call before this line, the same call again gets the same answer.
        read.iter()
            .for_each(|(home, job): &(Home, Folder)| home.read(job));
    }
    if verdict == Verdict::Ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// The verdict of the whole call, its text, and the jobs whose answers are in it.
type Done = Result<(Verdict, String, Vec<(Home, Folder)>), String>;

// ---- kit do

/// One job of a call before it has a folder: everything that can be wrong is found while there is none.
struct Plan {
    call: Call,
    /// What goes into its folder: from where, under which name.
    copies: Vec<(PathBuf, String)>,
}

fn ask(args: &[String]) -> Done {
    let home = Home::open()?;
    let (whats, text) = split(args)?;
    let jobs = job::read(&text)?;
    let mut plans = Vec::new();
    for (nth_place, what) in whats.iter().enumerate() {
        for (nth_job, job) in jobs.iter().enumerate() {
            // A job with a place of its own is one job, however many places the call names.
            if job.place.is_none() || nth_place == 0 {
                let what = job.place.as_ref().unwrap_or(what).clone();
                let call = Call {
                    what,
                    nth_place,
                    nth_job,
                    text: text.clone(),
                    ..caller()?
                };
                plans.push(plan(&home, call, job)?);
            }
        }
    }
    let (mut made, mut notes) = (Vec::new(), Vec::new());
    for p in plans {
        let fill = |dir: &Path| {
            p.copies
                .iter()
                .try_for_each(|(from, name)| copy_whole(from, &dir.join(name)))
        };
        made.push(match home.make(&p.call, fill)? {
            Made::New(job) => job,
            Made::Same { job, older } => {
                let ago = now_ms().saturating_sub(job.call()?.sent) / 1000;
                let more = if older {
                    ". The place has changed since: send it once more to run it on the new one"
                } else {
                    ""
                };
                notes.push(format!(
                    "j{} is your same call from {ago} s ago, nobody had read its answer{more}",
                    job.n
                ));
                job
            }
        });
    }
    wait(&home, made, &notes.join("\n"))
}

fn caller() -> Result<Call, String> {
    let chat = [
        "ROOM_THREAD_ID",
        "CLAUDE_CODE_SESSION_ID",
        "CODEX_THREAD_ID",
    ]
    .iter()
    .find_map(|k| std::env::var(k).ok());
    let cwd = std::env::current_dir().map_err(|e| format!("the folder this was called in: {e}"))?;
    Ok(Call {
        chat: chat.unwrap_or_default(),
        cwd,
        sent: now_ms(),
        ..Call::default()
    })
}

/// The places and the text. What is no place is the text: a file, or the text itself; none of it: standard input.
fn split(args: &[String]) -> Result<(Vec<String>, String), String> {
    let is_place = |a: &str| {
        let end = Path::new(a)
            .extension()
            .unwrap_or_default()
            .to_ascii_lowercase();
        a == "blank"
            || number(a).is_some()
            || !a.contains('\n')
                && (["rbxl", "rbxlx", "rbx"].iter().any(|e| end == *e) || Path::new(a).is_dir())
    };
    let (mut places, mut texts) = (Vec::new(), Vec::new());
    for a in args {
        if !is_place(a) {
            texts.push(a);
        } else if let Some((dir, mask)) = a
            .contains('*')
            .then(|| a.rsplit_once(['/', '\\']).unwrap_or((".", a)))
        {
            let before = places.len();
            places.extend(matching(dir, mask));
            if places.len() == before {
                return Err(format!("no file fits {a}"));
            }
        } else {
            places.push(a.clone());
        }
    }
    let text = match texts[..] {
        [] if std::io::stdin().is_terminal() => {
            return Err(
                "the job's text is missing: as a file, in the call, or through standard input"
                    .into(),
            );
        }
        [] => {
            let mut bytes = Vec::new();
            std::io::stdin()
                .read_to_end(&mut bytes)
                .map_err(|e| format!("standard input: {e}"))?;
            words(bytes)?
        }
        [one] if Path::new(one).is_file() => {
            words(fs::read(one).map_err(|e| format!("{one}: {e}"))?)?
        }
        [one] if one.contains("--@") || one.contains(char::is_whitespace) => one.clone(),
        [one] => {
            return Err(format!(
                "{one} is no place, no project folder and no file here"
            ));
        }
        [a, b, ..] => {
            return Err(format!(
                "two texts: {a:?} and {b:?}. Put the text into quotes or into a file"
            ));
        }
    };
    if places.is_empty() {
        return Err("which place? A .rbxl file, a project folder, blank, or a job's number".into());
    }
    Ok((places, text))
}

fn matching(dir: &str, mask: &str) -> Vec<String> {
    let (first, last) = mask.split_once('*').unwrap_or((mask, ""));
    let names = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| f.file_name().into_string().ok());
    let mut all: Vec<String> = names
        .filter(|n| n.len() >= mask.len() - 1 && n.starts_with(first) && n.ends_with(last))
        .map(|n| format!("{dir}/{n}"))
        .collect();
    all.sort();
    all
}

/// PowerShell writes UTF-16 and a mark in front (F200).
fn words(bytes: Vec<u8>) -> Result<String, String> {
    if let Some(rest) = bytes.strip_prefix(&[0xff, 0xfe]) {
        let wide: Vec<u16> = rest
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16(&wide)
            .map_err(|_| "the text is neither UTF-8 nor UTF-16".into());
    }
    let text = String::from_utf8(bytes).map_err(|_| "the text is neither UTF-8 nor UTF-16")?;
    Ok(text.trim_start_matches('\u{feff}').into())
}

/// `j812`
fn number(word: &str) -> Option<u32> {
    word.strip_prefix('j')?.parse().ok()
}

/// Everything about one job that can be wrong before Studio is asked.
fn plan(home: &Home, call: Call, job: &Job) -> Result<Plan, String> {
    let mut call = Call {
        title: job.title.clone(),
        ..call
    };
    let mut copies: Vec<(PathBuf, String)> = Vec::new();
    // What a `save` without a name goes to, and the copy of what must still lie there.
    let mut own: Option<(PathBuf, Option<PathBuf>)> = None;
    if let Some(n) = number(&call.what) {
        let old = home
            .job(n)
            .ok_or(format!("there is no j{n}: jobs stay three days"))?;
        let ended = old
            .answer()
            .ok_or(format!("j{n} has not ended yet: kit wait j{n}"))?;
        let was = old.call()?;
        copies.push((old.path(&was.copy), was.copy.clone()));
        // The file has to be as that job left it.
        own = was.place.clone().map(|p| {
            let saved = was
                .saves
                .iter()
                .find(|w| w.to == p)
                .filter(|_| ended.verdict == Verdict::Ok);
            let left = saved
                .and_then(|w| w.new.clone())
                .unwrap_or_else(|| was.copy.clone().into());
            (p, Some(old.dir.join(left)))
        });
        (call.after, call.copy, call.place) = (Some(n), was.copy, was.place);
    } else if call.what == "blank" || Path::new(&call.what).is_dir() {
        return Err(format!(
            "{}: projects and blank places are not built yet",
            call.what
        ));
    } else {
        let place = call.cwd.join(&call.what);
        let end = place
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        File::open(&place).map_err(|e| format!("{}: {e}", place.display()))?;
        call.copy = format!("place.{end}");
        copies.push((place.clone(), call.copy.clone()));
        own = Some((place.clone(), Some(call.copy.clone().into())));
        call.place = Some(place);
    }
    for part in &job.parts {
        let Kind::Save { to } = &part.kind else {
            continue;
        };
        let (to, old) = match (to, &own) {
            (None, Some(own)) => own.clone(),
            (None, None) => {
                return Err(format!(
                    "line {}: a project has no place file to save into: --@ save out.rbxl",
                    part.line
                ));
            }
            (Some(to), _) => {
                let to = call.cwd.join(to);
                match &own {
                    Some(own) if same_file(&own.0, &to) => own.clone(),
                    _ if to.exists() => {
                        let copy = format!("over{}", copies.len());
                        copies.push((to.clone(), copy.clone()));
                        (to, Some(copy.into()))
                    }
                    _ => (to, None),
                }
            }
        };
        let ends = |p: &Path| p.extension().unwrap_or_default().to_ascii_lowercase();
        if ends(&to) != ends(Path::new(&call.copy)) {
            return Err(format!(
                "line {}: this place is saved as {}, not as {}",
                part.line,
                ends(Path::new(&call.copy)).display(),
                to.display()
            ));
        }
        if !win::has_transactions(&to) {
            return Err(format!(
                "line {}: kit saves only onto NTFS drives, {} lies on another kind",
                part.line,
                to.display()
            ));
        }
        if !call.saves.iter().any(|w| same_file(&w.to, &to)) {
            call.saves.push(Write {
                to,
                old,
                new: Some(call.saved().into()),
            });
        }
    }
    Ok(Plan { call, copies })
}

/// `Town.rbxl`, `town.rbxl` and a way through another folder are one file (F159).
fn same_file(a: &Path, b: &Path) -> bool {
    let whole = |p: &Path| match (
        p.canonicalize(),
        p.parent().and_then(|d| d.canonicalize().ok()),
        p.file_name(),
    ) {
        (Ok(p), ..) => p,
        (_, Some(dir), Some(name)) => dir.join(name.to_ascii_lowercase()),
        _ => p.into(),
    };
    whole(a) == whole(b)
}

// ---- waiting

fn numbers(args: &[String]) -> Result<(Home, Vec<Folder>), String> {
    let home = Home::open()?;
    let find = |a: &String| {
        let n = number(a).ok_or(format!("{a:?} is no job: like j812"))?;
        home.job(n)
            .ok_or(format!("there is no j{n}: jobs stay three days"))
    };
    let jobs: Vec<Folder> = args.iter().map(find).collect::<Result<_, _>>()?;
    if jobs.is_empty() {
        Err("which job? Like j812; `kit list` names them".into())
    } else {
        Ok((home, jobs))
    }
}

fn wait(home: &Home, jobs: Vec<Folder>, note: &str) -> Done {
    let (start, mut look) = (Instant::now(), Instant::now());
    while start.elapsed() < PATIENCE && jobs.iter().any(|j| !j.has("answer.json")) {
        if Instant::now() >= look {
            wake(home)?;
            look = Instant::now() + Duration::from_secs(1); // it may end, or be ended, at any moment
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let now = fs::read(home.dir.join("now.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    let mut shown = Vec::new();
    for j in &jobs {
        let answer = j.answer().unwrap_or_else(|| {
            Answer::short(
                Verdict::Wait,
                format!("{}. kit wait j{} gives the rest", where_is(&now, j), j.n),
            )
        });
        shown.push(Shown {
            n: j.n,
            title: j.call()?.title,
            answer,
            file: j.path("answer.json"),
        });
    }
    let worst = shown
        .iter()
        .map(|s| s.answer.verdict)
        .find(|v| *v != Verdict::Ok)
        .unwrap_or(Verdict::Ok);
    let read = jobs
        .into_iter()
        .filter(|j| j.has("answer.json"))
        .map(|j| (home.clone(), j))
        .collect();
    Ok((worst, answer::text(&shown, note), read))
}

/// What the hub says about a job without an answer.
fn where_is(now: &Value, job: &Folder) -> String {
    let of = |list: &str| {
        now[list]
            .as_array()
            .into_iter()
            .flatten()
            .find(|x| x["job"] == job.n)
            .cloned()
    };
    let trouble = now["trouble"][0]["say"]
        .as_str()
        .map(|t| format!("; {t}"))
        .unwrap_or_default();
    match (of("studios"), of("waiting")) {
        (Some(s), _) => format!(
            "it plays since {} s",
            now_ms().saturating_sub(s["since"].as_u64().unwrap_or(0)) / 1000
        ),
        (_, Some(w)) => format!("it waits: {}{trouble}", w["why"].as_str().unwrap_or("")),
        _ => "it waits for the hub".into(),
    }
}

/// Starts a hub if none works. Only one call at a time looks, else sixty that wait would start sixty.
fn wake(home: &Home) -> Result<(), String> {
    let open = |name: &str| File::create(home.dir.join(name)).map_err(|e| format!("{name}: {e}"));
    let (looks, hub) = (open("start.lock")?, open("hub.lock")?);
    if looks.try_lock().is_err() || hub.try_lock().is_err() {
        return Ok(());
    }
    drop(hub);
    let source = std::env::current_exe().map_err(|e| format!("kit does not find itself: {e}"))?;
    // It runs from a copy, so that installing a new kit never meets a file in use.
    let m = fs::metadata(&source).map_err(|e| format!("{}: {e}", source.display()))?;
    let at = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .unwrap_or_default();
    let exe = home
        .dir
        .join(format!("kit-{}-{}.exe", at.as_millis(), m.len()));
    if !exe.exists() {
        let new = exe.with_extension("new");
        let copied = fs::copy(&source, &new).and_then(|_| fs::rename(&new, &exe));
        copied.map_err(|e| format!("{}: {e}", exe.display()))?;
    }
    let mut command = Command::new(&exe);
    command
        .arg("hub")
        .arg(&source)
        .env("KIT_HOME", &home.dir)
        .current_dir(&home.dir);
    win::start_alone(&mut command).map_err(|e| format!("the hub does not start: {e}"))?;
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end && open("hub.lock")?.try_lock().is_ok() {
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

// ---- the rest

fn stop(home: &Home, jobs: Vec<Folder>) -> Done {
    for j in &jobs {
        // The first answer stands: a job that saves in this very moment is not stopped, and says so.
        let ended = j
            .end(&Answer::short(Verdict::Fail, hub::STOPPED))
            .and_then(|first| if first { j.mark("stop") } else { Ok(()) });
        ended.map_err(|e| format!("{}: {e}", j.dir.display()))?;
        home.off_the_line(j.n);
    }
    wait(home, jobs, "")
}

fn list(home: &Home) -> String {
    let now: Value = fs::read(home.dir.join("now.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    let jobs = home.waiting();
    let mut out = format!("{} jobs without an answer\n", jobs.len());
    for j in jobs {
        let c = j.call().unwrap_or_default();
        out += &format!(
            "j{} {} ({}): {}\n",
            j.n,
            c.title,
            c.what,
            where_is(&now, &j)
        );
    }
    out
}
