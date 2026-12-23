//! Stands in for `win.rs` on another system, just enough that all the rest is built and passes its tests there. No Studio runs on it, and
//! a save is no single move.

use std::fs::{File, metadata, read_dir, read_link};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

pub fn open_unwritten(path: &Path) -> io::Result<File> {
    File::open(path)
}
pub fn lock_file(path: &Path) -> io::Result<File> {
    File::options().write(true).create(true).truncate(false).open(path)
}
pub fn is_held(_: &io::Error) -> bool {
    false
}
pub fn is_shut(_: &io::Error) -> bool {
    false
}
pub fn changed(path: &Path) -> io::Result<SystemTime> {
    changed_at(&File::open(path)?)
}
pub fn changed_at(file: &File) -> io::Result<SystemTime> {
    let m = file.metadata()?;
    Ok(SystemTime::UNIX_EPOCH + Duration::new(m.ctime() as u64, m.ctime_nsec() as u32))
}
pub fn number(file: &File) -> Option<(u64, u64)> {
    file.metadata().ok().map(|m| (m.dev(), m.ino()))
}
pub fn size(file: &Path) -> u64 {
    metadata(file).map_or(0, |m| m.len() / m.nlink().max(1))
}

pub struct Transaction;
impl Transaction {
    pub fn new() -> io::Result<Transaction> {
        Ok(Transaction)
    }
    pub fn file(&self, path: &Path, new: bool) -> io::Result<File> {
        File::options().read(true).write(true).create_new(new).open(path)
    }
    pub fn folders_for(&self, file: &Path) -> io::Result<()> {
        file.parent().map_or(Ok(()), std::fs::create_dir_all)
    }
    pub fn delete(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }
    pub fn commit(self) -> io::Result<()> {
        Ok(())
    }
}

pub fn has_transactions(_: &Path) -> bool {
    true
}
pub fn disk(_: &Path) -> f64 {
    1000.0
}
pub fn memory() -> (f64, f64) {
    (64.0, 64.0)
}
pub fn today() -> String {
    "2026-01-01".into()
}
pub fn start_alone(exe: &Path, args: &[&str], cwd: &Path) -> io::Result<()> {
    let mut alone = Command::new(exe);
    // Whoever reads the caller's output would wait for this program, too (F147)
    alone.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    alone.args(args).current_dir(cwd).spawn().map(drop)
}
pub fn output_within(command: &mut Command, _: f64) -> io::Result<Output> {
    command.stdin(Stdio::null()).output()
}
pub fn no_window(command: &mut Command) -> &mut Command {
    command
}
pub fn inherited(_: &io::PipeWriter) -> io::Result<()> {
    Ok(())
}

pub struct Program {
    child: Mutex<Child>,
    pub pid: u32,
    pub part: Mutex<String>,
}
impl Program {
    pub fn start(exe: &Path, args: &[&str], cwd: &Path, _: f64) -> io::Result<Program> {
        let child = Command::new(exe).args(args).current_dir(cwd).spawn()?;
        Ok(Program { pid: child.id(), child: child.into(), part: Mutex::default() })
    }
    pub fn ends_with_us(&self) -> io::Result<()> {
        Ok(())
    }
    pub fn outlives_us(&self) -> io::Result<()> {
        Ok(())
    }
    pub fn lives(&self) -> bool {
        matches!(self.child.lock().unwrap().try_wait(), Ok(None))
    }
    pub fn end(&self) {
        let mut child = self.child.lock().unwrap();
        let _ = child.kill().and_then(|()| child.wait());
    }
    pub fn pids(&self) -> Vec<u32> {
        vec![self.pid]
    }
    pub fn gb(&self) -> f64 {
        0.0
    }
    pub fn cpu(&self) -> f64 {
        0.0
    }
}

pub struct Lock;
pub const START: &str = "";
pub const WHOSE: &str = "";
impl Lock {
    pub fn take(_: &str, _: Duration) -> io::Result<Lock> {
        Ok(Lock)
    }
}
impl Drop for Lock {
    fn drop(&mut self) {}
}

pub fn programs() -> Vec<(u32, PathBuf)> {
    let all = read_dir("/proc").into_iter().flatten().flatten();
    let one = |d: std::fs::DirEntry| {
        Some((d.file_name().to_str()?.parse().ok()?, read_link(d.path().join("exe")).ok()?))
    };
    all.filter_map(one).collect()
}
pub fn born(pid: u32) -> Option<SystemTime> {
    metadata(format!("/proc/{pid}")).ok()?.modified().ok()
}
pub fn listener(_: u16) -> Option<u32> {
    None
}

pub struct Left(u32);
impl Left {
    pub fn hold(pid: u32) -> Option<Left> {
        Some(Left(pid))
    }
    pub fn lives(&self) -> bool {
        true
    }
    pub fn end(&self) {
        let _ = Command::new("kill").arg(self.0.to_string()).status();
    }
}

pub fn picture(_: &Path, _: Option<[f64; 4]>, _: f64, _: &Path) -> Result<(i32, i32, u32), String> {
    Err("pictures need Windows".into())
}
pub fn silence(_: u32) -> bool {
    true
}
