//! A job on the disk: what lies where, and the few moves that change it. The call (`main.rs`) makes a folder, the hub
//! plays it, whoever wants to know something opens it. The layout stands in `docs/DESIGN.md`, "The folders".
//!
//! The one idea: each move is one move of the file system (a folder made, a link made, a letter added), so whoever dies,
//! and whenever, the disk says one clear thing: `line/812` is there = job 812 will be played; `answer.json` is there = it is over.
//! And `same/<key>` is there = an agent has asked this and has not read the answer: the same call again finds that job (F198).

use crate::answer::Answer;
use crate::win;
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Read, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// kit's own folder: `KIT_HOME`, else `%LOCALAPPDATA%/kit`. One hub works in each.
#[derive(Clone, Debug)]
pub struct Home {
    pub dir: PathBuf,
}

/// The folder of one job, `jobs/812`.
#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub dir: PathBuf,
    pub n: u32,
}

/// What a call says about one of its jobs. Goes into `call.json`, the text into `job.luau`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Call {
    /// Who asks: the chat's number, or whatever names the shell.
    pub chat: String,
    /// The folder the call was made in: relative paths in the text start there.
    pub cwd: PathBuf,
    /// The place as the call names it, and which place and which job of the text this is, from 0:
    /// `kit do Town Town 'x'` is two jobs on purpose.
    pub what: String,
    pub nth_place: usize,
    pub nth_job: usize,
    /// The whole text as it was sent, so that every line number is the agent's own.
    pub text: String,
    /// The place file; `None` for a project and for `blank`.
    pub place: Option<PathBuf>,
    /// The name of the untouched copy in the folder. Studio goes by the ending (F128).
    pub copy: String,
    pub saves: Vec<Write>,
    /// The words of the job for the answer and the board.
    pub title: String,
    /// `kit do j812`: this job goes on where that one ended.
    pub after: Option<u32>,
    /// When, in milliseconds.
    pub sent: u64,
}

/// A file the job changes at its end. `old` and `new` are names in the job's folder, or whole paths.
#[derive(Clone, Debug, PartialEq)]
pub struct Write {
    pub to: PathBuf,
    /// The copy of what must still lie at `to`. `None`: there was nothing, and there must be nothing.
    pub old: Option<PathBuf>,
    /// The file with the new bytes. `None`: `to` goes away.
    pub new: Option<PathBuf>,
}

/// What a call gets: its new job, or the one that is there already.
pub enum Made {
    New(Folder),
    /// The same call as before, whose answer nobody has read. `older`: the place has changed since, and not by that job.
    Same {
        job: Folder,
        older: bool,
    },
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |t| t.as_millis() as u64)
}

impl Home {
    pub fn open() -> Result<Home, String> {
        let own = std::env::var_os("KIT_HOME").map(PathBuf::from);
        let local = || std::env::var_os("LOCALAPPDATA").map(|d| Path::new(&d).join("kit"));
        Home::at(
            own.or_else(local)
                .ok_or("neither KIT_HOME nor LOCALAPPDATA is set, so kit has no folder")?,
        )
    }

    pub fn at(dir: PathBuf) -> Result<Home, String> {
        for part in ["line", "same", "jobs", "days", "studio"] {
            fs::create_dir_all(dir.join(part))
                .map_err(|e| format!("{} can not be made: {e}", dir.join(part).display()))?;
        }
        Ok(Home { dir })
    }

    /// Makes the job and promises it. `fill` lays the copies the call names into the folder.
    /// Dies the call before the last line, there is no job; the same call again starts afresh or makes the promise good.
    pub fn make(
        &self,
        call: &Call,
        fill: impl FnOnce(&Path) -> Result<(), String>,
    ) -> Result<Made, String> {
        let job = self.next_folder()?;
        let made = fill(&job.dir).and_then(|()| {
            self.put(call, &job)
                .map_err(|e| format!("{}: {e}", job.dir.display()))
        });
        if !matches!(made, Ok(Made::New(_))) {
            let _ = fs::remove_dir_all(&job.dir);
        }
        made
    }

    fn put(&self, call: &Call, job: &Folder) -> io::Result<Made> {
        fs::write(job.path("job.luau"), &call.text)?;
        fs::write(job.path("call.json"), call.to_json(job.n).to_string())?;
        let key = self.dir.join("same").join(call.key());
        loop {
            // A link to call.json is there at once, whole, and only if nobody was quicker.
            match fs::hard_link(job.path("call.json"), &key) {
                Ok(()) => {
                    self.promise(job)?;
                    return Ok(Made::New(job.clone()));
                }
                Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e),
                Err(_) => {}
            }
            let Some(n) = number_in(&key) else { continue }; // read in this very moment: ours goes in now
            match self.job(n) {
                None => drop(fs::remove_file(&key)), // its folder went after three days
                Some(old) => {
                    if !old.has("answer.json") {
                        self.promise(&old)?; // that call may have died just before
                    }
                    let same =
                        |name: &str| alike(&job.path(&call.copy), &old.path(name)).unwrap_or(false);
                    let older = !same(&call.copy) && !same(&call.saved());
                    return Ok(Made::Same { job: old, older });
                }
            }
        }
    }

    fn promise(&self, job: &Folder) -> io::Result<()> {
        fs::write(self.dir.join("line").join(job.n.to_string()), "")
    }

    /// The answer of this job has been printed: the same call from now on is a new job.
    pub fn read(&self, job: &Folder) {
        let Ok(call) = job.call() else { return };
        let key = self.dir.join("same").join(call.key());
        // Moved, not removed: if a newer job of the same call stands there by now, it goes back.
        if number_in(&key) == Some(job.n)
            && fs::rename(&key, job.path("read")).is_ok()
            && number_in(&job.path("read")) != Some(job.n)
        {
            let _ = fs::hard_link(job.path("read"), &key);
        }
    }

    /// The numbers in `line/`, the oldest first.
    pub fn line(&self) -> Vec<u32> {
        let names = fs::read_dir(self.dir.join("line"))
            .into_iter()
            .flatten()
            .flatten();
        let mut all: Vec<u32> = names
            .filter_map(|f| f.file_name().to_str()?.parse().ok())
            .collect();
        all.sort_unstable();
        all
    }

    /// All jobs without an answer, the oldest first. One that has its answer only lost the line: it goes.
    pub fn waiting(&self) -> Vec<Folder> {
        let mut jobs = Vec::new();
        for n in self.line() {
            match self.job(n) {
                Some(job) if !job.has("answer.json") => jobs.push(job),
                _ => self.off_the_line(n),
            }
        }
        jobs
    }

    pub fn off_the_line(&self, n: u32) {
        let _ = fs::remove_file(self.dir.join("line").join(n.to_string()));
    }

    pub fn job(&self, n: u32) -> Option<Folder> {
        let dir = self.dir.join("jobs").join(n.to_string());
        dir.is_dir().then_some(Folder { dir, n })
    }

    pub fn highest(&self) -> u32 {
        let names = fs::read_dir(self.dir.join("jobs"))
            .into_iter()
            .flatten()
            .flatten();
        let numbers = names.filter_map(|f| f.file_name().to_str()?.parse().ok());
        numbers.max().unwrap_or(0)
    }

    /// The first free number. `last` is only a hint: `create_dir` decides, so two calls never get one number.
    fn next_folder(&self) -> Result<Folder, String> {
        let (jobs, last) = (self.dir.join("jobs"), self.dir.join("last"));
        let hint = fs::read_to_string(&last)
            .ok()
            .and_then(|t| t.parse::<u32>().ok());
        let mut n = hint.unwrap_or_else(|| self.highest()) + 1;
        loop {
            let dir = jobs.join(n.to_string());
            match fs::create_dir(&dir) {
                Ok(()) => {
                    let _ = fs::write(&last, n.to_string());
                    return Ok(Folder { dir, n });
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => n += 1,
                Err(e) => return Err(format!("{} can not be made: {e}", dir.display())),
            }
        }
    }

    /// Folders older than three days go; what waits, or waits for the owner's yes, stays.
    pub fn sweep(&self) {
        let old = |d: &fs::DirEntry| {
            let age = d.metadata().ok()?.modified().ok()?.elapsed().ok()?;
            Some(age > Duration::from_secs(3 * 24 * 3600))
        };
        let last = self.highest(); // stays, so that no number is given twice
        for d in fs::read_dir(self.dir.join("jobs"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let Some(job) = d
                .file_name()
                .to_str()
                .and_then(|n| n.parse().ok())
                .and_then(|n| self.job(n))
            else {
                continue;
            };
            let asks = job.has("asks") && !job.has("yes") && !job.has("no");
            if job.n != last
                && old(&d) == Some(true)
                && !asks
                && !self.dir.join("line").join(job.n.to_string()).exists()
            {
                let _ = fs::remove_dir_all(&job.dir);
            }
        }
    }
}

impl Folder {
    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    pub fn has(&self, name: &str) -> bool {
        self.path(name).exists()
    }

    pub fn call(&self) -> Result<Call, String> {
        let bad = |e: String| format!("{}: {e}", self.path("call.json").display());
        let v: Value = serde_json::from_slice(
            &fs::read(self.path("call.json")).map_err(|e| bad(e.to_string()))?,
        )
        .map_err(|e| bad(e.to_string()))?;
        let text = fs::read_to_string(self.path("job.luau")).map_err(|e| bad(e.to_string()))?;
        Call::from_json(&v, text).ok_or_else(|| bad("a field is missing".into()))
    }

    /// The untouched copy of the place. Studio opens a copy of this copy, so each try begins with the same file.
    pub fn place(&self) -> Result<PathBuf, String> {
        Ok(self.path(&self.call()?.copy))
    }

    /// Before the first part runs: one letter more. Gives how often this job has begun now, this time counted.
    pub fn begin(&self) -> io::Result<usize> {
        let mut f = OpenOptions::new()
            .append(true)
            .create(true)
            .open(self.path("tries"))?;
        f.write_all(b"x")?;
        Ok(f.metadata()?.len() as usize)
    }

    pub fn tries(&self) -> usize {
        fs::metadata(self.path("tries")).map_or(0, |m| m.len() as usize)
    }

    /// The end of a job that saves nothing. The first answer stands: `false` when there was one already.
    pub fn end(&self, answer: &Answer) -> io::Result<bool> {
        let whole = self.path(&format!(
            "answer.{}.{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::write(&whole, answer.to_json().to_string())?;
        let limit = Instant::now() + Duration::from_secs(5);
        let made = loop {
            match fs::hard_link(&whole, self.path("answer.json")) {
                Ok(()) => break Ok(true),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => break Ok(false),
                // A save is making its answer in this very moment: a few milliseconds, then it is there, or was given up.
                Err(e) if win::is_held(&e) && Instant::now() < limit => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => break Err(e),
            }
        };
        let _ = fs::remove_file(whole);
        made
    }

    pub fn answer(&self) -> Option<Answer> {
        Answer::from_json(&serde_json::from_slice(&fs::read(self.path("answer.json")).ok()?).ok()?)
    }

    /// An empty file with a meaning: `once`, `stop`, `yes`, `no`. On the disk itself when this returns: after `once` something goes out.
    pub fn mark(&self, name: &str) -> io::Result<()> {
        fs::File::create(self.path(name))?.sync_all()
    }
}

impl Call {
    /// The name in the job's folder of what the job made of the place. Studio goes by the ending (F128).
    pub fn saved(&self) -> String {
        self.copy.replacen("place", "saved", 1)
    }

    /// Names the promise in `same/`. FNV-1a over all that makes two calls the same one.
    fn key(&self) -> String {
        let nth = format!("{} {}", self.nth_place, self.nth_job);
        let cwd = self.cwd.to_string_lossy();
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for part in [self.chat.as_str(), &cwd, &self.what, &nth, &self.text] {
            for b in part.bytes().chain([0xff]) {
                h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
            }
        }
        format!("{h:016x}")
    }

    fn to_json(&self, n: u32) -> Value {
        let save = |w: &Write| json!({"to": w.to, "old": w.old, "new": w.new});
        let saves: Vec<Value> = self.saves.iter().map(save).collect();
        json!({"job": n, "chat": self.chat, "cwd": self.cwd, "what": self.what, "nth_place": self.nth_place, "nth_job": self.nth_job,
               "place": self.place, "copy": self.copy, "saves": saves, "title": self.title, "after": self.after, "sent": self.sent})
    }

    fn from_json(v: &Value, text: String) -> Option<Call> {
        let word = |k: &str| Some(v[k].as_str()?.to_string());
        let mut saves = Vec::new();
        for w in v["saves"].as_array()? {
            let path = |k: &str| w[k].as_str().map(PathBuf::from);
            saves.push(Write {
                to: path("to")?,
                old: path("old"),
                new: path("new"),
            });
        }
        Some(Call {
            chat: word("chat")?,
            cwd: word("cwd")?.into(),
            what: word("what")?,
            nth_place: v["nth_place"].as_u64()? as usize,
            nth_job: v["nth_job"].as_u64()? as usize,
            text,
            place: v["place"].as_str().map(PathBuf::from),
            copy: word("copy")?,
            saves,
            title: word("title")?,
            after: v["after"].as_u64().map(|n| n as u32),
            sent: v["sent"].as_u64()?,
        })
    }
}

fn number_in(file: &Path) -> Option<u32> {
    let v: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    v["job"].as_u64()?.try_into().ok()
}

/// Copies a file somebody else may be saving right now: nobody can write into it while we read, so the copy is whole.
/// Is it held by a writer, it is asked again for five seconds.
pub fn copy_whole(from: &Path, to: &Path) -> Result<(), String> {
    let end = Instant::now() + Duration::from_secs(5);
    let mut f = loop {
        match win::open_unwritten(from) {
            Ok(f) => break f,
            Err(e) if e.kind() == ErrorKind::NotFound || Instant::now() > end => {
                return Err(format!("{} can not be read: {e}", from.display()));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(30)),
        }
    };
    let mut out = fs::File::create(to).map_err(|e| format!("{}: {e}", to.display()))?;
    io::copy(&mut f, &mut out)
        .map(drop)
        .map_err(|e| format!("{} to {}: {e}", from.display(), to.display()))
}

/// The same bytes? Another size answers at once, 19 MB take about 10 ms.
pub fn alike(a: &Path, b: &Path) -> io::Result<bool> {
    same_bytes(&fs::File::open(a)?, &fs::File::open(b)?)
}
pub fn same_bytes(mut a: &fs::File, mut b: &fs::File) -> io::Result<bool> {
    let mut left = a.metadata()?.len();
    if left != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut x, mut y) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    while left > 0 {
        let n = left.min(1 << 16) as usize;
        a.read_exact(&mut x[..n])?;
        b.read_exact(&mut y[..n])?;
        if x[..n] != y[..n] {
            return Ok(false);
        }
        left -= n as u64;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str) -> Home {
        let dir = std::env::temp_dir().join(format!("kit-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Home::at(dir).unwrap()
    }
    fn call(nth_job: usize) -> Call {
        let saves = vec![Write {
            to: "C:/maps/Town.rbxl".into(),
            old: Some("place.rbxl".into()),
            new: Some("saved.rbxl".into()),
        }];
        let place = Some("C:/maps/Town.rbxl".into());
        Call {
            chat: "a".into(),
            cwd: "C:/maps".into(),
            what: "Town.rbxl".into(),
            nth_place: 0,
            nth_job,
            text: "return 1".into(),
            place,
            copy: "place.rbxl".into(),
            saves,
            title: "t".into(),
            ..Call::default()
        }
    }
    fn make(h: &Home, c: &Call, place: &str) -> Made {
        h.make(c, |dir| {
            fs::write(dir.join("place.rbxl"), place).map_err(|e| e.to_string())
        })
        .unwrap()
    }
    fn new(m: Made) -> Folder {
        match m {
            Made::New(f) => f,
            Made::Same { job, .. } => panic!("found j{} instead of making a new one", job.n),
        }
    }

    /// Red when `same/` is left out: the edit would be saved twice.
    #[test]
    fn the_same_call_finds_its_job_until_the_answer_is_read() {
        let h = home("same");
        let job = new(make(&h, &call(0), "old"));
        assert_eq!(job.call().unwrap(), call(0));
        assert!(
            new(make(&h, &call(1), "old")).n > job.n,
            "another job of the same text is another job"
        );
        let again = |place: &str| match make(&h, &call(0), place) {
            Made::Same { job, older } => (job.n, older),
            Made::New(f) => panic!("j{} is a second job for one call", f.n),
        };
        assert_eq!(again("old"), (job.n, false));
        fs::write(job.path("saved.rbxl"), "old and ours").unwrap();
        assert_eq!(
            again("old and ours"),
            (job.n, false),
            "its own save is no change by somebody else"
        );
        assert_eq!(again("somebody's"), (job.n, true));
        h.read(&job);
        assert!(new(make(&h, &call(0), "somebody's")).n > job.n);
        assert_eq!(
            fs::read_dir(h.dir.join("jobs")).unwrap().count(),
            3,
            "calls that found a job leave no folder"
        );
        fs::remove_dir_all(h.dir).unwrap();
    }

    /// Red when the promise is not made good: the call died between its name and its promise, the next one would wait for ever.
    #[test]
    fn a_call_that_died_before_its_promise_is_made_good_by_the_next() {
        let h = home("promise");
        let job = new(make(&h, &call(0), "old"));
        h.off_the_line(job.n);
        assert_eq!(h.waiting(), vec![]);
        make(&h, &call(0), "old");
        assert_eq!(h.waiting(), vec![job.clone()]);
        fs::write(job.path("answer.json"), "{}").unwrap();
        assert_eq!(
            h.waiting(),
            vec![],
            "a job with an answer is never played again"
        );
        assert!(!h.dir.join("line").join(job.n.to_string()).exists());
        fs::remove_dir_all(h.dir).unwrap();
    }

    #[test]
    fn twenty_equal_calls_at_one_moment_are_one_job() {
        let h = home("twenty");
        let made: Vec<Made> = std::thread::scope(|s| {
            let all: Vec<_> = (0..20)
                .map(|_| s.spawn(|| make(&h, &call(0), "old")))
                .collect();
            all.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert_eq!(made.iter().filter(|m| matches!(m, Made::New(_))).count(), 1);
        assert_eq!(h.waiting().len(), 1);
        fs::remove_dir_all(h.dir).unwrap();
    }

    #[test]
    fn each_beginning_leaves_a_letter() {
        let h = home("letters");
        let job = new(make(&h, &call(0), "old"));
        assert_eq!(
            (
                job.tries(),
                job.begin().unwrap(),
                job.begin().unwrap(),
                job.tries()
            ),
            (0, 1, 2, 2)
        );
        fs::remove_dir_all(h.dir).unwrap();
    }
}
