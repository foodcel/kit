//! A job on the disk: what lies where, and the few moves that change it. The call (`main.rs`) makes a folder, the hub
//! plays it, whoever wants to know something opens it. The layout stands in `docs/DESIGN.md`, "The folders".
//!
//! The one idea: each move is one move of the file system (a folder made, a link made, a letter added), so whoever dies,
//! and whenever, the disk says one clear thing: `line/812` is there = job 812 will be played; `answer.json` is there = it is over.
//! And `same/<key>` is there = an agent has asked this and has not read the answer: the same call again finds that job (F198).

use crate::answer::{Answer, Verdict};
use crate::win;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt::Display;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// kit's own folder: `KIT_HOME`, else `%LOCALAPPDATA%/kit-jobs` (`kit` is the folder of the tool before this one). One hub works in each.
#[derive(Clone, Debug)]
pub struct Home {
    pub dir: PathBuf,
}

/// `jobs/812`.
#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub dir: PathBuf,
    pub n: u32,
}

/// What a call says about one of its jobs. Goes into `call.json`, the text into `job.luau`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Call {
    /// The job's number.
    pub job: u32,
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
    #[serde(skip)]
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
    /// The stamp of `place` when it was copied (`raw_stamp`), so `kit do j812` can use `place` again once `copy` is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stamp: Option<String>,
    /// When, in milliseconds.
    pub sent: u64,
}

/// A file the job changes at its end. `old` and `new` are names in the job's folder, or whole paths.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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

/// Another program may have a file of ours in its hand, a virus scanner or a backup: asked again for so many seconds, as long as `held` says so.
pub fn patient<T>(
    seconds: u64,
    held: impl Fn(&io::Error) -> bool,
    mut act: impl FnMut() -> io::Result<T>,
) -> io::Result<T> {
    let end = Instant::now() + Duration::from_secs(seconds);
    loop {
        match act() {
            Err(e) if held(&e) && Instant::now() < end => {
                std::thread::sleep(Duration::from_millis(1));
            }
            other => return other,
        }
    }
}
fn read_ours(file: &Path) -> io::Result<Vec<u8>> {
    patient(5, win::is_shut, || fs::read(file))
}

pub fn read_answer(file: &Path) -> io::Result<Answer> {
    Ok(serde_json::from_slice(&read_ours(file)?)?)
}

/// An error in words: which file, and what is wrong with it.
pub fn at<E: Display>(file: &Path) -> impl Fn(E) -> String {
    move |e| format!("{}: {e}", file.display())
}

/// By name.
pub fn list(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<_> =
        fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).collect();
    all.sort_unstable();
    all
}

/// Puts `text` behind what stands there, in one write: two threads do not mix.
pub fn append(file: &Path, text: &str) -> io::Result<()> {
    File::options().append(true).create(true).open(file)?.write_all(text.as_bytes())
}

impl Home {
    pub fn open() -> Result<Home, String> {
        let own = std::env::var_os("KIT_HOME").filter(|d| !d.is_empty()).map(PathBuf::from);
        let local = || std::env::var_os("LOCALAPPDATA").map(|d| Path::new(&d).join("kit-jobs"));
        let dir = own.or_else(local);
        let dir = dir.ok_or("neither KIT_HOME nor LOCALAPPDATA is set, so kit has no folder")?;
        // The hub works in another folder than the call that starts it.
        Home::at(std::path::absolute(&dir).map_err(at(&dir))?)
    }

    pub fn at(dir: PathBuf) -> Result<Home, String> {
        for part in ["line", "same", "jobs", "days", "copies", "studio"] {
            let part = dir.join(part);
            fs::create_dir_all(&part).map_err(at(&part))?;
        }
        Ok(Home { dir })
    }

    /// Makes the promise: `job` is a `new_folder` that holds the copies already. Is this the same call again, it goes.
    /// Dies the call before this, there is no job.
    pub fn make(&self, call: &Call, job: &Folder) -> Result<Made, String> {
        let made = self.put(call, job).map_err(at(&job.dir));
        if !matches!(made, Ok(Made::New(_))) {
            let _ = fs::remove_dir_all(&job.dir);
        }
        made
    }

    fn put(&self, call: &Call, job: &Folder) -> io::Result<Made> {
        fs::write(job.path("job.luau"), &call.text)?;
        let own = Call { job: job.n, ..call.clone() };
        fs::write(job.path("call.json"), serde_json::to_string(&own)?)?;
        let key = self.dir.join("same").join(call.key());
        let (read, began) = (key.with_extension("read"), Duration::from_millis(call.sent));
        let its = |key: &Path| match fs::read(key) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            other => other.map(|b| number_in(&b).and_then(|n| self.job(n))),
        };
        let known = patient(
            4,
            |_| true,
            || {
                let lock = self.same_lock(2);
                // Its answer was printed after this call had begun: then this is no new wish, it only came late.
                if win::changed(&read).is_ok_and(|at| at > UNIX_EPOCH + began)
                    && let Some(old) = its(&read)?
                {
                    return Ok(Some(old));
                }
                // A link to call.json is there at once, whole, and only if nobody was quicker.
                let linked = fs::hard_link(job.path("call.json"), &key);
                if linked.is_ok() {
                    return Ok(None);
                }
                if let Some(old) = its(&key)? {
                    self.on_the_line(&old)?; // that call may have died just before
                    return Ok(Some(old));
                }
                // Its job went after three days, or a power cut has emptied it: away with it, and once more.
                if lock.is_none() {
                    let why = "an old call like this one is in the way and can not be taken away now, so this is no job yet: send it again";
                    return Err(io::Error::other(why));
                }
                let _ = fs::rename(&key, self.dir.join("dead"));
                linked.map(|()| None)
            },
        )?;
        let Some(old) = known else {
            self.on_the_line(job)?;
            return Ok(Made::New(job.clone()));
        };
        let same = |name: &str| alike(&job.path(&call.copy), &old.path(name)).unwrap_or(false);
        let older = !same(&call.copy) && !same(&call.saved());
        Ok(Made::Same { job: old, older })
    }

    /// The promise, as long as there is no answer.
    pub fn on_the_line(&self, job: &Folder) -> io::Result<()> {
        let line = self.dir.join("line").join(job.n.to_string());
        if line.exists() || job.has("answer.json") { Ok(()) } else { fs::write(line, "") }
    }

    /// The answer of this job has been printed: the same call, begun after this, is a new job.
    pub fn read(&self, job: &Folder) {
        let (Ok(call), Ok(its)) = (job.call(), fs::read(job.path("call.json"))) else { return };
        let key = self.dir.join("same").join(call.key());
        self.take_key(&key, &key.with_extension("read"), &its);
    }

    /// Takes a key out of `same/` if it is still the one with these bytes. One after the other, else a slow one takes the key that a quick one has just made.
    fn take_key(&self, key: &Path, to: &Path, its: &[u8]) {
        let Some(_lock) = self.same_lock(10) else { return };
        let still = || fs::read(key).is_ok_and(|b| b == its);
        let _ = patient(2, |_| true, || if still() { fs::rename(key, to) } else { Ok(()) });
    }

    /// Some seconds at most: one of ours that stands still shall not stop the others. But without it nobody takes a key away.
    fn same_lock(&self, seconds: u64) -> Option<File> {
        let lock = win::lock_file(&self.dir.join("same.lock")).ok()?;
        patient(seconds, |_| true, || Ok(lock.try_lock()?)).ok().map(|()| lock)
    }

    /// The numbers in `line/` or `jobs/`, the oldest first.
    fn numbers(&self, of: &str) -> Vec<u32> {
        let names = list(&self.dir.join(of)).into_iter();
        let mut all: Vec<u32> =
            names.filter_map(|f| f.file_name()?.to_str()?.parse().ok()).collect();
        all.sort_unstable();
        all
    }
    pub fn line(&self) -> Vec<u32> {
        self.numbers("line")
    }
    pub fn highest(&self) -> u32 {
        self.numbers("jobs").pop().unwrap_or(0)
    }

    /// The job, if it has no answer yet. Has it one, or is it gone, only its line was left: that goes.
    pub fn waits(&self, n: u32) -> Option<Folder> {
        let job = self.job(n).filter(|j| !j.has("answer.json"));
        if job.is_none() {
            self.off_the_line(n);
        }
        job
    }

    /// All jobs without an answer, the oldest first.
    pub fn waiting(&self) -> Vec<Folder> {
        self.line().into_iter().filter_map(|n| self.waits(n)).collect()
    }

    pub fn off_the_line(&self, n: u32) {
        let _ = fs::remove_file(self.dir.join("line").join(n.to_string()));
    }

    pub fn job(&self, n: u32) -> Option<Folder> {
        let dir = self.dir.join("jobs").join(n.to_string());
        dir.is_dir().then_some(Folder { dir, n })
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

    /// Takes away what is of no more use. Of a finished, read job that saved nothing the place copy goes after an hour; the folder stays
    /// three days, or sooner while all jobs together hold more than `most` bytes or `tight` says yes (never younger than an hour).
    /// Never one that waits, asks the owner, is in `held`, or that a waiting one goes on with.
    pub fn sweep(&self, held: &[u32], most: u64, tight: impl Fn() -> bool) {
        let (mut in_use, mut at) = ([self.line(), held.to_vec()].concat(), 0);
        while let Some(n) = in_use.get(at).copied() {
            in_use.extend(self.job(n).and_then(|j| j.call().ok()?.after));
            at += 1;
        }
        let (keys, dead) = (|| list(&self.dir.join("same")).into_iter(), self.dir.join("dead"));
        // Nobody has read their answers: the same call may still come for them.
        let unread = keys().filter(|k| k.extension().is_none());
        let unread: Vec<u32> = unread.filter_map(|k| number_in(&fs::read(k).ok()?)).collect();
        let age = |f: &Path| f.metadata().ok()?.modified().ok()?.elapsed().ok();
        let hour = Duration::from_secs(3600);
        let jobs: Vec<Folder> =
            self.numbers("jobs").into_iter().filter_map(|n| self.job(n)).collect();
        for job in &jobs {
            if !in_use.contains(&job.n)
                && !unread.contains(&job.n)
                && age(&job.path("answer.json")).is_some_and(|a| a > hour)
                && let Ok(c) = job.call()
                && c.saves.is_empty()
                && !job.has(&c.saved())
            {
                let copy = job.path(&c.copy);
                let _ = fs::remove_file(&copy);
                let _ = fs::remove_file(copy.with_extension("quiet.rbxl"));
            }
        }
        // A copy that a job holds as well costs nothing.
        let prune_copies = || {
            for copy in list(&self.dir.join("copies")) {
                if copy.metadata().is_ok_and(|m| win::size(&copy) == m.len()) {
                    let _ = fs::remove_file(copy);
                }
            }
        };
        prune_copies();
        let mut used = in_use;
        used.push(self.highest()); // so that no number is given twice
        let mut all: Vec<_> = jobs
            .into_iter()
            .map(|j| {
                let size: u64 = list(&j.dir).iter().map(|f| win::size(f)).sum();
                // One without an answer that does not wait: its call died before the promise.
                (age(&j.path("answer.json")).or(age(&j.dir)).unwrap_or_default(), size, j)
            })
            .collect();
        all.sort_by_key(|(age, ..)| std::cmp::Reverse(*age));
        let mut sum: u64 = all.iter().map(|(_, size, _)| size).sum();
        for (age, size, job) in all {
            let free = !used.contains(&job.n) && !(job.has("asks") && !job.has("answer.json"));
            let small = !unread.contains(&job.n) && age > hour && (sum > most || tight());
            if free && (age > 72 * hour || small) {
                let _ = fs::remove_dir_all(&job.dir);
                sum -= size;
            }
        }
        for key in keys() {
            let Ok(there) = fs::read(&key) else { continue };
            if number_in(&there).is_none_or(|n| self.job(n).is_none()) {
                self.take_key(&key, &dead, &there);
            }
        }
        prune_copies();
    }

    /// Copies a file somebody else may be saving right now: nobody can write into it while we read, so the copy is whole. Is it held by a
    /// writer, it is asked again for five seconds. Nobody ever writes into a copy, so two of the same bytes are one file with two names.
    /// Answers the source file's stamp (F156) if it was not just written.
    pub fn copy(&self, from: &Path, to: &Path) -> Result<Option<String>, String> {
        let there = |e: &io::Error| e.kind() != ErrorKind::NotFound;
        let mut f = patient(5, there, || win::open_unwritten(from))
            .map_err(|e| format!("{} can not be read: {e}", from.display()))?;
        let tag = stamp_after(&f, Duration::from_millis(60));
        // The name of a copy says which state of which file it holds. Its time says that nobody has written into it since.
        let last = stamp(&f).map(|stamp| self.dir.join("copies").join(stamp));
        let written = f.metadata().and_then(|m| m.modified());
        if let Some(last) = &last
            && let (Ok(copy), Ok(written)) = (last.metadata(), &written)
            && copy.modified().is_ok_and(|at| at == *written)
            && !emptied(last)
            && fs::hard_link(last, to).is_ok()
        {
            return Ok(tag);
        }
        let made = File::create_new(to).and_then(|mut out| {
            io::copy(&mut f, &mut out)?;
            out.set_modified(written?)
        });
        made.map_err(|e| format!("{} to {}: {e}", from.display(), to.display()))?;
        if let Some(last) = last {
            let _ = fs::remove_file(&last);
            let _ = fs::hard_link(to, last);
        }
        Ok(tag)
    }
}

/// The same stamp: the same file with the same bytes (F156). `None`: changed less than a second ago, or its drive can not say.
/// Only for a file that nobody can write into right now.
fn stamp(file: &File) -> Option<String> {
    stamp_after(file, Duration::from_secs(1))
}
fn stamp_after(file: &File, age: Duration) -> Option<String> {
    let at = win::changed_at(file).ok().filter(|at| *at > UNIX_EPOCH)?;
    at.elapsed().is_ok_and(|e| e > age).then(|| raw_stamp(file)).flatten()
}
pub fn raw_stamp(file: &File) -> Option<String> {
    let at = win::changed_at(file).ok().filter(|at| *at > UNIX_EPOCH)?;
    let ((drive, n), size) = (win::number(file)?, file.metadata().ok()?.len());
    let at = at.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    Some(format!("{drive:x}-{n:x}-{size:x}-{at:x}"))
}
/// Does `file` still lie there with exactly this `stamp` (F156)?
pub fn has_stamp(file: &Path, expected: Option<&str>) -> bool {
    let Some(expected) = expected else { return false };
    win::open_unwritten(file).ok().and_then(|f| raw_stamp(&f)).as_deref() == Some(expected)
}

/// Was this copy of ours made from exactly what lies in `from` now? `false`: it may be, look at the bytes.
pub fn copied(home: &Home, copy: &File, from: &File) -> bool {
    let last = stamp(from).and_then(|s| File::open(home.dir.join("copies").join(s)).ok());
    last.is_some_and(|last| one_file(&last, copy))
}
fn one_file(a: &File, b: &File) -> bool {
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
        let read = || {
            let call = serde_json::from_slice(&read_ours(&self.path("call.json"))?)?;
            let text = String::from_utf8(read_ours(&self.path("job.luau"))?);
            Ok(Call { text: text.map_err(io::Error::other)?, ..call })
        };
        read().map_err(at::<io::Error>(&self.dir))
    }

    /// Before the first part runs: one letter more.
    pub fn begin(&self) -> io::Result<()> {
        append(&self.path("tries"), "x")
    }

    pub fn tries(&self) -> usize {
        fs::metadata(self.path("tries")).map_or(0, |m| m.len() as usize)
    }

    /// The end of a job that saves nothing. The first answer stands: `false` when there was one already.
    pub fn end(&self, answer: &Answer) -> io::Result<bool> {
        let whole =
            self.path(&format!("answer.{}.{:?}", std::process::id(), std::thread::current().id()));
        fs::write(&whole, serde_json::to_vec(answer)?)?;
        // Held: a save is making its answer in this very moment. A few milliseconds, then it is there, or was given up.
        let made = patient(5, win::is_held, || fs::hard_link(&whole, self.path("answer.json")));
        let _ = fs::remove_file(whole);
        match made {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(false),
            other => other.map(|()| true),
        }
    }

    /// One that is there and can not be read is an answer, too: nobody shall wait for it for ever, and nobody play the job again.
    pub fn answer(&self) -> Option<Answer> {
        let file = self.path("answer.json");
        // Shut is not broken: whoever holds it lets go some time.
        let none = |e: &io::Error| e.kind() == ErrorKind::NotFound || win::is_shut(e);
        match patient(1, |e| !none(e), || read_answer(&file)) {
            Err(e) if none(&e) => None,
            Err(_) => {
                let why = format!("the answer is there, but {} can not be read", file.display());
                Some(Answer::short(Verdict::Broken, why))
            }
            ok => ok.ok(),
        }
    }

    /// A file with a meaning: `stop`, or `once` and in it what may have gone out. On the disk itself when this returns.
    pub fn mark(&self, name: &str, text: &str) -> io::Result<()> {
        let mut file = File::create(self.path(name))?;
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

    /// Names the promise in `same/`, by all that makes two calls the same one.
    /// On the disk, and read by later versions: never change it, or a call that is sent again after an update runs a second time.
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
}

fn number_in(key: &[u8]) -> Option<u32> {
    let v: Value = serde_json::from_slice(key).ok()?;
    v["job"].as_u64()?.try_into().ok()
}

/// The PC went down in the seconds after this file was written: its length is on the disk, its bytes, or the last of them, are zeros (F348).
/// Eight at one end: a .rbx archive that is whole ends with two.
pub fn emptied(file: &Path) -> bool {
    let zeros = |mut f: File| {
        let len = f.metadata()?.len();
        let mut end = vec![0; len.min(8) as usize];
        f.read_exact(&mut end)?;
        let first = end.iter().all(|b| *b == 0);
        f.seek(SeekFrom::End(-(end.len() as i64)))?;
        f.read_exact(&mut end)?;
        Ok(len > 0 && (first || end.iter().all(|b| *b == 0)))
    };
    File::open(file).and_then(zeros).unwrap_or(false)
}

/// All of it is on the disk when this comes back, whatever happens to the PC then: 3 ms for a small file.
pub fn flush(file: &Path) -> io::Result<()> {
    File::options().append(true).open(file)?.sync_all()
}

/// The same bytes? Another size answers at once, 19 MB take about 10 ms.
pub fn alike(a: &Path, b: &Path) -> io::Result<bool> {
    same_bytes(&File::open(a)?, &File::open(b)?)
}
pub fn same_bytes(mut a: &File, mut b: &File) -> io::Result<bool> {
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
pub mod tests {
    use super::*;

    pub fn home(name: &str) -> Home {
        let dir = std::env::temp_dir().join(format!("kit-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Home::at(dir).unwrap()
    }
    fn call(nth_job: usize) -> Call {
        let town = PathBuf::from("C:/maps/Town.rbxl");
        let (old, new) = (Some("place.rbxl".into()), Some("saved.rbxl".into()));
        Call {
            chat: "a".into(),
            cwd: "C:/maps".into(),
            what: "Town.rbxl".into(),
            nth_job,
            text: "return 1".into(),
            place: Some(town.clone()),
            copy: "place.rbxl".into(),
            saves: vec![Write { to: town, old, new }],
            title: "t".into(),
            ..Call::default()
        }
    }
    /// Red when it changes: see `key`.
    #[test]
    fn the_name_of_a_call_is_the_same_in_every_version() {
        assert_eq!(call(0).key(), "19dc105abbe52a45");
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
    fn wait(ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    /// Red when `same/` is left out: the edit would be saved twice.
    #[test]
    fn the_same_call_finds_its_job_until_the_answer_is_read() {
        let h = home("same");
        let job = new(make(&h, &call(0), "old"));
        assert_eq!(job.call().unwrap(), Call { job: job.n, ..call(0) });
        assert!(new(make(&h, &call(1), "old")).n > job.n, "another job of the same text");
        let again = |sent: u64, place: &str| match make(&h, &Call { sent, ..call(0) }, place) {
            Made::Same { job, older } => (job.n, older),
            Made::New(f) => (f.n, false),
        };
        assert_eq!(again(0, "old"), (job.n, false));
        fs::write(job.path("saved.rbxl"), "old and ours").unwrap();
        assert_eq!(again(0, "old and ours"), (job.n, false), "its own save is no change by others");
        assert_eq!(again(0, "somebody's"), (job.n, true));
        let before = now_ms();
        wait(40);
        h.read(&job);
        wait(40);
        assert_eq!(again(before, "old").0, job.n, "it had begun before the answer was read");
        assert!(again(now_ms(), "old").0 > job.n, "asked after it was read");
        assert_eq!(h.numbers("jobs").len(), 3, "calls that found a job leave no folder");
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
        assert!(h.line().is_empty());
    }

    /// With no key in the way, with one of a job that is gone, and with one that a power cut has cut short.
    #[test]
    fn equal_calls_at_one_moment_are_one_job() {
        for key in ["", "{\"job\":7777}", "half a line"] {
            let h = home("equal");
            if !key.is_empty() {
                fs::write(h.dir.join("same").join(call(0).key()), key).unwrap();
            }
            let made: Vec<(bool, u32)> = std::thread::scope(|s| {
                let one = || match make(&h, &call(0), "old") {
                    Made::New(job) => (true, job.n),
                    Made::Same { job, .. } => (false, job.n),
                };
                let all: Vec<_> = (0..20).map(|_| s.spawn(one)).collect();
                all.into_iter().map(|t| t.join().unwrap()).collect()
            });
            assert_eq!(made.iter().filter(|(new, _)| *new).count(), 1, "{key}: {made:?}");
            assert!(made.iter().all(|(_, n)| h.line() == [*n]), "{key}: {made:?}");
        }
    }

    /// Red when it is replaced: of many equal calls a slow one takes away the key that a quick one has just made, and one call is two jobs.
    #[test]
    fn without_the_lock_a_dead_key_stays() {
        let h = home("no-lock");
        fs::create_dir(h.dir.join("same.lock")).unwrap(); // nobody can open it as a file
        fs::write(h.dir.join("same").join(call(0).key()), "half a line").unwrap();
        let made = h.make(&call(0), &h.new_folder().unwrap());
        assert!(made.is_err_and(|why| why.contains("send it again")) && h.line().is_empty());
    }

    #[test]
    fn a_full_disk_costs_only_old_jobs_that_nobody_needs() {
        let h = home("sweep");
        // `old`: hours since its answer. 0: it has none.
        let job = |text: &str, after, old: f64| {
            let f = new(make(&h, &Call { text: text.into(), after, ..call(0) }, &"x".repeat(1000)));
            if old > 0.0 {
                f.end(&Answer::short(Verdict::Ok, "")).unwrap();
                h.off_the_line(f.n);
                let file = File::options().write(true).open(f.path("answer.json")).unwrap();
                let at = SystemTime::now() - Duration::from_secs_f64(old * 3600.0);
                file.set_modified(at).unwrap();
                if text != "unread" {
                    h.read(&f);
                }
            }
            f.n
        };
        let old = ["1", "2", "3", "4"].map(|t| job(t, None, 40.0 - f64::from(h.highest())));
        let (young, unread) = (job("young", None, 0.8), job("unread", None, 45.0));
        let base = job("base", None, 90.0);
        let held = job("held", Some(base), 80.0);
        let first = job("first", None, 90.0);
        let waits = job("waits", Some(first), 0.0);
        let needed = [young, unread, base, held, first, waits];
        let keep = [&old[2..], &needed].concat();
        let files = keep.iter().flat_map(|n| list(&h.job(*n).unwrap().dir));
        h.sweep(&[held], files.map(|f| win::size(&f)).sum(), || false);
        assert_eq!(h.numbers("jobs"), keep, "the oldest two and nobody else");
        h.sweep(&[held], u64::MAX, || true);
        assert_eq!(h.numbers("jobs"), needed, "the last hour stays");
        h.sweep(&[], u64::MAX, || false);
        let left = [young, unread, first, waits];
        assert_eq!(h.numbers("jobs"), left, "after three days a game nobody holds goes, too");
        assert_eq!(list(&h.dir.join("same")).len(), 4, "one key for each job that is left");
    }

    /// Red when a finished non-saving job keeps its place copy past an hour, or when a saving, held, unread, young or waiting-source job loses its copy.
    #[test]
    fn a_non_saving_job_loses_its_place_copy_after_an_hour() {
        let h = home("sweep-places");
        let add = |text: &str, saves: bool, after: Option<u32>, hours: f64, read: bool| {
            let c = Call {
                text: text.into(),
                after,
                saves: if saves { call(0).saves } else { vec![] },
                ..call(0)
            };
            let f = new(make(&h, &c, &"x".repeat(4096)));
            fs::write(f.path("place.quiet.rbxl"), "q").unwrap();
            if hours > 0.0 {
                f.end(&Answer::short(Verdict::Ok, "")).unwrap();
                h.off_the_line(f.n);
                let file = File::options().write(true).open(f.path("answer.json")).unwrap();
                let at = SystemTime::now() - Duration::from_secs_f64(hours * 3600.0);
                file.set_modified(at).unwrap();
                if read {
                    h.read(&f);
                }
            }
            f.n
        };
        let gone = add("gone", false, None, 2.0, true);
        let saved = add("saved", true, None, 2.0, true);
        let held = add("held", false, None, 2.0, true);
        let unread = add("unread", false, None, 2.0, false);
        let young = add("young", false, None, 0.5, true);
        let source = add("source", false, None, 2.0, true);
        let waits = add("waits", false, Some(source), 0.0, false);
        let highest = add("highest", false, None, 2.0, true);
        let has_place = |n| h.job(n).unwrap().has("place.rbxl");
        let has_quiet = |n| h.job(n).unwrap().has("place.quiet.rbxl");
        let has_answer = |n| h.job(n).unwrap().has("answer.json");
        h.sweep(&[held], u64::MAX, || false);
        for n in [gone, highest] {
            assert!(!has_place(n) && !has_quiet(n), "j{n} must drop its place copy after an hour");
            assert!(has_answer(n), "j{n} keeps its folder and answer for three days");
        }
        for n in [saved, held, unread, young, source, waits] {
            assert!(has_place(n), "j{n} must keep its place copy");
        }
    }

    #[test]
    fn what_can_not_be_read_is_never_played_again() {
        let h = home("unread");
        let job = new(make(&h, &call(0), "old"));
        assert_eq!((job.once(), job.answer(), job.tries()), (None, None, 0));
        job.begin().and_then(|()| job.begin()).unwrap();
        assert_eq!(job.tries(), 2, "each beginning leaves a letter");
        fs::create_dir(job.path("once")).unwrap(); // to read a folder is refused
        assert!(job.once().unwrap().contains("can not be read"));
        fs::write(job.path("answer.json"), "{\"verdict\":").unwrap();
        let Answer { verdict, why, .. } = job.answer().unwrap();
        assert!(verdict == Verdict::Broken && why.contains("answer.json"), "{why}");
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
            let open = |f: &Path| File::open(f).unwrap();
            copied(&h, &open(&h.dir.join(name)), &open(&from))
        };
        let old = || wait(1100); // a file changed a moment ago is always read
        fs::write(&from, "one").unwrap();
        old();
        let written = fs::metadata(&from).unwrap().modified().unwrap();
        assert_eq!(copy("a"), ("one".into(), 1), "the next call can have it, so half of it each");
        assert_eq!(copy("b"), ("one".into(), 1), "3 bytes with three names");
        assert!(known("b"));
        // Somebody else's bytes, of the same size and with the same time of writing.
        fs::write(&from, "two").unwrap();
        File::options().write(true).open(&from).unwrap().set_modified(written).unwrap();
        assert!(!known("b"));
        assert_eq!(copy("c").0, "two");
        old();
        assert!(!known("c"));
        assert_eq!(copy("d").0, "two");
        assert!(known("d"));
        // An agent has written into our copy.
        fs::write(h.dir.join("d"), "bad").unwrap();
        assert_eq!(copy("e").0, "two");
        // The PC went down before our copy was on the disk: its name, its size and its time are right (F348).
        old();
        copy("f");
        let name = stamp(&File::open(&from).unwrap()).unwrap();
        let (kept, at) = (h.dir.join("copies").join(name), fs::metadata(&from).unwrap().modified());
        fs::write(&kept, [0; 3]).unwrap();
        File::options().write(true).open(&kept).unwrap().set_modified(at.unwrap()).unwrap();
        assert_eq!(copy("g").0, "two");
    }

    #[test]
    fn what_a_crash_of_the_pc_has_emptied() {
        let h = home("emptied");
        let is = |bytes: &[u8]| {
            fs::write(h.dir.join("a"), bytes).unwrap();
            emptied(&h.dir.join("a"))
        };
        assert!(is(&[0; 100]) && is(b"\0") && is(b"<roblox! and more\0\0\0\0\0\0\0\0"));
        assert!(!is(b"") && !is(b"x"));
        let archive = b"PK\x05\x06\0\0\0\0\x01\0\x01\0\x2e\0\0\0\x10\0\0\0\0\0";
        assert!(!is(archive), "a whole .rbx");
    }
}
