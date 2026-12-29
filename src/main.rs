//! kit: jobs in Roblox Studio for many agents at once. What an agent sees of it is PAGE.md, and nothing else.
//!
//! The commands. `kit do` makes the jobs' folders, sees that a hub works (`hub.rs`), waits for the answers and prints them.
//! The one idea: a call may die at any moment. The jobs go on without it, and the same call sent again finds them.

mod answer;
mod cloud;
mod finish;
mod folder;
mod hub;
mod job;
mod line;
mod link;
mod log;
mod place;
mod play;
mod pull;
mod save;
mod shot;
mod studio;
mod surfaces;
mod tree;
mod win;
mod window;

use answer::{Answer, Shown, Verdict};
use folder::{Call, Folder, Home, Made, Write, alike, at, now_ms};
use job::{Job, Kind};
use serde_json::{Value, json};
use std::fs::{self, File};
use std::io::{IsTerminal, Read, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Agents' shells give up after 60 s (F198): before that the call says WAIT.
const PATIENCE: Duration = Duration::from_secs(50);

const PAGE: &str = include_str!("../PAGE.md");

/// What the agents do, live: a program of its own, https://github.com/foodcel/kit-rbx-interface. Beside kit.exe or on the PATH.
fn window(args: &[String]) -> ExitCode {
    match std::process::Command::new("kit-window").args(args).status() {
        Ok(done) if done.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!(
                "kit's window is not installed ({e}). It is a program of its own, and no job needs it: https://github.com/foodcel/kit-rbx-interface"
            );
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    if words.first() == Some(&"window") || words.is_empty() && win::by_icon() {
        return window(args.get(1..).unwrap_or_default());
    }
    let done = match words[..] {
        ["do", ..] => ask(&args[1..]),
        ["wait", ..] => numbers(&args[1..]).and_then(|(home, jobs)| wait(&home, jobs, vec![], "")),
        ["stop", ..] => numbers(&args[1..]).and_then(|(home, jobs)| stop(&home, jobs)),
        ["list"] => Home::open().map(|home| (Verdict::Ok, list(&home), vec![])),
        ["_file", op, ref paths @ ..] => {
            let paths: Vec<_> = paths.iter().map(Path::new).collect();
            Ok((Verdict::Ok, child(op, &paths).to_string(), vec![]))
        }
        ["hub", source] => Home::open()
            .and_then(|home| hub::run(home, Path::new(source)))
            .map(|()| (Verdict::Ok, String::new(), vec![])),
        [] => page(),
        ["help" | "--help" | "-h"] => Ok((Verdict::Ok, PAGE.into(), vec![])),
        // Pages and habits of the tool before this one live on: `kit '{"action":"open",...}'`, `kit --steps`.
        [other, ..] => Err(format!(
            "kit knows no {:?}. It is a new tool: one command does everything, like  kit do Town.rbxl job.luau  Run `kit` alone and read its page first",
            other.chars().take(30).collect::<String>()
        )),
    };
    let (verdict, text, read) =
        done.unwrap_or_else(|why| (Verdict::Bad, format!("1 BAD\n{why}\n"), vec![]));
    let mut out = std::io::stdout();
    if out.write_all(text.as_bytes()).and_then(|()| out.flush()).is_ok() {
        // Only now has somebody read it. Dies the call before this line, the same call again gets the same answer.
        read.iter().for_each(|(home, job): &(Home, Folder)| home.read(job));
    }
    if verdict == Verdict::Ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The page, and behind it what is in the one place file here: that was the next call of every agent.
/// A project folder is never built here: building and dumping its scripts can cost seconds and hundreds of MB.
fn page() -> Done {
    let paused = Home::open().is_ok_and(|h| h.dir.join("pause").exists());
    page_in(".", paused, |place| ask(&[place.into(), "--@ tree".into()]).ok())
}

fn page_in(
    dir: &str,
    paused: bool,
    run: impl FnOnce(&str) -> Option<(Verdict, String, Vec<(Home, Folder)>)>,
) -> Done {
    if Path::new(dir).join("default.project.json").is_file() {
        let hint =
            "\nIn this folder lies a project: run  kit do . '--@ tree'  to build and read it\n";
        return Ok((Verdict::Ok, format!("{PAGE}{hint}"), vec![]));
    }
    let tree = here(dir).filter(|_| !paused).and_then(|place| {
        let (_, tree, read) = run(&place)?;
        Some((format!("{PAGE}\nIn your folder, kit do {place} '--@ tree'\n{tree}"), read))
    });
    let (text, read) = tree.unwrap_or((PAGE.into(), vec![]));
    Ok((Verdict::Ok, text, read))
}

/// The one place file of this folder, if there is no project and only one place.
fn here(dir: &str) -> Option<String> {
    if Path::new(dir).join("default.project.json").is_file() {
        return None;
    }
    let all = [matching(dir, "*.rbxl"), matching(dir, "*.rbxlx")].concat();
    if let [one] = &all[..] { Some(one.trim_start_matches("./").into()) } else { None }
}

/// A child of our own that reads a place file: it may die of a broken one, we do not (place.rs). `build` and `pull` are for `tests/files.rs`.
fn child(op: &str, paths: &[&Path]) -> Value {
    let done = match (op, paths) {
        ("build", [project, out]) => {
            Home::open().and_then(|h| pull::build(&h, project, out)).map(|notes| json!(notes))
        }
        ("pull", [project, place, dir]) => {
            Home::open().and_then(|h| pull::pull(&h, project, place, dir)).map(|p| {
                let writes: Vec<_> = p.writes.iter().map(|w| json!([w.to, w.old, w.new])).collect();
                json!({"writes": writes, "emptied": p.emptied, "left": p.left, "notes": p.notes})
            })
        }
        _ => place::answer(op, paths),
    };
    done.map_or_else(|e| json!({"error": e}), |ok| json!({"ok": ok}))
}

/// The verdict of the whole call, its text, and the jobs whose answers are in it.
type Done = Result<(Verdict, String, Vec<(Home, Folder)>), String>;

// ---- kit do

/// One job of a call before it has a folder: everything that can be wrong is found while there is none.
struct Plan {
    call: Call,
    /// What goes into its folder: from where, under which name.
    copies: Vec<(PathBuf, String)>,
    note: Option<String>,
}

fn ask(args: &[String]) -> Done {
    let home = Home::open()?;
    let (whats, text) = split(args)?;
    let (mut plans, mut pictures) = (vec![], vec![]);
    for (nth_place, what) in whats.iter().enumerate() {
        // `kit do j812`: its text is read as the rest of j812's.
        let (after, text) = (number(what), text.clone());
        let call = Call { what: what.clone(), text, nth_place, after, ..caller()? };
        let before = hub::levels(&home, &call)?.concat();
        for (nth_job, job) in job::read_on(&before, &call.text)?.iter().enumerate() {
            for part in &job.parts {
                let Kind::Shot { to: Some(to), .. } = &part.kind else { continue };
                let name = std::path::absolute(to).unwrap_or(to.clone()); // `./a.png` is `a.png`
                let name = name.to_string_lossy().to_lowercase();
                if pictures.contains(&name) {
                    let (line, to) = (part.line, to.display());
                    return Err(format!(
                        "line {line}: two pictures of this call would be {to}, and one would be lost. Right: a name for each, and for several places a call for each"
                    ));
                }
                pictures.push(name);
            }
            let mut plan = plan(&home, Call { nth_job, ..call.clone() }, job)?;
            if whats.len() > 1 {
                // Which place does this block of the answer speak of?
                plan.call.title = format!("{what}: {}", plan.call.title);
            }
            plans.push(plan);
        }
    }
    // Nobody ever writes into a copy, so jobs share the one of their place: a project of 346 MB is not copied eight times.
    // First every copy, then every promise: a place that can not be read is BAD, and nothing of the call is in the line.
    let jobs = plans.len();
    let (mut ready, mut laid, mut made, mut notes) = (vec![], vec![], vec![], vec![]);
    let lay_all = || {
        for p in plans {
            notes.extend(p.note);
            let job = home.new_folder()?;
            ready.push((Call { jobs, ..p.call }, job.clone()));
            for (from, name) in p.copies {
                let to = job.path(&name);
                if !laid.iter().any(|(f, copy)| *f == from && fs::hard_link(copy, &to).is_ok()) {
                    notes.extend(lay(&home, &from, &to)?);
                    laid.push((from, to));
                }
            }
        }
        Ok(())
    };
    if let Err(why) = lay_all() {
        ready.iter().for_each(|(_, job)| _ = fs::remove_dir_all(&job.dir));
        return Err(why);
    }
    // From the first promise on the call has begun: a job that can not be promised gets a block of its own, the others go on.
    let mut lost = vec![];
    for (call, job) in ready {
        match home.make(&call, &job) {
            Ok(Made::New(job)) => made.push(job),
            Ok(Made::Same { job, older }) => {
                let ago = now_ms().saturating_sub(job.call().map_or(0, |c| c.sent)) / 1000;
                let mut say = format!("j{} is your same call from {ago} s ago", job.n);
                say += ", nobody had read its answer when this one began";
                if older {
                    say +=
                        ". The place has changed since: send it once more to run it on the new one";
                }
                notes.push(say);
                made.push(job);
            }
            Err(why) => {
                let answer = Answer::short(Verdict::Bad, format!("this one never began: {why}"));
                lost.push(Shown { n: job.n, title: call.title, answer, file: job.dir });
            }
        }
    }
    wait(&home, made, lost, &notes.join("\n"))
}

/// One copy into a job's folder, and what is to be said about it.
fn lay(home: &Home, from: &Path, to: &Path) -> Result<Vec<String>, String> {
    if from == "blank" {
        let done = fs::write(to, include_bytes!("blank.rbxl"));
        return done.map(|()| vec![]).map_err(at(to));
    }
    if pull::file_of(from).is_some() {
        return pull::build(home, from, to);
    }
    home.copy(from, to).map(|()| vec![])
}

fn caller() -> Result<Call, String> {
    let chats = ["ROOM_THREAD_ID", "CLAUDE_CODE_SESSION_ID", "CODEX_THREAD_ID"];
    let chat = chats.iter().find_map(|k| std::env::var(k).ok());
    let cwd = std::env::current_dir().map_err(|e| format!("the folder this was called in: {e}"))?;
    // The moment the agent asked, not the one when we have read the text and the place.
    let born = win::born(std::process::id()).and_then(|at| at.duration_since(UNIX_EPOCH).ok());
    let sent = born.map_or(now_ms(), |at| at.as_millis() as u64);
    Ok(Call { chat: chat.unwrap_or_default(), cwd, sent, ..Call::default() })
}

/// The places and the text. What is no place is the text: a file, or the text itself; none of it: standard input.
fn split(args: &[String]) -> Result<(Vec<String>, String), String> {
    let is_place = |a: &str| {
        let text = a.contains('\n') || a.trim_start().starts_with("--"); // `--@ save out.rbxl` ends like a place, too
        let ends = ["rbxl", "rbxlx", "rbx"].contains(&&*ending(a.as_ref()));
        a == "blank"
            || number(a).is_some()
            || !text && (ends || pull::file_of(a.as_ref()).is_some())
    };
    let (mut places, mut texts) = (Vec::new(), Vec::new());
    for a in args {
        if !is_place(a) {
            texts.push(a);
        } else if let Some((dir, mask)) =
            a.contains('*').then(|| a.rsplit_once(['/', '\\']).unwrap_or((".", a)))
        {
            let fit = matching(dir, mask);
            if fit.is_empty() {
                return Err(format!("no file fits {a}"));
            }
            places.extend(fit);
        } else {
            places.push(a.clone());
        }
    }
    let text = match texts[..] {
        [] if std::io::stdin().is_terminal() => {
            return Err(
                "the job's text is missing: a file, the call itself or standard input".into()
            );
        }
        [] => {
            // Some shells leave it open and never write: a call must not hang there for ever.
            let (send, come) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut bytes = Vec::new();
                send.send(std::io::stdin().read_to_end(&mut bytes).map(|_| bytes))
            });
            let bytes = come
                .recv_timeout(Duration::from_secs(10))
                .map_err(|_| "no text came through standard input within 10 s")?;
            words(bytes.map_err(|e| format!("standard input: {e}"))?)?
        }
        [one] if Path::new(one).is_file() => {
            words(fs::read(one).map_err(|e| format!("{one}: {e}"))?)?
        }
        [one] if one.contains("--@") || one.contains(char::is_whitespace) => one.clone(),
        [one] => return Err(format!("{one} is no place, no project folder and no file here")),
        [a, b, ..] => {
            let right = "Put the text into quotes or into a file";
            return Err(format!("two texts: {a:?} and {b:?}. {right}"));
        }
    };
    if places.is_empty() {
        return Err("which place? A .rbxl file, a project folder, blank, or a job's number".into());
    }
    Ok((places, text))
}

/// Case does not count in names on Windows.
fn matching(dir: &str, mask: &str) -> Vec<String> {
    let mask = mask.to_lowercase();
    let (first, last) = mask.split_once('*').unwrap_or((&mask, ""));
    let names = fs::read_dir(dir).into_iter().flatten().flatten();
    let names = names.filter_map(|f| f.file_name().into_string().ok());
    let fits =
        |n: &String| n.to_lowercase().strip_prefix(first).is_some_and(|rest| rest.ends_with(last));
    let mut all: Vec<_> = names.filter(fits).map(|n| format!("{dir}/{n}")).collect();
    all.sort();
    all
}

/// PowerShell writes UTF-16 and a mark in front (F200).
fn words(bytes: Vec<u8>) -> Result<String, String> {
    let text = match bytes.strip_prefix(&[0xff, 0xfe]) {
        Some(wide) => String::from_utf16le(wide).ok(),
        None => String::from_utf8(bytes).ok(),
    };
    let text = text.ok_or("the text is neither UTF-8 nor UTF-16")?;
    Ok(text.trim_start_matches('\u{feff}').into())
}

/// `j812`
fn number(word: &str) -> Option<u32> {
    word.strip_prefix('j')?.parse().ok()
}

fn job_of(home: &Home, n: u32) -> Result<Folder, String> {
    home.job(n).ok_or(format!("there is no j{n}: jobs stay three days"))
}

fn ending(file: &Path) -> String {
    file.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase()
}

/// Everything about one job that can be wrong before Studio is asked.
fn plan(home: &Home, call: Call, job: &Job) -> Result<Plan, String> {
    let mut call = Call { title: job.title.clone(), ..call };
    let (mut copies, mut note) = (vec![], None);
    // What a `save` without a name goes to, and the copy of what must still lie there.
    let mut own: Option<(PathBuf, PathBuf)> = None;
    if let Some(n) = call.after {
        let old = job_of(home, n)?; // it has ended: `levels` has looked
        let was = old.call()?;
        let copy = old.path(&was.copy);
        // The file has to be as that job left it, or the last one before it that saved there.
        let chain = chain(home, &old);
        let first = chain.last().map_or(&was.what, |(_, c)| &c.what);
        if !copy.exists() {
            let right = if first.is_empty() {
                "name the place again".into()
            } else {
                format!("kit do {first} ...")
            };
            return Err(format!("j{n}'s place is gone (kept for an hour). Right: {right}"));
        }
        own = was.place.clone().map(|place| {
            let saved = |(job, c): &(Folder, Call)| {
                let new = c.saves.iter().find(|w| w.to == place)?.new.as_ref()?;
                let ok = job.answer().is_some_and(|a| a.verdict == Verdict::Ok);
                Some(job.path(new.to_str()?)).filter(|f| ok && f.exists())
            };
            let left = chain.iter().find_map(saved).unwrap_or(copy.clone());
            (place, left)
        });
        if has_changed(&chain, &copy, own.as_ref()) {
            note = Some(format!(
                "{first} has changed since j{n}: this went on with j{n}'s copy. For the new one send a new job"
            ));
        }
        copies.push((copy, was.copy.clone()));
        (call.copy, call.place) = (was.copy, was.place);
    } else {
        let blank = call.what == "blank";
        let place = if blank { "blank".into() } else { call.cwd.join(&call.what) };
        call.copy = "place.rbxl".into();
        if !blank && pull::file_of(&place).is_none() {
            File::open(&place).map_err(at(&place))?;
            call.copy = format!("place.{}", ending(&place));
            own = Some((place.clone(), call.copy.clone().into()));
            call.place = Some(place.clone());
        }
        copies.push((place, call.copy.clone()));
    }
    for part in &job.parts {
        let Kind::Save { to } = &part.kind else { continue };
        let wrong = |why: String| Err(format!("line {}: {why}", part.line));
        let to = to.as_ref().map(|to| call.cwd.join(to));
        let own = own.as_ref().filter(|own| to.as_ref().is_none_or(|to| same_file(&own.0, to)));
        let (to, old) = match (own, to) {
            (Some((place, copy)), _) => (place.clone(), Some(copy.clone())),
            (_, None) => {
                return wrong(format!("{} is no place file. Right: --@ save out.rbxl", call.what));
            }
            (_, Some(to)) if to.exists() => {
                let copy = format!("over{}", copies.len());
                copies.push((to.clone(), copy.clone()));
                (to, Some(copy.into()))
            }
            (_, Some(to)) => (to, None),
        };
        let (file, end) = (to.display(), ending(call.copy.as_ref()));
        if ending(&to) != end {
            return wrong(format!("this place is saved as {end}, not as {file}"));
        }
        if save::read_only(&to) {
            return wrong(format!("{file} is read-only"));
        }
        // One file there can be the untouched copy of many jobs, and of the next build of a project.
        if to.ancestors().any(|d| same_file(d, &home.dir)) {
            return wrong(format!("{file} lies in kit's own folder"));
        }
        if !win::has_transactions(&to) {
            return wrong(format!("{file} lies on a drive without NTFS, where a save is not safe"));
        }
        if !call.saves.iter().any(|w| same_file(&w.to, &to)) {
            call.saves.push(Write { to, old, new: Some(call.saved().into()) });
        }
    }
    Ok(Plan { call, copies, note })
}

/// This job and those it goes on with, the last one first.
fn chain(home: &Home, job: &Folder) -> Vec<(Folder, Call)> {
    let of = |job: Folder| job.call().ok().map(|c| (job, c));
    std::iter::successors(of(job.clone()), |(_, c)| of(home.job(c.after?)?)).collect()
}

/// Is the file or the project another one now than the jobs of this chain saw or left behind? They go on with the old one.
fn has_changed(chain: &[(Folder, Call)], copy: &Path, own: Option<&(PathBuf, PathBuf)>) -> bool {
    let Some((_, first)) = chain.last() else { return false };
    let since = |at: SystemTime| at > UNIX_EPOCH + Duration::from_millis(first.sent);
    if let Some((place, left)) = own {
        let like = |f: &Path| alike(place, f).unwrap_or(true);
        return win::changed(place).is_ok_and(since) && !like(left) && !like(copy);
    }
    let project = first.cwd.join(&first.what);
    // What the chain itself has pulled into the project lies there since the answer of that job.
    let pulled = |(job, _): &(Folder, Call)| win::changed(&job.path("answer.json")).ok();
    let ours = chain.iter().filter(|(_, c)| c.text.contains("--@ pull")).find_map(pulled);
    let since = |at| since(at) && ours.is_none_or(|ours| at > ours + Duration::from_secs(1));
    pull::file_of(&project).is_some() && pull::newest(&project).is_ok_and(since)
}

/// `Town.rbxl`, `town.rbxl` and a way through another folder are one file (F159).
fn same_file(a: &Path, b: &Path) -> bool {
    let whole = |p: &Path| {
        let in_dir =
            || Some(p.parent()?.canonicalize().ok()?.join(p.file_name()?.to_ascii_lowercase()));
        p.canonicalize().ok().or_else(in_dir).unwrap_or(p.into())
    };
    whole(a) == whole(b)
}

// ---- waiting

fn numbers(args: &[String]) -> Result<(Home, Vec<Folder>), String> {
    let home = Home::open()?;
    let find = |a: &String| job_of(&home, number(a).ok_or(format!("{a:?} is no job: like j812"))?);
    let jobs: Vec<Folder> = args.iter().map(find).collect::<Result<_, _>>()?;
    if jobs.is_empty() {
        return Err("which job? Like j812; `kit list` names them".into());
    }
    Ok((home, jobs))
}

fn wait(home: &Home, jobs: Vec<Folder>, mut shown: Vec<Shown>, note: &str) -> Done {
    let (start, mut look, mut trouble) = (Instant::now(), Instant::now(), String::new());
    let mut open = jobs.clone();
    // The hub takes a job off the line right behind its answer. A question to the owner leaves no mark there: the look of each second finds it.
    let mut line = win::Watch::new(&home.dir.join("line"));
    loop {
        // What only waits for the owner's yes may take hours.
        open.retain(|j| !j.has("answer.json") && !finish::asks(&j.dir));
        if open.is_empty() || start.elapsed() > PATIENCE {
            break;
        }
        if Instant::now() >= look {
            // It may end, or be ended, at any moment. Does it not start, the job is in the line all the same.
            let line =
                open.iter().try_for_each(|j| home.on_the_line(j)).map_err(|e| format!("line: {e}"));
            let trouble_now = line.and_then(|()| wake(home, None)).err();
            trouble = trouble_now.map_or(String::new(), |e| format!("; {e}"));
            look = Instant::now() + Duration::from_secs(1);
        }
        let pause = match start.elapsed().as_secs() {
            0..2 => 5,
            _ if open.len() < 20 => 10,
            _ => 25,
        };
        std::thread::sleep(Duration::from_millis(pause));
        line.wait(None, look.saturating_duration_since(Instant::now()));
    }
    let now = now(home);
    let mut read = vec![];
    for j in jobs {
        // Read is only what is printed here: an answer that comes a moment later is still nobody's.
        let answer = j.answer();
        if answer.is_some() {
            read.push((home.clone(), j.clone()));
        }
        let answer = answer.unwrap_or_else(|| {
            let why = format!("{}{trouble}. kit wait j{} gives the rest", where_is(&now, &j), j.n);
            Answer::short(Verdict::Wait, why)
        });
        let title = j.call().map_or(String::new(), |c| c.title);
        shown.push(Shown { n: j.n, title, answer, file: j.path("answer.json") });
    }
    let worst = shown.iter().map(|s| s.answer.verdict).find(|v| *v != Verdict::Ok);
    Ok((worst.unwrap_or_default(), answer::text(&shown, note), read))
}

/// What the hub says about itself.
fn now(home: &Home) -> Value {
    let bytes = fs::read(home.dir.join("now.json")).unwrap_or_default();
    serde_json::from_slice(&bytes).unwrap_or_default()
}

/// What it says about a job without an answer.
fn where_is(now: &Value, job: &Folder) -> String {
    if finish::asks(&job.dir) {
        return "it waits for the owner's yes on his board".into();
    }
    let of = |list: &str| now[list].as_array()?.iter().find(|x| x["job"] == job.n);
    let trouble = now["trouble"][0]["say"].as_str().map(|t| format!("; {t}")).unwrap_or_default();
    match (of("studios"), of("waiting")) {
        (Some(s), _) => {
            let since = now_ms().saturating_sub(s["since"].as_u64().unwrap_or(0));
            format!("it plays since {} s", since / 1000)
        }
        (_, Some(w)) => format!("it waits: {}{trouble}", w["why"].as_str().unwrap_or("")),
        _ => "it waits for the hub".into(),
    }
}

/// Starts a hub if none works, of this kit or of `source`, a newer one. Only one call at a time looks, else sixty that wait would start sixty.
fn wake(home: &Home, source: Option<&Path>) -> Result<(), String> {
    let open =
        |name: &str| win::lock_file(&home.dir.join(name)).map_err(|e| format!("{name}: {e}"));
    let (looks, hub) = (open("start.lock")?, open("hub.lock")?);
    if looks.try_lock().is_err() || hub.try_lock().is_err() {
        return Ok(());
    }
    drop(hub);
    let me = std::env::current_exe().map_err(|e| format!("kit does not find itself: {e}"))?;
    let source = source.unwrap_or(&me);
    // It runs from a copy, so that installing a new kit never meets a file in use.
    let m = fs::metadata(source).map_err(at(source))?;
    let made = m.modified().unwrap_or(UNIX_EPOCH);
    let made = made.duration_since(UNIX_EPOCH).unwrap_or_default();
    let exe = home.dir.join(format!("kit-{}-{}.exe", made.as_millis(), m.len()));
    // A crash of the PC may have emptied it (F348)
    if !alike(source, &exe).unwrap_or(false) {
        let new = exe.with_extension("new");
        let copied = fs::copy(source, &new).and_then(|_| fs::rename(&new, &exe));
        copied.map_err(at(&exe))?;
    }
    unsafe { std::env::set_var("KIT_HOME", &home.dir) }; // Windows allows it at any time; the hub gets it from us
    win::start_alone(&exe, &["hub", &source.display().to_string()], &home.dir)
        .map_err(|e| format!("the hub does not start: {e}"))?;
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end && open("hub.lock")?.try_lock().is_ok() {
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

// ---- the rest

fn stop(home: &Home, jobs: Vec<Folder>) -> Done {
    for j in &jobs {
        // The mark first, then the look at what may have gone out: a job that is about to send looks for the mark after it has made its own.
        // The first answer stands: a job that saves in this very moment is not stopped, and says so.
        if !j.has("answer.json") {
            j.mark("stop", "").map_err(at(&j.dir))?;
            let why =
                j.once().map_or(hub::STOPPED.into(), |once| format!("{}. {once}", hub::STOPPED));
            match j.end(&Answer::short(Verdict::Fail, why)) {
                Err(e) if win::is_held(&e) => continue, // it saves, and that takes long: its own answer comes
                other => other.map_err(at(&j.dir))?,
            };
        }
        home.off_the_line(j.n);
    }
    wait(home, jobs, vec![], "")
}

fn list(home: &Home) -> String {
    let (now, jobs) = (now(home), home.waiting());
    let mut out = format!("{} jobs without an answer\n", jobs.len());
    for j in jobs {
        let c = j.call().unwrap_or_default();
        out += &format!("j{} {} ({}): {}\n", j.n, c.title, c.what, where_is(&now, &j));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDIT: &str = "--@ edit\nreturn 1";

    /// Red when a call looks for its answer all the time while the job runs, when it sees the answer only with the look of the next second (it watches
    /// another folder than `line/`), or when it does not find a question to the owner.
    #[test]
    fn a_call_sleeps_until_its_job_leaves_the_line() {
        let t = Try::new("sleeps");
        let hub = win::lock_file(&t.0.dir.join("hub.lock")).unwrap();
        hub.lock().unwrap(); // so that it starts none
        let jobs = [1, 2].map(|_| t.0.new_folder().unwrap());
        let [one, two] = &jobs;
        let (before, began) = (win::WAITS.get(), Instant::now());
        let done = std::thread::scope(|threads| {
            threads.spawn(|| {
                std::thread::sleep(Duration::from_millis(1500));
                fs::write(one.path("asks"), "{}").unwrap();
                two.end(&Answer::short(Verdict::Ok, "")).unwrap();
                t.0.off_the_line(two.n);
            });
            wait(&t.0, jobs.to_vec(), vec![], "").unwrap()
        });
        let (looks, text) = (win::WAITS.get() - before, done.1);
        assert!(text.contains("it waits for the owner's yes"), "{text}");
        assert!(
            looks > 0 && u64::from(looks) < 10 + 3 * began.elapsed().as_secs(),
            "{looks} looks"
        );
        // The best of five: the PC may be full. The answer comes 200 ms after the look of a second, so without the watch it takes 800
        let quick = (0..5).any(|_| {
            let job = t.0.new_folder().unwrap();
            std::thread::scope(|threads| {
                let ended = threads.spawn(|| {
                    std::thread::sleep(Duration::from_millis(200));
                    job.end(&Answer::short(Verdict::Ok, "")).unwrap();
                    t.0.off_the_line(job.n);
                    Instant::now()
                });
                wait(&t.0, vec![job.clone()], vec![], "").unwrap();
                ended.join().unwrap().elapsed() < Duration::from_millis(400)
            })
        });
        assert!(quick, "an answer waits for the look of the next second");
    }

    /// A home and a folder for places; each `did` is a job that has ended OK, each `next` the plan of a new one.
    struct Try(Home, PathBuf);
    impl Try {
        fn new(name: &str) -> Try {
            let dir = std::env::temp_dir().join(format!("kit-test-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("work/src")).unwrap();
            Try(Home::at(dir.join("home")).unwrap(), dir.join("work"))
        }
        fn next(&self, what: &str, text: &str) -> Result<Plan, String> {
            let (cwd, after) = (self.1.clone(), number(what));
            let job = &job::read(text).unwrap()[0];
            let (what, text) = (what.into(), text.into());
            let call = Call { what, cwd, text, sent: now_ms(), after, ..Call::default() };
            plan(&self.0, call, job)
        }
        fn did(&self, what: &str, text: &str) {
            let (p, job) = (self.next(what, text).unwrap(), self.0.new_folder().unwrap());
            for (from, name) in &p.copies {
                // A folder can not be read: it is built
                fs::write(job.path(name), fs::read(from).unwrap_or("built".into())).unwrap();
            }
            self.0.make(&p.call, &job).unwrap();
            self.0.read(&job);
            let ok = Answer::short(Verdict::Ok, "");
            fs::write(job.path(&p.call.saved()), format!("saved by j{}", job.n)).unwrap();
            save::commit(&self.0, &job, &p.call.saves, &ok).unwrap();
            assert!(job.answer().unwrap().verdict == Verdict::Ok, "{}", job.answer().unwrap().why);
        }
        fn write(&self, name: &str, text: &str) {
            std::thread::sleep(Duration::from_millis(5)); // `sent` counts in milliseconds
            fs::write(self.1.join(name), text).unwrap();
        }
    }

    /// Red when `kit` alone builds a project folder, shows one of several places, or skips the one place file.
    #[test]
    fn the_place_that_lies_here() {
        let t = Try::new("here");
        let dir = t.1.to_str().unwrap();
        let lies = || here(dir).map(|place| place.replace(dir, ""));
        t.write("notes.txt", "");
        assert_eq!(lies(), None);
        t.write("Town.rbxl", "");
        assert_eq!(lies().as_deref(), Some("/Town.rbxl"));
        let mut built = 0;
        let (_, text, _) = page_in(dir, false, |_| {
            built += 1;
            Some((Verdict::Ok, "TREE".into(), vec![]))
        })
        .unwrap();
        assert_eq!(built, 1);
        assert!(text.contains("TREE"));
        t.write("Old.rbxlx", "");
        assert_eq!(lies(), None);
        t.write("default.project.json", "{}");
        assert_eq!(lies(), None, "a project folder is not built by bare `kit`");
        let (_, text, _) = page_in(dir, false, |_| {
            built += 1;
            Some((Verdict::Ok, "SHOULD NOT RUN".into(), vec![]))
        })
        .unwrap();
        assert_eq!(built, 1, "bare `kit` must not build default.project.json");
        assert!(text.contains("kit do . '--@ tree'"), "{text}");
    }

    /// Red when a file whose bytes a crash of the PC has taken goes over his place: his work would be gone, and the answer OK.
    #[test]
    fn what_a_crash_has_emptied_is_never_saved() {
        let t = Try::new("emptied");
        t.write("Town.rbxl", "his work");
        let p = t.next("Town.rbxl", "--@ edit\nreturn 1\n--@ save").unwrap();
        let (job, parts) = (t.0.new_folder().unwrap(), &job::read(&p.call.text).unwrap()[0].parts);
        p.copies.iter().for_each(|(from, to)| assert!(fs::copy(from, job.path(to)).unwrap() > 0));
        t.0.make(&p.call, &job).unwrap();
        let save = |bytes: &str| {
            fs::write(job.path(&p.call.saved()), bytes).unwrap();
            let end =
                finish::finish(&t.0, &job, &p.call, parts, Answer::short(Verdict::Ok, ""), true);
            (end.is_ok(), fs::read_to_string(t.1.join("Town.rbxl")).unwrap())
        };
        for lost in ["\0\0\0\0", "new wo\0\0\0\0\0\0\0\0", ""] {
            assert_eq!(save(lost), (false, "his work".into()), "{lost:?}");
        }
        assert_eq!(save("new work"), (true, "new work".into()));
    }

    #[test]
    fn going_on_says_when_the_place_is_another_one_now() {
        let t = Try::new("goes-on");
        t.write("Town.rbxl", "old");
        t.did("Town.rbxl", EDIT);
        assert_eq!(t.next("j1", EDIT).unwrap().note, None);
        t.write("Town.rbxl", "new");
        let note = t.next("j1", EDIT).unwrap().note.unwrap();
        assert!(note.starts_with("Town.rbxl has changed since j1: "), "{note}");
        t.write("Town.rbxl", "old");
        assert_eq!(t.next("j1", EDIT).unwrap().note, None, "written, but the same");
        // What the jobs before have saved is no change, also when it was not the last of them. So the third can save, too.
        t.did("j1", "--@ edit\nreturn 2\n--@ save");
        t.did("j2", EDIT);
        assert_eq!(t.next("j3", EDIT).unwrap().note, None);
        t.did("j3", "--@ edit\nreturn 3\n--@ save");
        assert!(t.next("j3", EDIT).unwrap().note.is_some(), "j4 has saved since");
        let inside = format!("--@ edit\n--@ save {}", t.0.dir.join("a.rbxl").display());
        assert!(t.next("j1", &inside).err().unwrap().ends_with("lies in kit's own folder"));
        // Its save is not played again, and no game has begun by it: more edits may follow.
        let before = hub::levels(&t.0, &Call { after: Some(4), ..Call::default() }).unwrap();
        job::read_on(&before.concat(), EDIT).unwrap();
    }

    #[test]
    fn going_on_says_when_the_project_is_another_one_now() {
        let t = Try::new("project");
        t.write("default.project.json", r#"{"name":"P","tree":{"$path":"src"}}"#);
        t.write("src/a.luau", "return 1");
        t.write("other", ""); // a moment later
        t.did(t.1.to_str().unwrap(), EDIT);
        assert_eq!(t.next("j1", EDIT).unwrap().note, None);
        t.write("src/a.luau", "return 2");
        assert!(t.next("j1", EDIT).unwrap().note.is_some());
    }

    /// Red when a read non-saving job keeps its place past an hour or `kit do j<n>` fails within the hour.
    #[test]
    fn going_on_works_within_the_hour_and_says_why_after() {
        let t = Try::new("after-hour");
        t.write("Town.rbxl", "old");
        let finish = |text: &str, hours: f64| {
            let p = t.next("Town.rbxl", text).unwrap();
            let job = t.0.new_folder().unwrap();
            fs::write(job.path("place.rbxl"), "old").unwrap();
            t.0.make(&p.call, &job).unwrap();
            job.end(&Answer::short(Verdict::Ok, "")).unwrap();
            t.0.off_the_line(job.n);
            let f = File::options().write(true).open(job.path("answer.json")).unwrap();
            f.set_modified(SystemTime::now() - Duration::from_secs_f64(hours * 3600.0)).unwrap();
            t.0.read(&job);
            job.n
        };
        let young = finish("--@ edit\nreturn 1", 0.5);
        let old = finish("--@ edit\nreturn 2", 2.0);
        t.0.sweep(&[], u64::MAX, || false);
        assert!(t.next(&format!("j{young}"), EDIT).is_ok(), "within the hour goes on");
        let err = t.next(&format!("j{old}"), EDIT).err().unwrap();
        assert_eq!(
            err,
            format!("j{old}'s place is gone (kept for an hour). Right: kit do Town.rbxl ...")
        );
    }
}
