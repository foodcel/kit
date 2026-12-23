//! The end of a job, all of it without a Studio: `diff`, `cloud`, `publish`, `pull`, and then the save together with the answer.
//! `hub.rs` calls it when every part that needs a Studio has passed; a job that needs none comes here at once.
//!
//! The one idea: `played.json` is the answer so far, written again behind each part that must not run twice. Whoever finds the job
//! later, after a kill or after the owner's yes, goes on behind it. What `cloud.rs` had begun and not ended, it says itself.

use crate::answer::{Answer, Ended, Verdict};
use crate::folder::{Call, Folder, Home, Write};
use crate::job::{Kind, Part};
use crate::{answer, cloud, place, pull, save};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::time::Instant;

/// Does this part need more than a moment, or the owner's yes? Then it is not for the thread of a Studio.
pub fn takes_time(kind: &Kind) -> bool {
    use Kind::*;
    matches!(kind, Diff { .. } | Tree | Pull { .. } | Publish { .. } | Cloud { .. })
}

/// The answer of what has been played, for whoever goes on.
pub fn note(job: &Folder, so_far: &Answer) -> Result<(), String> {
    let (new, file) = (job.path("played.new"), job.path("played.json"));
    fs::write(&new, so_far.to_json().to_string())
        .and_then(|()| fs::rename(&new, &file))
        .map_err(|e| format!("{}: {e}", file.display()))
}

/// Ends the job. `edits`: a part has changed the place. `false`: it waits for the owner's yes; ask again when his word lies there.
pub fn finish(
    home: &Home,
    job: &Folder,
    call: &Call,
    parts: &[Part],
    so_far: Answer,
    edits: bool,
) -> Result<bool, String> {
    let (mut a, mut files, mut emptied) = (so_far, call.saves.clone(), vec![]);
    if a.verdict != Verdict::Ok {
        files.clear();
    }
    // Has no part changed the place, the untouched copy is what is kept and sent: no Studio has written it (F113).
    let saved = call.saved();
    let place = if job.has(&saved) { &saved } else { &call.copy };
    files.iter_mut().for_each(|w| w.new = Some(place.into()));
    let keeps = |p: &Part| matches!(p.kind, Kind::Diff { .. } | Kind::Publish { .. });
    if a.verdict == Verdict::Ok && (!files.is_empty() || parts.iter().any(keeps)) {
        let whole = fs::metadata(job.path(place)).is_ok_and(|m| m.len() > 0);
        if !whole || edits && place != &saved {
            return Err(format!(
                "{} is gone or empty, so nothing was saved",
                job.path(&saved).display()
            ));
        }
    }
    // What reaches the web comes last: only when all else has passed. After a kill or the owner's yes it is not done again, the rest is.
    let web = |k: &Kind| matches!(k, Kind::Cloud { .. } | Kind::Publish { .. });
    let (last, first): (Vec<_>, Vec<_>) =
        (1..).zip(parts).filter(|(_, p)| takes_time(&p.kind)).partition(|(_, p)| web(&p.kind));
    for (n, part) in first.into_iter().chain(last) {
        if a.verdict != Verdict::Ok || a.parts.iter().any(|p| p.n == n) {
            continue;
        }
        let began = Instant::now();
        let done = match &part.kind {
            Kind::Diff { other } => {
                let all = place::list("diff", &[&job.path(place), &call.cwd.join(other)]);
                all.map(|l| if l.is_empty() { "no difference".into() } else { l.join("\n") })
            }
            Kind::Tree => tree(home, job, call),
            Kind::Pull { place: from, dry } => {
                // A folder for each: the files of the one before wait there for the end of the job.
                let dir = job.path(&format!("pull{n}"));
                match pull::pull(home, &call.cwd.join(&call.what), &call.cwd.join(from), &dir) {
                    Err(e) => Err(e),
                    Ok(p) => {
                        let mut say = p.writes.iter().map(word).chain(p.notes).collect::<Vec<_>>();
                        if say.is_empty() {
                            say.push("nothing to take back".into());
                        }
                        if !p.left.is_empty() {
                            // No `save`. But what has a home in the project goes there all the same, and the answer says what has none.
                            files.clear();
                            a.verdict = Verdict::Fail;
                            let n = p.left.len();
                            a.why = format!(
                                "line {}: {n} edits have no file to go to, see below",
                                part.line
                            );
                            say.push(format!("no file for these:\n{}", p.left.join("\n")));
                        }
                        if !dry {
                            files.extend(p.writes);
                            emptied.extend(p.emptied);
                        }
                        Ok(say.join("\n"))
                    }
                }
            }
            _ => match cloud::send(&home.dir, &job.dir, part, place, &values(&a, n)) {
                Ok(None) => return Ok(false),
                Err(e) => Err(e),
                Ok(Some(s)) => {
                    let say = [s.say].into_iter().chain(s.prints);
                    let say = say.chain(s.values.iter().map(|v| v.to_string())).collect::<Vec<_>>();
                    s.error.map_or(Ok(say.join("\n")), Err)
                }
            },
        };
        let line = call.text.lines().nth(part.line - 1).unwrap_or_default();
        let what = line.trim().trim_start_matches("--@").trim().to_string();
        if let Err(e) = &done
            && !part.go_on
        {
            // Only a file that can not be read stops a `tree`, and nothing ran.
            a.verdict = if part.kind == Kind::Tree { Verdict::Bad } else { Verdict::Fail };
            a.why = format!("line {}: {e}", part.line);
            files.clear();
        }
        let ms = began.elapsed().as_millis() as u64;
        a.ms += ms;
        a.parts.push(Ended {
            n,
            line: part.line,
            what,
            ms,
            value: done.as_ref().ok().cloned(),
            error: done.err(),
            files: vec![],
        });
        a.parts.sort_by_key(|p| p.n);
        if web(&part.kind) {
            let mut so_far = a.clone();
            so_far.parts.retain(|p| !takes_time(&parts[p.n - 1].kind) || web(&parts[p.n - 1].kind));
            note(job, &so_far)?;
        }
    }
    if !files.is_empty() && job.has(&saved) {
        cloud::written_by_studio(&home.dir, &job.path(&saved))
            .map_err(|e| format!("{saved}: {e}"))?;
    }
    if files.is_empty() { job.end(&a).map(drop) } else { save::commit(home, job, &files, &a) }
        .map_err(|e| format!("{}: {e}", job.dir.display()))?;
    // A refused save has another reason in its answer: then all lies as before.
    let done = job.answer().is_some_and(|now| now.why == a.why);
    for dir in emptied.iter().filter(|_| done) {
        let _ = fs::remove_dir(dir); // Windows takes away an empty folder only
    }
    Ok(true)
}

/// `kit do j812 '--@ tree'` shows what j812 saved.
fn tree(home: &Home, job: &Folder, call: &Call) -> Result<String, String> {
    let (mut file, mut which) = (job.path(&call.copy), String::new());
    if let Some(n) = call.after {
        let saved = home.job(n).map(|old| old.path(&call.saved())).filter(|f| f.exists());
        which = match saved {
            Some(_) => format!("as j{n} saved it"),
            None => format!("as j{n} got it: it saved nothing, what it changed is not in here"),
        };
        file = saved.unwrap_or(file);
    }
    let room = (answer::ALL / call.jobs.max(1)).saturating_sub(700).max(300).to_string();
    let text = place::ask("tree", &[&file, &job.dir, room.as_ref()]);
    let text = text.map_err(|e| e.replace(&file.display().to_string(), &call.what))?;
    Ok(format!("{which}\n{}", text.as_str().unwrap_or_default()))
}

fn word(w: &Write) -> String {
    let what = match (&w.old, &w.new) {
        (None, _) => "new",
        (_, None) => "gone",
        _ => "changed",
    };
    format!("{what}: {}", w.to.display())
}

/// `R` for code on Roblox's servers: what the parts before `n` have said last. JSON comes back as the value it was, all else as a text.
fn values(a: &Answer, n: usize) -> Vec<String> {
    let of = |k: usize| a.parts.iter().find(|p| p.n == k)?.value.as_ref()?.lines().last();
    let luau = |text: &str| {
        let quoted = format!("{text:?}"); // Rust and Luau write a text alike
        match serde_json::from_str::<serde_json::Value>(text) {
            Ok(_) => format!("game:GetService(\"HttpService\"):JSONDecode({quoted})"),
            Err(_) => quoted,
        }
    };
    (1..n).map(|k| of(k).map_or("nil".into(), luau)).collect()
}

/// Reads what `note` wrote. `None`: nothing was played yet.
pub fn so_far(job: &Folder) -> Result<Option<Answer>, String> {
    let file = job.path("played.json");
    let bytes = match fs::read(&file) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        other => other.map_err(|e| format!("{}: {e}", file.display()))?,
    };
    let answer = serde_json::from_slice(&bytes).ok().and_then(|v| Answer::from_json(&v));
    answer.map(Some).ok_or(format!(
        "{} can not be read, so nobody knows what this job has done",
        file.display()
    ))
}

/// Is somebody asked, and has not said yes or no?
pub fn asks(job: &Path) -> bool {
    let has = |name: &str| job.join(name).exists();
    has("asks") && !has("yes") && !has("no")
}
