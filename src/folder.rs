//! A job on the disk: what lies where, and the few moves that change it. The call (`main.rs`) makes a folder, the hub
//! plays it, whoever wants to know something opens it. The layout stands in `docs/DESIGN.md`, "The folders".
//!
//! The one idea: each move is one move of the file system (a folder made, a link made, a letter added), so whoever dies,
//! and whenever, the disk says one clear thing: `line/812` is there = job 812 will be played; `answer.json` is there = it is over.
//! And `same/<key>` is there = an agent has asked this and has not read the answer: the same call again finds that job (F198).

use crate::answer::{Answer, Verdict};
use crate::win;
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Read, Seek, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// kit's own folder: `KIT_HOME`, else `%LOCALAPPDATA%/kit-jobs` (`kit` is the folder of the tool before this one). One hub works in each.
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
    /// How many jobs the whole call has: they share the room of its answer.
    pub jobs: usize,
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
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis() as u64)
}

impl Home {
    pub fn open() -> Result<Home, String> {
        let own = std::env::var_os("KIT_HOME").filter(|d| !d.is_empty()).map(PathBuf::from);
        let local = || std::env::var_os("LOCALAPPDATA").map(|d| Path::new(&d).join("kit-jobs"));
        let dir = own.or_else(local);
        let dir = dir.ok_or("neither KIT_HOME nor LOCALAPPDATA is set, so kit has no folder")?;
        // The hub works in another folder than the call that starts it.
        Home::at(std::path::absolute(&dir).map_err(|e| format!("{}: {e}", dir.display()))?)
    }

    pub fn at(dir: PathBuf) -> Result<Home, String> {
        for part in ["line", "same", "jobs", "days", "copies", "studio"] {
            fs::create_dir_all(dir.join(part))
                .map_err(|e| format!("{} can not be made: {e}", dir.join(part).display()))?;
        }
        Ok(Home { dir })
    }

    /// Makes the promise: `job` is a `new_folder` that holds the copies already. Is this the same call again, it goes.
    /// Dies the call before this, there is no job.
    pub fn make(&self, call: &Call, job: &Folder) -> Result<Made, String> {
        let made = self.put(call, job).map_err(|e| format!("{}: {e}", job.dir.display()));
        if !matches!(made, Ok(Made::New(_))) {
            let _ = fs::remove_dir_all(&job.dir);
        }
        made
    }

    fn put(&self, call: &Call, job: &Folder) -> io::Result<Made> {
        fs::write(job.path("job.luau"), &call.text)?;
        fs::write(job.path("call.json"), call.to_json(job.n).to_string())?;
        let key = self.dir.join("same").join(call.key());
        let (mut since, mut last) = (Instant::now(), None);
        let same = |old: Folder| {
            let same = |name: &str| alike(&job.path(&call.copy), &old.path(name)).unwrap_or(false);
            let older = !same(&call.copy) && !same(&call.saved());
            Ok(Made::Same { job: old, older })
        };
        loop {
            let lock = self.same_lock();
            // Its answer was printed after this call had begun: then this is no new wish, it only came late.
            let read = key.with_extension("read");
            let began = UNIX_EPOCH + Duration::from_millis(call.sent);
            if win::changed(&read).is_ok_and(|at| at > began)
                && let Some(old) = fs::read(&read).ok().and_then(|b| self.job(number_in(&b)?))
            {
                drop(lock);
                return same(old);
            }
            // A link to call.json is there at once, whole, and only if nobody was quicker.
            match fs::hard_link(job.path("call.json"), &key) {
                Ok(()) => {
                    self.promise(job)?;
                    return Ok(Made::New(job.clone()));
                }
                // Windows also says no for a moment, while another program looks at the file.
                Err(e) if since.elapsed() > Duration::from_secs(4) => return Err(e),
                Err(_) => {}
            }
            drop(lock);
            let there = fs::read(&key).ok();
            let n = there.as_ref().and_then(|b| number_in(b));
            if there != last {
                (since, last) = (Instant::now(), there.clone());
            }
            if let Some(old) = n.and_then(|n| self.job(n)) {
                self.on_the_line(&old)?; // that call may have died just before
                return same(old);
            }
            if let Some(dead) = there
                && (n.is_some() || since.elapsed() > Duration::from_secs(2))
            {
                self.take_key(&key, &self.dir.join("dead"), &dead); // its folder went after three days, or it is half a file
            }
            std::thread::sleep(Duration::from_millis(1)); // read in this very moment: ours goes in now
        }
    }

    fn promise(&self, job: &Folder) -> io::Result<()> {
        fs::write(self.dir.join("line").join(job.n.to_string()), "")
    }

    /// The promise once more, if it is gone and there is no answer.
    pub fn on_the_line(&self, job: &Folder) -> io::Result<()> {
        let there = self.dir.join("line").join(job.n.to_string()).exists();
        if there || job.has("answer.json") { Ok(()) } else { self.promise(job) }
    }

    /// The answer of this job has been printed: the same call, begun after this, is a new job.
    pub fn read(&self, job: &Folder) {
        let (Ok(call), Ok(its)) = (job.call(), fs::read(job.path("call.json"))) else { return };
        let key = self.dir.join("same").join(call.key());
        self.take_key(&key, &key.with_extension("read"), &its);
    }

    /// Takes a key out of `same/` if it is still the one with these bytes. One after the other, else a slow one takes the key that a quick one has just made.
    fn take_key(&self, key: &Path, to: &Path, its: &[u8]) {
        let (_lock, end) = (self.same_lock(), Instant::now() + Duration::from_secs(2));
        while fs::read(key).is_ok_and(|b| b == its)
            && fs::rename(key, to).is_err()
            && Instant::now() < end
        {
            std::thread::sleep(Duration::from_millis(5)); // somebody looks at it
        }
    }

    /// Two seconds at most: one of ours that stands still shall not stop the others.
    fn same_lock(&self) -> Option<fs::File> {
        let lock = win::lock_file(&self.dir.join("same.lock")).ok()?;
        let end = Instant::now() + Duration::from_secs(2);
        while lock.try_lock().is_err() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(1));
        }
        Some(lock)
    }

    /// The numbers in `line/`, the oldest first.
    pub fn line(&self) -> Vec<u32> {
        let names = fs::read_dir(self.dir.join("line")).into_iter().flatten().flatten();
        let mut all: Vec<u32> =
            names.filter_map(|f| f.file_name().to_str()?.parse().ok()).collect();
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
        let names = fs::read_dir(self.dir.join("jobs")).into_iter().flatten().flatten();
        let numbers = names.filter_map(|f| f.file_name().to_str()?.parse().ok());
        numbers.max().unwrap_or(0)
    }

    /// The first free number. `last` is only a hint: `create_dir` decides, so two calls never get one number.
    pub fn new_folder(&self) -> Result<Folder, String> {
        let (jobs, last) = (self.dir.join("jobs"), self.dir.join("last"));
        let hint = fs::read_to_string(&last).ok().and_then(|t| t.parse::<u32>().ok());
        let (mut n, mut refused) = (hint.unwrap_or_else(|| self.highest()) + 1, 0);
        loop {
            let dir = jobs.join(n.to_string());
            match fs::create_dir(&dir) {
                Ok(()) => {
                    let _ = fs::write(&last, n.to_string());
                    return Ok(Folder { dir, n });
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => n += 1,
                // Somebody takes the folder of this number away in this moment: the next one.
                Err(_) if refused < 100 => (n, refused) = (n + 1, refused + 1),
                Err(e) => return Err(format!("{} can not be made: {e}", dir.display())),
            }
        }
    }

    /// Takes away what is of no more use. Jobs three days after their answer; and while all jobs together hold more than `most` bytes or
    /// `tight` says yes, the oldest from an hour on. Never one that waits, asks the owner, is in `held`, or that a waiting one goes on with.
    pub fn sweep(&self, held: &[u32], most: u64, tight: impl Fn() -> bool) {
        let (line, mut used) = (self.line(), held.to_vec());
        for n in line.iter().chain(held) {
            used.push(*n);
            let mut call = self.job(*n).and_then(|j| j.call().ok());
            while let Some(old) = call.and_then(|c| self.job(c.after?)) {
                used.push(old.n);
                call = old.call().ok();
            }
        }
        used.push(self.highest()); // so that no number is given twice
        // Nobody has read their answers: the same call may still come for them.
        let keys = fs::read_dir(self.dir.join("same")).into_iter().flatten().flatten();
        let keys = keys.map(|k| k.path()).filter(|k| k.extension().is_none());
        let unread: Vec<u32> = keys.filter_map(|k| number_in(&fs::read(k).ok()?)).collect();
        let names = fs::read_dir(self.dir.join("jobs")).into_iter().flatten().flatten();
        let all = names.filter_map(|d| self.job(d.file_name().to_str()?.parse().ok()?));
        let age = |f: &Path| f.metadata().ok()?.modified().ok()?.elapsed().ok();
        let mut all: Vec<_> = all
            .map(|j| {
                let files = fs::read_dir(&j.dir).into_iter().flatten().flatten();
                let size: u64 = files.map(|f| win::size(&f.path())).sum();
                // One without an answer that does not wait: its call died before the promise.
                (age(&j.path("answer.json")).or(age(&j.dir)).unwrap_or_default(), size, j)
            })
            .collect();
        all.sort_by_key(|(age, ..)| std::cmp::Reverse(*age));
        let mut sum: u64 = all.iter().map(|(_, size, _)| size).sum();
        let hour = Duration::from_secs(3600);
        for (age, size, job) in all {
            let free = !used.contains(&job.n) && !(job.has("asks") && !job.has("answer.json"));
            let small = !unread.contains(&job.n) && age > hour && (sum > most || tight());
            if free && (age > 72 * hour || small) {
                let _ = fs::remove_dir_all(&job.dir);
                sum -= size;
            }
        }
        for key in fs::read_dir(self.dir.join("same")).into_iter().flatten().flatten() {
            let Ok(there) = fs::read(key.path()) else { continue };
            if number_in(&there).is_none_or(|n| self.job(n).is_none()) {
                self.take_key(&key.path(), &self.dir.join("dead"), &there);
            }
        }
        // A copy that a job holds as well costs nothing.
        for copy in fs::read_dir(self.dir.join("copies")).into_iter().flatten().flatten() {
            if copy.metadata().is_ok_and(|m| win::size(&copy.path()) == m.len()) {
                let _ = fs::remove_file(copy.path());
            }
        }
    }

    /// Copies a file somebody else may be saving right now: nobody can write into it while we read, so the copy is whole. Is it held by a
    /// writer, it is asked again for five seconds. Nobody ever writes into a copy, so two of the same bytes are one file with two names.
    pub fn copy(&self, from: &Path, to: &Path) -> Result<(), String> {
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
        // The name of a copy says which state of which file it holds. Its time says that nobody has written into it since.
        let last = stamp(&f).map(|stamp| self.dir.join("copies").join(stamp));
        let written = f.metadata().and_then(|m| m.modified());
        if let Some(last) = &last
            && let (Ok(copy), Ok(written)) = (last.metadata(), &written)
            && copy.modified().is_ok_and(|at| at == *written)
            && fs::hard_link(last, to).is_ok()
        {
            return Ok(());
        }
        let made = fs::File::create_new(to).and_then(|mut out| {
            io::copy(&mut f, &mut out)?;
            out.set_modified(written?)
        });
        made.map_err(|e| format!("{} to {}: {e}", from.display(), to.display()))?;
        if let Some(last) = last {
            let _ = fs::remove_file(&last);
            let _ = fs::hard_link(to, last);
        }
        Ok(())
    }
}

/// The same stamp: the same file with the same bytes (F156). `None`: changed less than a second ago, or its drive can not say.
/// Only for a file that nobody can write into right now.
fn stamp(file: &fs::File) -> Option<String> {
    let at = win::changed_at(file).ok().filter(|at| *at > UNIX_EPOCH)?;
    let old = at.elapsed().is_ok_and(|age| age > Duration::from_secs(1));
    let ((drive, n), size) = (win::number(file)?, file.metadata().ok()?.len());
    let at = at.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    old.then(|| format!("{drive:x}-{n:x}-{size:x}-{at:x}"))
}

/// Was this copy of ours made from exactly what lies in `from` now? `false`: it may be, look at the bytes.
pub fn copied(home: &Home, copy: &fs::File, from: &fs::File) -> bool {
    let last = stamp(from).and_then(|s| fs::File::open(home.dir.join("copies").join(s)).ok());
    last.is_some_and(|last| one_file(&last, copy))
}
fn one_file(a: &fs::File, b: &fs::File) -> bool {
    win::number(a).is_some_and(|a| win::number(b) == Some(a))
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
            &read_ours(&self.path("call.json")).map_err(|e| bad(e.to_string()))?,
        )
        .map_err(|e| bad(e.to_string()))?;
        let text = read_ours(&self.path("job.luau")).map_err(|e| bad(e.to_string()))?;
        let text = String::from_utf8(text).map_err(|e| bad(e.to_string()))?;
        Call::from_json(&v, text).ok_or_else(|| bad("a field is missing".into()))
    }

    /// Before the first part runs: one letter more. Gives how often this job has begun now, this time counted.
    pub fn begin(&self) -> io::Result<usize> {
        let mut f = OpenOptions::new().append(true).create(true).open(self.path("tries"))?;
        f.write_all(b"x")?;
        Ok(f.metadata()?.len() as usize)
    }

    pub fn tries(&self) -> usize {
        fs::metadata(self.path("tries")).map_or(0, |m| m.len() as usize)
    }

    /// The end of a job that saves nothing. The first answer stands: `false` when there was one already.
    pub fn end(&self, answer: &Answer) -> io::Result<bool> {
        let whole =
            self.path(&format!("answer.{}.{:?}", std::process::id(), std::thread::current().id()));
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

    /// One that is there and can not be read is an answer, too: nobody shall wait for it for ever, and nobody play the job again.
    pub fn answer(&self) -> Option<Answer> {
        let (file, end) = (self.path("answer.json"), Instant::now() + Duration::from_secs(1));
        loop {
            let bytes = match read_ours(&file) {
                Err(e) if e.kind() == ErrorKind::NotFound => return None,
                Err(e) if win::is_shut(&e) => return None, // it is not broken: whoever holds it lets go some time
                other => other.unwrap_or_default(),
            };
            if let Some(a) = serde_json::from_slice(&bytes).ok().and_then(|v| Answer::from_json(&v))
            {
                return Some(a);
            }
            if Instant::now() > end {
                return Some(Answer::short(
                    Verdict::Broken,
                    format!("the answer is there, but {} can not be read", file.display()),
                ));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// A file with a meaning: `stop`, or `once` and in it what may have gone out. On the disk itself when this returns.
    pub fn mark(&self, name: &str, text: &str) -> io::Result<()> {
        let mut file = fs::File::create(self.path(name))?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
    }

    /// What may have gone out, in words: the lines of `once`. Can it not be read, it has happened all the same.
    pub fn once(&self) -> Option<String> {
        match fs::read(self.path("once")) {
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => Some(format!("what it was can not be read: {e}")),
            Ok(text) => Some(String::from_utf8_lossy(&text).trim().replace('\n', "; ")),
        }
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
        json!({"job": n, "chat": self.chat, "cwd": self.cwd, "what": self.what, "nth_place": self.nth_place, "nth_job": self.nth_job, "jobs": self.jobs,
               "place": self.place, "copy": self.copy, "saves": saves, "title": self.title, "after": self.after, "sent": self.sent})
    }

    fn from_json(v: &Value, text: String) -> Option<Call> {
        let word = |k: &str| Some(v[k].as_str()?.to_string());
        let mut saves = Vec::new();
        for w in v["saves"].as_array()? {
            let path = |k: &str| w[k].as_str().map(PathBuf::from);
            saves.push(Write { to: path("to")?, old: path("old"), new: path("new") });
        }
        Some(Call {
            chat: word("chat")?,
            cwd: word("cwd")?.into(),
            what: word("what")?,
            nth_place: v["nth_place"].as_u64()? as usize,
            nth_job: v["nth_job"].as_u64()? as usize,
            jobs: v["jobs"].as_u64().unwrap_or(1) as usize,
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

/// Another program may have a file of ours in its hand, a virus scanner or a backup: asked again for five seconds.
fn read_ours(file: &Path) -> io::Result<Vec<u8>> {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        match fs::read(file) {
            Err(e) if win::is_shut(&e) && Instant::now() < end => {
                std::thread::sleep(Duration::from_millis(20));
            }
            other => return other,
        }
    }
}

fn number_in(key: &[u8]) -> Option<u32> {
    let v: Value = serde_json::from_slice(key).ok()?;
    v["job"].as_u64()?.try_into().ok()
}

/// The same bytes? Another size answers at once, 19 MB take about 10 ms.
pub fn alike(a: &Path, b: &Path) -> io::Result<bool> {
    same_bytes(&fs::File::open(a)?, &fs::File::open(b)?)
}
pub fn same_bytes(mut a: &fs::File, mut b: &fs::File) -> io::Result<bool> {
    if one_file(a, b) {
        return Ok(true);
    }
    let mut left = a.metadata()?.len();
    if left != b.metadata()?.len() {
        return Ok(false);
    }
    a.rewind()?;
    b.rewind()?;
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
        let job = h.new_folder().unwrap();
        fs::write(job.path("place.rbxl"), place).unwrap();
        h.make(c, &job).unwrap()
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
        assert!(new(make(&h, &Call { sent: now_ms() + 20, ..call(0) }, "somebody's")).n > job.n);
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
        assert_eq!(h.waiting(), vec![], "a job with an answer is never played again");
        assert!(!h.dir.join("line").join(job.n.to_string()).exists());
        fs::remove_dir_all(h.dir).unwrap();
    }

    #[test]
    fn twenty_equal_calls_at_one_moment_are_one_job() {
        let h = home("twenty");
        let made: Vec<Made> = std::thread::scope(|s| {
            let all: Vec<_> = (0..20).map(|_| s.spawn(|| make(&h, &call(0), "old"))).collect();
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
            (job.tries(), job.begin().unwrap(), job.begin().unwrap(), job.tries()),
            (0, 1, 2, 2)
        );
        fs::remove_dir_all(h.dir).unwrap();
    }

    #[test]
    fn a_full_disk_costs_only_old_jobs_that_nobody_needs() {
        let h = home("sweep");
        let ago = |minutes: u64| SystemTime::now() - Duration::from_secs(minutes * 60);
        let job = |text: String, after, old: u64| {
            let f = new(make(&h, &Call { text, after, ..call(0) }, &"x".repeat(1000)));
            if old > 0 {
                f.end(&Answer::short(Verdict::Ok, "")).unwrap();
                h.off_the_line(f.n);
                let file = OpenOptions::new().write(true).open(f.path("answer.json")).unwrap();
                file.set_modified(ago(old)).unwrap();
                if f.call().unwrap().text != "unread" {
                    h.read(&f);
                }
            }
            f.n
        };
        // Copies of the same bytes are one file only when `Home::copy` makes them, so each job here takes its 1000 bytes and some more
        let old: Vec<u32> = (0..30).map(|i| job(format!("{i}"), None, 60 * (40 - i))).collect();
        let young = job("young".into(), None, 50);
        let unread = job("unread".into(), None, 45 * 60);
        let base = job("base".into(), None, 90 * 60);
        let held = job("held".into(), Some(base), 80 * 60);
        let first = job("first".into(), None, 90 * 60);
        let waits = job("waits".into(), Some(first), 0);
        let there = || (1..=h.highest()).filter(|n| h.job(*n).is_some()).collect::<Vec<_>>();
        let sum = |all: &[u32]| {
            all.iter()
                .flat_map(|n| fs::read_dir(&h.job(*n).unwrap().dir).unwrap())
                .map(|f| win::size(&f.unwrap().path()))
                .sum::<u64>()
        };
        let keep: Vec<u32> =
            old[20..].iter().copied().chain([young, unread, base, held, first, waits]).collect();
        h.sweep(&[held], sum(&keep), || false);
        assert_eq!(there(), keep, "the oldest twenty and nobody else");
        h.sweep(&[held], u64::MAX, || true);
        assert_eq!(there(), [young, unread, base, held, first, waits], "the last hour stays");
        h.sweep(&[], u64::MAX, || false);
        assert_eq!(
            there(),
            [young, unread, first, waits],
            "after three days a game nobody holds goes, too"
        );
        assert_eq!(
            fs::read_dir(h.dir.join("same")).unwrap().count(),
            4,
            "one key for each job that is left"
        );
    }

    #[test]
    fn what_can_not_be_read_is_never_played_again() {
        let h = home("unread");
        let job = new(make(&h, &call(0), "old"));
        assert_eq!((job.once(), job.answer()), (None, None));
        fs::create_dir(job.path("once")).unwrap(); // to read a folder is refused
        assert!(job.once().unwrap().contains("can not be read"));
        fs::write(job.path("answer.json"), "{\"verdict\":").unwrap();
        let answer = job.answer().unwrap();
        assert!(
            answer.verdict == Verdict::Broken && answer.why.contains("answer.json"),
            "{}",
            answer.why
        );
    }

    #[test]
    fn many_calls_that_find_a_dead_key_still_make_one_job() {
        for text in ["{\"job\":7777}", "half a line"] {
            let h = home("dead");
            fs::write(h.dir.join("same").join(call(0).key()), text).unwrap();
            let all: Vec<u32> = std::thread::scope(|s| {
                let all: Vec<_> = (0..12).map(|_| s.spawn(|| make(&h, &call(0), "old"))).collect();
                let n = |m| match m {
                    Made::New(job) | Made::Same { job, .. } => job.n,
                };
                all.into_iter().map(|t| n(t.join().unwrap())).collect()
            });
            assert!(all.iter().all(|n| *n == all[0]), "{text}: {all:?}");
            assert_eq!(h.line(), [all[0]]);
        }
    }

    #[test]
    fn the_same_call_that_came_before_the_answer_was_read_is_no_new_job() {
        let h = home("late");
        let sent = |at: u64| Call { sent: at, ..call(0) };
        let Made::New(job) = make(&h, &sent(now_ms()), "old") else { panic!() };
        job.end(&Answer::short(Verdict::Ok, "")).unwrap();
        let before = now_ms();
        std::thread::sleep(Duration::from_millis(40)); // it begins, and copies its place
        h.read(&job);
        std::thread::sleep(Duration::from_millis(40));
        assert!(
            matches!(make(&h, &sent(before), "old"), Made::Same { job: j, .. } if j.n == job.n)
        );
        assert!(
            matches!(make(&h, &sent(now_ms()), "old"), Made::New(_)),
            "asked after it was read"
        );
    }

    #[test]
    fn a_copy_is_whole_and_costs_the_disk_once() {
        let h = home("copy");
        let from = h.dir.join("Town.rbxl");
        let copy = |name: &str| {
            let to = h.dir.join(name);
            h.copy(&from, &to).unwrap();
            (fs::read_to_string(&to).unwrap(), win::size(&to))
        };
        let known = |name: &str| {
            let open = |f: &Path| fs::File::open(f).unwrap();
            copied(&h, &open(&h.dir.join(name)), &open(&from))
        };
        let old = || std::thread::sleep(Duration::from_millis(1100)); // a file changed a moment ago is always read
        fs::write(&from, "one").unwrap();
        old();
        let written = fs::metadata(&from).unwrap().modified().unwrap();
        assert_eq!(copy("a"), ("one".into(), 1), "the next call can have it, so half of it each");
        assert_eq!(copy("b"), ("one".into(), 1), "3 bytes with three names");
        assert!(known("b"));
        // Somebody else's bytes, of the same size and with the same time of writing.
        fs::write(&from, "two").unwrap();
        fs::File::options().write(true).open(&from).unwrap().set_modified(written).unwrap();
        assert!(!known("b"));
        assert_eq!(copy("c").0, "two");
        old();
        assert!(!known("c"));
        assert_eq!(copy("d").0, "two");
        assert!(known("d"));
        // An agent has written into our copy.
        fs::write(h.dir.join("d"), "bad").unwrap();
        assert_eq!(copy("e").0, "two");
    }
}
