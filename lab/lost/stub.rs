//! STAND-IN for studio.rs and play.rs, only for `lab/lost/calls.py`: the real hub and the real calls, but a Studio made of text files.
//! `add w` in an edit part puts the word w into the place. `-- fake: die`, `-- fake: slow 300`, a line `error` make trouble, and after
//! `-- fake: stays` the game does not end, so that the next job loses this Studio. `-- fake: helper 4`: the link helper ends under it 4 times.
//! Built by `lab/lost/stub.sh`: the sources of kit with this file in the place of those two.
use crate::{answer::*, folder::*, job::*, win::Program};
use std::{fs, path::*, sync::Arc, time::Duration};
pub const BEFORE: &str = "after the job before: ";
pub struct Studio {
    file: Option<PathBuf>,
    home: PathBuf,
    plays: bool,
    stays: bool,
    pub uploads: u32,
    pub program: Arc<Program>,
}
pub enum End {
    Done { answer: Answer, saved: Option<PathBuf>, held: bool },
    Dead(String),
}
pub fn quoted(s: &str) -> String {
    format!("{s:?}")
}
pub fn of_the_hub(k: &Kind) -> bool {
    crate::finish::takes_time(k) || matches!(k, Kind::Save { .. } | Kind::Keep | Kind::Game { .. })
}
pub fn clean(home: &Home) {
    let _ = fs::remove_dir_all(home.dir.join("open"));
}
pub fn old_versions(_: &Home) {}
pub fn programs(_: &str) -> Vec<(u32, PathBuf)> {
    Vec::new() // no real Studio of this PC counts here
}
fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms))
}
impl Studio {
    pub fn start(home: &Home) -> Result<Studio, String> {
        if std::env::var("KIT_ROBLOX").is_ok_and(|to| std::net::TcpStream::connect(to).is_err()) {
            return Err("login: fake".into());
        }
        let ping = Path::new("C:/Windows/System32/PING.EXE");
        let program = Program::start(ping, &["-n", "900", "127.0.0.1"], &home.dir, 1.0).map_err(|e| e.to_string())?;
        sleep(std::env::var("KIT_SLOW").ok().and_then(|t| t.parse().ok()).unwrap_or(80)); // Roblox is slow to answer
        program.holds(1.0, true).map_err(|e| e.to_string())?;
        Ok(Studio { file: None, home: home.dir.clone(), plays: false, stays: false, uploads: 0, program: program.into() })
    }
    pub fn open(&mut self, from: &Path) -> Result<(), String> {
        self.close().map_err(|e| format!("{BEFORE}{e}"))?;
        sleep(30);
        let to = self.home.join("open").join(format!("{}-{}.rbxl", self.program.pid, now_ms()));
        fs::copy(from, &to).map_err(|e| format!("open {}: {e}", from.display()))?;
        self.file = Some(to);
        Ok(())
    }
    pub fn play(&mut self, job: &Folder, _call: &Call, parts: &[Part], _again: bool) -> End {
        let Some(file) = self.file.clone() else { return End::Dead("no place is open".into()) };
        let mut a = Answer::short(Verdict::Ok, "");
        if fs::read(&file).unwrap().starts_with(b"<roblox!") {
            // A real place, for lab/lost/maps.py: "Studio" shows what it was given and saves it as it is.
            fs::copy(&file, self.home.join("seen.rbxl")).unwrap();
            let to = job.path("saved.rbxl");
            fs::copy(&file, &to).unwrap();
            return End::Done { answer: a, saved: Some(to), held: false };
        }
        let mut place = fs::read_to_string(&file).unwrap();
        let mut edits = false;
        for (n, p) in parts.iter().enumerate() {
            if job.has("stop") {
                (a.verdict, a.why) = (Verdict::Fail, "stopped".into());
                break;
            }
            let word = |k: &str| Some(p.code.split_once(k)?.1.split_whitespace().next()?.to_string());
            if let Some(ms) = word("-- fake: slow ") {
                sleep(ms.parse().unwrap())
            }
            let deaths = fs::read_to_string(job.path("died")).map_or(0, |d| d.lines().count());
            if word("-- fake: helper ").is_some_and(|n| deaths < n.parse().unwrap()) {
                self.program.end();
                return End::Dead("fake: Studio's link helper has ended".into());
            }
            if p.code.contains("-- fake: die") {
                self.program.end();
                return End::Dead("fake: died".into());
            }
            self.stays |= p.code.contains("-- fake: stays");
            self.plays |= starts(&p.kind);
            if of_the_hub(&p.kind) {
                continue;
            }
            let mut e = Ended { n: n + 1, line: p.line, ..Default::default() };
            if p.kind == Kind::Edit {
                assert!(!self.plays, "an edit in a running game");
                edits = true;
                place += &format!(" {}", word("add ").unwrap_or_default());
            }
            e.value = Some(place.clone());
            if p.code.contains("error") {
                e.error = Some(format!("line {}: oh", p.line + 1));
                if !p.go_on {
                    (a.verdict, a.why) = (Verdict::Fail, e.error.clone().unwrap());
                    a.parts.push(e);
                    break;
                }
            }
            a.parts.push(e);
        }
        fs::write(&file, &place).unwrap();
        let is = |of: fn(&Kind) -> bool| parts.iter().any(|p| of(&p.kind)) && a.verdict == Verdict::Ok;
        let save = edits && is(|k| matches!(k, Kind::Save { .. } | Kind::Publish { .. } | Kind::Diff { .. }));
        let to = job.path("saved.rbxl");
        if save {
            fs::write(&to, &place).unwrap()
        }
        let held = is(|k| *k == Kind::Keep);
        End::Done { answer: a, saved: save.then_some(to), held }
    }
    pub fn close(&mut self) -> Result<(), String> {
        if self.stays {
            return Err("fake: its game does not end".into());
        }
        self.plays = false;
        if let Some(f) = self.file.take() {
            sleep(20);
            if let Err(e) = fs::remove_file(&f) { let _ = fs::write(self.home.join("rm.log"), format!("{f:?} {e}")); }
        }
        Ok(())
    }
    pub fn begin(&mut self) {}
    pub fn end(&mut self) {
        self.program.end();
        self.stays = false;
        let _ = self.close();
    }
}
