//! Every call to Windows, one small function each, with a stand-in for other systems so that the rest builds and passes its tests there.

#[cfg(windows)]
use std::ffi::c_void;
use std::fs::File;
use std::io;
#[cfg(windows)]
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
#[cfg(windows)]
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::*,
    System::{JobObjects::*, ProcessStatus::*, StationsAndDesktops::*, Threading::*},
};
#[cfg(windows)]
use windows_sys::core::{BOOL, GUID};

/// Opens a file for reading so that nobody can write into it, replace it or take it away meanwhile. An error while a writer has it.
#[cfg(windows)]
pub fn open_unwritten(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path)
}
#[cfg(not(windows))]
pub fn open_unwritten(path: &Path) -> io::Result<File> {
    File::open(path)
}

/// When a file was last changed in any way. Its time of writing can be old though somebody has just put it there (F156).
#[cfg(windows)]
pub fn changed(path: &Path) -> io::Result<SystemTime> {
    use std::os::windows::fs::OpenOptionsExt;
    changed_at(&std::fs::OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES).open(path)?)
}
#[cfg(windows)]
fn changed_at(file: &File) -> io::Result<SystemTime> {
    let mut info: FILE_BASIC_INFO = unsafe { std::mem::zeroed() };
    let (to, size) = ((&raw mut info).cast(), size_of::<FILE_BASIC_INFO>() as u32);
    check(unsafe { GetFileInformationByHandleEx(file.as_raw_handle(), FileBasicInfo, to, size) })?;
    let since_1970 = (info.ChangeTime - 116_444_736_000_000_000).max(0) as u64; // Windows counts from 1601, in 100 ns
    Ok(SystemTime::UNIX_EPOCH + Duration::from_nanos(since_1970 * 100))
}
#[cfg(not(windows))]
pub fn changed(path: &Path) -> io::Result<SystemTime> {
    changed_at(&File::open(path)?)
}
#[cfg(not(windows))]
fn changed_at(file: &File) -> io::Result<SystemTime> {
    use std::os::unix::fs::MetadataExt;
    let meta = file.metadata()?;
    Ok(SystemTime::UNIX_EPOCH + Duration::new(meta.ctime() as u64, meta.ctime_nsec() as u32))
}

/// Which file this is: its drive and its number there. All its names and handles have the same one. `None`: this drive has no numbers.
#[cfg(windows)]
pub fn number(file: &File) -> Option<(u64, u64)> {
    let mut m: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    check(unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut m) }).ok()?;
    let n = u64::from(m.nFileIndexHigh) << 32 | u64::from(m.nFileIndexLow);
    (n != 0 && n != u64::MAX).then_some((m.dwVolumeSerialNumber.into(), n))
}
#[cfg(not(windows))]
pub fn number(file: &File) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    file.metadata().ok().map(|m| (m.dev(), m.ino()))
}

/// The same stamp: the same file with the same bytes (F156). `None`: changed less than a second ago, or this drive can not say.
/// Only for a file that nobody can write into right now.
pub fn stamp(file: &File) -> Option<String> {
    let at = changed_at(file).ok()?;
    let old = at.elapsed().is_ok_and(|age| age > Duration::from_secs(1));
    let known = old && at > SystemTime::UNIX_EPOCH;
    let ((drive, n), size) = (number(file)?, file.metadata().ok()?.len());
    let at = at.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_nanos();
    known.then(|| format!("{drive:x}-{n:x}-{size:x}-{at:x}"))
}

/// A path as Windows wants it: 16-bit letters and a zero. A long one needs a mark in front, or it does not exist for Windows.
#[cfg(windows)]
pub fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let network = path.to_string_lossy().starts_with(r"\\");
    let long = path.as_os_str().len() > 240 && path.is_absolute() && !network;
    let whole = std::path::absolute(path).ok().filter(|_| long); // only \ behind the mark
    let mark = if whole.is_some() { r"\\?\" } else { "" };
    let path = whole.as_deref().unwrap_or(path);
    mark.encode_utf16().chain(path.as_os_str().encode_wide()).chain([0]).collect()
}
#[cfg(windows)]
fn check(ok: BOOL) -> io::Result<()> {
    if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

/// Several files written in one move: until `commit` nobody else sees a byte of it, and nobody else can write to these files.
/// Dropped, or the program killed: nothing has happened. An old interface of NTFS; `save.rs` has the test that turns red when
/// Windows drops it. The stand-in for other systems writes at once.
#[cfg(windows)]
pub struct Transaction(OwnedHandle);
#[cfg(not(windows))]
pub struct Transaction;

impl Transaction {
    #[cfg(windows)]
    pub fn new() -> io::Result<Transaction> {
        let h = unsafe { CreateTransaction(null_mut(), null_mut(), 0, 0, 0, 0, null()) };
        if h == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        Ok(Transaction(unsafe { OwnedHandle::from_raw_handle(h) }))
    }

    /// `new`: the file must not exist yet; else it must. Close it before `commit`.
    #[cfg(windows)]
    pub fn file(&self, path: &Path, new: bool) -> io::Result<File> {
        let h = unsafe {
            CreateFileTransactedW(
                wide(path).as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                null(),
                if new { CREATE_NEW } else { OPEN_EXISTING },
                FILE_ATTRIBUTE_NORMAL,
                null_mut(),
                self.0.as_raw_handle(),
                null(),
                null(),
            )
        };
        if h == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        Ok(unsafe { File::from_raw_handle(h) })
    }

    /// The folders this file will lie in, as far as they are missing.
    #[cfg(windows)]
    pub fn folders_for(&self, file: &Path) -> io::Result<()> {
        let missing: Vec<&Path> = file.ancestors().skip(1).take_while(|d| !d.exists()).collect();
        for dir in missing.into_iter().rev() {
            let (dir, h) = (wide(dir), self.0.as_raw_handle());
            match check(unsafe { CreateDirectoryTransactedW(null(), dir.as_ptr(), null(), h) }) {
                Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
                _ => {} // made for the file before this one
            }
        }
        Ok(())
    }

    #[cfg(windows)]
    pub fn delete(&self, path: &Path) -> io::Result<()> {
        check(unsafe { DeleteFileTransactedW(wide(path).as_ptr(), self.0.as_raw_handle()) })
    }

    #[cfg(windows)]
    pub fn commit(self) -> io::Result<()> {
        check(unsafe { CommitTransaction(self.0.as_raw_handle()) })
    }

    #[cfg(not(windows))]
    pub fn new() -> io::Result<Transaction> {
        Ok(Transaction)
    }
    #[cfg(not(windows))]
    pub fn file(&self, path: &Path, new: bool) -> io::Result<File> {
        File::options().read(true).write(true).create_new(new).open(path)
    }
    #[cfg(not(windows))]
    pub fn folders_for(&self, file: &Path) -> io::Result<()> {
        file.parent().map_or(Ok(()), std::fs::create_dir_all)
    }
    #[cfg(not(windows))]
    pub fn delete(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }
    #[cfg(not(windows))]
    pub fn commit(self) -> io::Result<()> {
        Ok(())
    }
}

/// Does the drive of this folder know transactions? NTFS does; a USB stick or a network folder does not.
#[cfg(windows)]
pub fn has_transactions(dir: &Path) -> bool {
    let (mut root, mut flags) = ([0u16; 261], 0u32);
    let (dir, no) = (wide(dir), null_mut());
    unsafe {
        GetVolumePathNameW(dir.as_ptr(), root.as_mut_ptr(), 261) != 0
            && GetVolumeInformationW(
                root.as_ptr(),
                no,
                0,
                null_mut(),
                null_mut(),
                &mut flags,
                no,
                0,
            ) != 0
            && flags & 0x0020_0000 != 0 // FILE_SUPPORTS_TRANSACTIONS
    }
}
#[cfg(not(windows))]
pub fn has_transactions(_: &Path) -> bool {
    true
}

/// GB free on the drive of `dir`.
#[cfg(windows)]
pub fn disk(dir: &Path) -> f64 {
    let mut free = 0;
    unsafe { GetDiskFreeSpaceExW(wide(dir).as_ptr(), &mut free, null_mut(), null_mut()) };
    free as f64 / GB
}
#[cfg(not(windows))]
pub fn disk(_: &Path) -> f64 {
    1000.0
}

/// Bytes that would be free without this name: a file with four names counts a quarter for each.
#[cfg(windows)]
pub fn size(file: &Path) -> u64 {
    let Ok(f) = File::open(file) else { return 0 };
    let mut m: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut m) };
    f.metadata().map_or(0, |d| d.len()) / u64::from(m.nNumberOfLinks.max(1))
}
#[cfg(not(windows))]
pub fn size(file: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    file.metadata().map_or(0, |d| d.len() / d.nlink().max(1))
}

/// GB of memory nobody uses, and GB Windows can still promise to programs.
#[cfg(windows)]
pub fn memory() -> (f64, f64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m =
        MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return (0.0, 0.0); // unknown counts as none: no Studio starts
    }
    (m.ullAvailPhys as f64 / GB, m.ullAvailPageFile as f64 / GB)
}
#[cfg(not(windows))]
pub fn memory() -> (f64, f64) {
    (64.0, 64.0)
}

/// Today where the owner lives, like `2026-12-23`.
#[cfg(windows)]
pub fn today() -> String {
    let mut t = SYSTEMTIME::default();
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    format!("{}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}
#[cfg(not(windows))]
pub fn today() -> String {
    "2026-01-01".into()
}

/// Starts a program that lives on when we end, out of the job of the agent's shell (F146).
#[cfg(windows)]
pub fn start_alone(exe: &Path, args: &[&str], cwd: &Path) -> io::Result<()> {
    // Some shells do not let their children out (error 5): then it ends with that shell, and the next call starts another one.
    let made = create(exe, args, cwd, null_mut(), CREATE_BREAKAWAY_FROM_JOB)
        .or_else(|_| create(exe, args, cwd, null_mut(), 0))?;
    for handle in [made.hThread, made.hProcess] {
        unsafe { CloseHandle(handle) };
    }
    Ok(())
}
#[cfg(not(windows))]
pub fn start_alone(exe: &Path, args: &[&str], cwd: &Path) -> io::Result<()> {
    use std::process::{Command, Stdio};
    let mut alone = Command::new(exe);
    // Whoever reads the caller's output would wait for this program, too (F147)
    alone.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    alone.args(args).current_dir(cwd).spawn().map(drop)
}

/// A program without a window, behind everything else on the processor, that gets none of our handles: one of them can be the output of
/// some other call, and whoever reads that would wait for this program, too (F147; 59 of 72 calls sent at once hung).
#[cfg(windows)]
fn create(
    exe: &Path,
    args: &[&str],
    cwd: &Path,
    desktop: *mut u16,
    how: u32,
) -> io::Result<PROCESS_INFORMATION> {
    let mut line = format!("\"{}\"", exe.display());
    for a in args {
        line += &format!(" \"{a}\"");
    }
    let mut line = wide(line.as_ref());
    unsafe {
        let mut start: STARTUPINFOEXW = std::mem::zeroed();
        start.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        start.StartupInfo.lpDesktop = desktop;
        // All desktops share one mouse pointer, and a game would hold the owner's (F169). So Studio gets one handle after all, and that one
        // alone: our window station without the right to change it (0x10). It takes it because the name of its desktop has no station in front.
        let (us, mut station) = (GetCurrentProcess(), null_mut());
        let (rights, studio) = (0xF037F & !0x10, !desktop.is_null());
        let (mut room, mut size) = ([0usize; 16], size_of::<[usize; 16]>());
        if studio {
            check(DuplicateHandle(us, GetProcessWindowStation(), us, &mut station, rights, 1, 0))?;
        }
        let _station = studio.then(|| OwnedHandle::from_raw_handle(station));
        if studio {
            let list = room.as_mut_ptr().cast();
            check(InitializeProcThreadAttributeList(list, 1, 0, &mut size))?;
            let which = PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize;
            let (what, long, none) = ((&raw const station).cast(), size_of::<HANDLE>(), null_mut());
            check(UpdateProcThreadAttribute(list, 0, which, what, long, none, null()))?;
            start.lpAttributeList = list;
        }
        let mut made = std::mem::zeroed();
        check(CreateProcessW(
            wide(exe).as_ptr(),
            line.as_mut_ptr(),
            null(),
            null(),
            studio.into(),
            how | CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS | EXTENDED_STARTUPINFO_PRESENT,
            null(),
            wide(cwd).as_ptr(),
            (&raw const start).cast(),
            &mut made,
        ))?;
        Ok(made)
    }
}

/// Is this the error of a file that somebody else has in his hand just now?
pub fn is_held(e: &io::Error) -> bool {
    cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33 | 1224 | 6800))
}

/// Somebody has it open and lets nobody else read or write it.
pub fn is_shut(e: &io::Error) -> bool {
    cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33))
}

/// A file to `try_lock`. While somebody has it open, nobody can take it away and put another one in its place, or two would hold the lock.
pub fn lock_file(path: &Path) -> io::Result<File> {
    let mut how = File::options();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        how.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
    }
    how.write(true).create(true).truncate(false).open(path)
}

/// Studio as `Program::start` made it, in a job object of Windows together with all it starts itself (the crash handler).
#[cfg(windows)]
pub struct Program {
    process: OwnedHandle,
    group: OwnedHandle,
    gb: f64,
    pub pid: u32,
    /// What it plays now, for the board: `play.rs` says it, the hub reads it once a second.
    pub part: Mutex<String>,
}

#[cfg(windows)]
impl Program {
    /// On a desktop nobody sees, so not even a crash window reaches the owner's screen; behind everything else on the processor;
    /// with `gb` of memory at most. It outlives us until `ends_with_us`: nobody may be killed while it signs in (F24).
    pub fn start(exe: &Path, args: &[&str], cwd: &Path, gb: f64) -> io::Result<Program> {
        let mut desktop = wide("kit".as_ref());
        unsafe {
            // It lives as long as somebody holds it (F168), so its handle is never closed.
            let desk = CreateDesktopW(desktop.as_ptr(), null(), null(), 0, GENERIC_ALL, null());
            check((!desk.is_null()).into())?;
            let group = CreateJobObjectW(null(), null());
            check((!group.is_null()).into())?;
            let group = OwnedHandle::from_raw_handle(group);
            let made = create(exe, args, cwd, desktop.as_mut_ptr(), CREATE_SUSPENDED)?;
            let thread = OwnedHandle::from_raw_handle(made.hThread);
            let process = OwnedHandle::from_raw_handle(made.hProcess);
            let pid = made.dwProcessId;
            let program = Program { process, group, gb, pid, part: Mutex::default() };
            let ready = program.limit(false).and_then(|()| {
                check(AssignProcessToJobObject(program.group.as_raw_handle(), made.hProcess))
            });
            if ready.is_err() || ResumeThread(thread.as_raw_handle()) == u32::MAX {
                TerminateProcess(made.hProcess, 1);
                return Err(ready.err().unwrap_or_else(io::Error::last_os_error));
            }
            Ok(program)
        }
    }

    /// From now on Windows ends it when we end, however we end.
    pub fn ends_with_us(&self) -> io::Result<()> {
        self.limit(true)
    }

    /// And now it does not, while programs it has started sign in: nobody may be killed then (F24).
    pub fn outlives_us(&self) -> io::Result<()> {
        self.limit(false)
    }

    fn limit(&self, with_us: bool) -> io::Result<()> {
        limit(&self.group, self.gb, with_us)
    }

    pub fn lives(&self) -> bool {
        unsafe { WaitForSingleObject(self.process.as_raw_handle(), 0) == WAIT_TIMEOUT }
    }

    /// Ends it and all it started, and waits until its files are free.
    pub fn end(&self) {
        unsafe {
            TerminateJobObject(self.group.as_raw_handle(), 1);
            WaitForSingleObject(self.process.as_raw_handle(), 10_000);
        }
    }

    /// Itself and all it has started that still lives.
    pub fn pids(&self) -> Vec<u32> {
        let mut list = [0usize; 65]; // how many, then each
        let (kind, size) = (JobObjectBasicProcessIdList, size_of_val(&list) as u32);
        let (group, to) = (self.group.as_raw_handle(), list.as_mut_ptr().cast());
        unsafe { QueryInformationJobObject(group, kind, to, size, null_mut()) };
        list[1..].iter().map(|pid| *pid as u32).take_while(|pid| *pid != 0).collect()
    }

    /// Memory that nobody else can have meanwhile.
    pub fn gb(&self) -> f64 {
        let mut m: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
        let size = size_of_val(&m) as u32;
        unsafe { K32GetProcessMemoryInfo(self.process.as_raw_handle(), (&raw mut m).cast(), size) };
        m.PrivateUsage as f64 / GB
    }

    /// Seconds of one core it has used since it was started.
    pub fn cpu(&self) -> f64 {
        let mut a: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = unsafe { std::mem::zeroed() };
        let (kind, size) = (JobObjectBasicAccountingInformation, size_of_val(&a) as u32);
        unsafe {
            QueryInformationJobObject(
                self.group.as_raw_handle(),
                kind,
                (&raw mut a).cast(),
                size,
                null_mut(),
            );
        }
        (a.TotalUserTime + a.TotalKernelTime) as f64 / 1e7
    }
}
#[cfg(windows)]
fn limit(group: &OwnedHandle, gb: f64, with_us: bool) -> io::Result<()> {
    let mut l: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    l.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_JOB_MEMORY;
    if with_us {
        l.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    }
    l.JobMemoryLimit = (gb * GB) as usize;
    let (kind, size) = (JobObjectExtendedLimitInformation, size_of_val(&l) as u32);
    check(unsafe {
        SetInformationJobObject(group.as_raw_handle(), kind, (&raw const l).cast(), size)
    })
}

/// Runs a small program of our own to its end. It gets no more than `gb` of memory (not on Linux), and ends when we end.
pub fn output_within(command: &mut std::process::Command, _gb: f64) -> io::Result<Output> {
    let command = no_window(command).stdin(Stdio::null()).stdout(Stdio::piped());
    let child = command.stderr(Stdio::piped()).spawn()?;
    #[cfg(windows)]
    let _group = unsafe {
        let group = CreateJobObjectW(null(), null());
        check((!group.is_null()).into())?;
        let group = OwnedHandle::from_raw_handle(group);
        limit(&group, _gb, true)?;
        // It may have ended already.
        let _ = AssignProcessToJobObject(group.as_raw_handle(), child.as_raw_handle());
        group
    };
    child.wait_with_output()
}

#[cfg(windows)]
const GB: f64 = (1u64 << 30) as f64;

#[cfg(not(windows))]
pub struct Program {
    child: Mutex<std::process::Child>,
    pub pid: u32,
    pub part: Mutex<String>,
}
#[cfg(not(windows))]
impl Program {
    pub fn start(exe: &Path, args: &[&str], cwd: &Path, _gb: f64) -> io::Result<Program> {
        let child = std::process::Command::new(exe).args(args).current_dir(cwd).spawn()?;
        let pid = child.id();
        Ok(Program { child: child.into(), pid, part: Mutex::default() })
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
        let _ = child.kill();
        let _ = child.wait();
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

/// One at a time on the whole PC, whoever it is. Windows gives a lock back when its holder dies.
pub struct Lock(#[cfg(windows)] HANDLE);
/// A Studio starts (F20).
pub const START: &str = "Local\\kit-lab-one-start";
/// A new Studio looks for its number on the link.
pub const WHOSE: &str = "Local\\kit-whose-number";

impl Lock {
    #[cfg(windows)]
    pub fn take(name: &str, limit: Duration) -> io::Result<Lock> {
        unsafe {
            let h = CreateMutexW(null(), 0, wide(name.as_ref()).as_ptr());
            check((!h.is_null()).into())?;
            match WaitForSingleObject(h, limit.as_millis() as u32) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Lock(h)),
                _ => {
                    CloseHandle(h);
                    Err(io::ErrorKind::TimedOut.into())
                }
            }
        }
    }
    #[cfg(not(windows))]
    pub fn take(_: &str, _: Duration) -> io::Result<Lock> {
        Ok(Lock())
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

/// The program started next gets this end of the pipe, too, and holds it for as long as it lives.
#[cfg(windows)]
pub fn inherited(end: &io::PipeWriter) -> io::Result<()> {
    let flag = HANDLE_FLAG_INHERIT;
    check(unsafe { SetHandleInformation(end.as_raw_handle(), flag, flag) })
}
#[cfg(not(windows))]
pub fn inherited(_: &io::PipeWriter) -> io::Result<()> {
    Ok(())
}

/// A console program that opens no window.
pub fn no_window(command: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(command, CREATE_NO_WINDOW);
    command
}

/// All programs of this PC that we may ask about: number and path.
#[cfg(windows)]
pub fn programs() -> Vec<(u32, PathBuf)> {
    use std::os::windows::ffi::OsStringExt;
    let (mut all, mut bytes) = (vec![0u32; 16384], 0);
    unsafe { K32EnumProcesses(all.as_mut_ptr(), (all.len() * 4) as u32, &mut bytes) };
    all.truncate(bytes as usize / 4);
    let path = |pid: u32| unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let h = OwnedHandle::from_raw_handle(h);
        let (mut name, mut n) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(h.as_raw_handle(), 0, name.as_mut_ptr(), &mut n);
        (ok != 0).then(|| std::ffi::OsString::from_wide(&name[..n as usize]).into())
    };
    all.into_iter().filter_map(|p| Some((p, path(p)?))).collect()
}
#[cfg(not(windows))]
pub fn programs() -> Vec<(u32, PathBuf)> {
    let all = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    let one = |d: std::fs::DirEntry| {
        Some((
            d.file_name().to_str()?.parse().ok()?,
            std::fs::read_link(d.path().join("exe")).ok()?,
        ))
    };
    all.filter_map(one).collect()
}

/// When a program was started. `None`: it is gone, or not ours to ask.
#[cfg(windows)]
pub fn born(pid: u32) -> Option<SystemTime> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let h = OwnedHandle::from_raw_handle(h);
        let [mut born, mut a, mut b, mut c] = std::mem::zeroed::<[FILETIME; 4]>();
        check(GetProcessTimes(h.as_raw_handle(), &mut born, &mut a, &mut b, &mut c)).ok()?;
        let at = (born.dwHighDateTime as u64) << 32 | born.dwLowDateTime as u64;
        let since_1970 = at.saturating_sub(116_444_736_000_000_000);
        Some(SystemTime::UNIX_EPOCH + Duration::from_nanos(since_1970 * 100))
    }
}
#[cfg(not(windows))]
pub fn born(pid: u32) -> Option<SystemTime> {
    std::fs::metadata(format!("/proc/{pid}")).ok()?.modified().ok()
}

/// The program that listens on this port of the PC.
#[cfg(windows)]
pub fn listener(port: u16) -> Option<u32> {
    use windows_sys::Win32::NetworkManagement::IpHelper::*;
    // How many, then six numbers for each: state, address, port, the other side's address and port, the program
    let (mut all, mut bytes) = (vec![0u32; 1 << 16], 1 << 18);
    let (table, ipv4) = (all.as_mut_ptr().cast(), 2);
    let kind = TCP_TABLE_OWNER_PID_LISTENER;
    if unsafe { GetExtendedTcpTable(table, &mut bytes, 0, ipv4, kind, 0) } != 0 {
        return None;
    }
    let mut rows = all[1..].as_chunks::<6>().0.iter().take(all[0] as usize);
    rows.find(|r| u16::from_be(r[2] as u16) == port).map(|r| r[5])
}
#[cfg(not(windows))]
pub fn listener(_: u16) -> Option<u32> {
    None
}

/// A program that nobody holds any more. While we have this, its number belongs to nobody else.
#[cfg(windows)]
pub struct Left(OwnedHandle);
#[cfg(windows)]
impl Left {
    pub fn hold(pid: u32) -> Option<Left> {
        let h = unsafe { OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, pid) };
        (!h.is_null()).then(|| Left(unsafe { OwnedHandle::from_raw_handle(h) }))
    }
    pub fn lives(&self) -> bool {
        unsafe { WaitForSingleObject(self.0.as_raw_handle(), 0) == WAIT_TIMEOUT }
    }
    /// Ends it, and waits until it is gone.
    pub fn end(&self) {
        unsafe {
            TerminateProcess(self.0.as_raw_handle(), 1);
            WaitForSingleObject(self.0.as_raw_handle(), 10_000);
        }
    }
}
#[cfg(not(windows))]
pub struct Left(u32);
#[cfg(not(windows))]
impl Left {
    pub fn hold(pid: u32) -> Option<Left> {
        Some(Left(pid))
    }
    pub fn lives(&self) -> bool {
        true
    }
    pub fn end(&self) {
        let _ = std::process::Command::new("kill").arg(self.0.to_string()).status();
    }
}

/// The piece `[x, y, wide, high]` (shares of the whole) of a JPEG or PNG in its own size, or all of it, `most` wide at most, as a new file: a PNG
/// when its name ends so, else a JPEG. By GDI+, which every Windows has. Gives the new size and the mean brightness of 16 x 9 dots, 0 to 255.
#[cfg(windows)]
pub fn picture(
    from: &Path,
    piece: Option<[f64; 4]>,
    most: f64,
    to: &Path,
) -> Result<(i32, i32, u32), String> {
    use std::result::Result::Ok; // GDI+ has an `Ok` of its own
    use windows_sys::Win32::Graphics::GdiPlus::*;
    use windows_sys::core::GUID;
    const RGB24: i32 = 0x21808;
    let png = to.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
    // Windows' own numbers for its two writers.
    let kind =
        GUID::from_u128(0x557cf400_1a04_11d3_9a73_0000f81ef32e + ((if png { 6 } else { 1 }) << 96));
    let start = GdiplusStartupInput { GdiplusVersion: 1, ..Default::default() };
    let (mut token, mut old, mut new, mut on) = (0, null_mut(), null_mut(), null_mut());
    let (mut w, mut h) = (0, 0);
    unsafe {
        GdiplusStartup(&mut token, &start, null_mut());
        GdipCreateBitmapFromFile(wide(from).as_ptr(), &mut old);
        GdipGetImageWidth(old.cast(), &mut w);
        GdipGetImageHeight(old.cast(), &mut h);
        let (w, h) = (w as f64, h as f64);
        let [x, y, w, h] =
            piece.map_or([0.0, 0.0, w, h], |p| [p[0] * w, p[1] * h, p[2] * w, p[3] * h]);
        let by = if piece.is_none() { (most / w).min(1.0) } else { 1.0 };
        let [x, y, w, h, tw, th] = [x, y, w, h, w * by, h * by].map(|n| n.round() as i32);
        GdipCreateBitmapFromScan0(tw, th, 0, RGB24, null(), &mut new);
        GdipGetImageGraphicsContext(new.cast(), &mut on);
        GdipSetInterpolationMode(on, InterpolationModeHighQualityBicubic);
        GdipSetPixelOffsetMode(on, PixelOffsetModeHalf);
        GdipDrawImageRectRectI(
            on,
            old.cast(),
            0,
            0,
            tw,
            th,
            x,
            y,
            w,
            h,
            UnitPixel,
            null(),
            0,
            null_mut(),
        );
        // Whatever went wrong before, this call says it: each one gets what the last one made.
        let status = GdipSaveImageToFile(new.cast(), wide(to).as_ptr(), &kind, null());
        let mut bright = 0;
        for dot in 0..16 * 9 {
            let (x, y, mut argb) = (tw * (dot % 16) / 16, th * (dot / 16) / 9, 0u32);
            GdipBitmapGetPixel(new, x, y, &mut argb);
            bright += argb.to_be_bytes()[1..].iter().map(|&c| c as u32).sum::<u32>();
        }
        GdipDeleteGraphics(on);
        GdipDisposeImage(new.cast());
        GdipDisposeImage(old.cast());
        GdiplusShutdown(token);
        match status {
            0 => Ok((tw, th, bright / (16 * 9 * 3))),
            n => {
                Err(format!("Windows could not make the picture {} (GDI+ says {n})", to.display()))
            }
        }
    }
}
#[cfg(not(windows))]
pub fn picture(_: &Path, _: Option<[f64; 4]>, _: f64, _: &Path) -> Result<(i32, i32, u32), String> {
    Err("pictures need Windows".into())
}

// windows-sys has these behind one more feature; Cargo.toml is not ours to change
#[cfg(windows)]
#[link(name = "ole32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CoInitializeEx(none: *const c_void, how: u32) -> i32;
    fn CoCreateInstance(
        class: &GUID,
        outer: *const c_void,
        where_: u32,
        as_: &GUID,
        to: *mut *mut c_void,
    ) -> i32;
}

/// An object of Windows' sound service: a table of functions that take whole words.
#[cfg(windows)]
struct Com(*mut c_void);
#[cfg(windows)]
impl Com {
    /// Function `n` of its table. All of them take fewer than these four words; Windows does not look at the others.
    unsafe fn call(&self, n: usize, w: [usize; 4]) -> bool {
        type F = unsafe extern "system" fn(*mut c_void, usize, usize, usize, usize) -> i32;
        unsafe { (*(*(self.0 as *const *const F)).add(n))(self.0, w[0], w[1], w[2], w[3]) >= 0 }
    }
    /// The object that function `n` hands out; its place is the word behind `w`.
    unsafe fn get(&self, n: usize, w: &[usize]) -> Option<Com> {
        let (mut out, mut all) = (null_mut::<c_void>(), [0; 4]);
        all[..w.len()].copy_from_slice(w);
        all[w.len()] = &raw mut out as usize;
        (unsafe { self.call(n, all) } && !out.is_null()).then(|| Com(out)) // not then_some: that makes it first, and to let go of nothing is a crash
    }
    unsafe fn number(&self, n: usize) -> u32 {
        let mut out = 0u32;
        unsafe { self.call(n, [&raw mut out as usize, 0, 0, 0]) };
        out
    }
}
#[cfg(windows)]
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { self.call(2, [0; 4]) };
    }
}

/// Switches a program's sound off in Windows' own mixer. Windows keeps that for its path: every later Studio from our folder, a player's
/// copy too, is silent from its first second, and the owner's keeps its sound (F264). `false`: it has no switch there yet.
#[cfg(windows)]
pub fn silence(pid: u32) -> bool {
    const DEVICES: GUID = GUID::from_u128(0xBCDE0395_E52F_467C_8E3D_C4579291692E);
    const LIST: GUID = GUID::from_u128(0xA95664D2_9614_4F35_A746_DE8DB63617E6);
    const SESSIONS: GUID = GUID::from_u128(0x77AA99A0_1BD6_484F_8BC7_2C654C9A9B6F);
    const SESSION: GUID = GUID::from_u128(0xBFB7FF88_7239_4FC9_8FA2_07C950BE9C6D);
    const VOLUME: GUID = GUID::from_u128(0x87CE5498_68D6_44E5_9215_6DA47EF883D8);
    let id = |g: &'static GUID| &raw const *g as usize;
    let mut list = null_mut();
    let off = |device: Com| unsafe {
        let sessions = device.get(3, &[id(&SESSIONS), 23, 0])?.get(5, &[])?;
        let one = |n| {
            let session = sessions.get(4, &[n])?.get(0, &[id(&SESSION)])?;
            let ours = session.number(14) == pid;
            Some(ours && session.get(0, &[id(&VOLUME)])?.call(5, [1, 0, 0, 0]))
        };
        Some((0..sessions.number(3) as usize).filter_map(one).filter(|off| *off).count())
    };
    unsafe {
        CoInitializeEx(null(), 0);
        if CoCreateInstance(&DEVICES, null(), 23, &LIST, &mut list) < 0 {
            return false;
        }
        let Some(devices) = Com(list).get(3, &[0, 1]) else {
            return false;
        };
        let all = devices.number(3) as usize;
        // A PC without a loudspeaker is silent
        all == 0 || (0..all).filter_map(|n| off(devices.get(4, &[n])?)).sum::<usize>() > 0
    }
}
#[cfg(not(windows))]
pub fn silence(_: u32) -> bool {
    true
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Breaks: another program taken for the one that listens, so that a link helper goes on which the Studios of others hang.
    #[test]
    fn the_program_that_listens() {
        let ours = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = ours.local_addr().unwrap().port();
        assert_eq!(listener(port), Some(std::process::id()));
        drop(ours);
        assert_eq!(listener(port), None);
    }

    /// Breaks: the output of another call given to the hub, so that whoever reads it waits until the hub goes.
    #[test]
    fn a_program_that_lives_on_holds_no_pipe_of_others() {
        let (mut reader, writer) = io::pipe().unwrap();
        inherited(&writer).unwrap();
        let ping = Path::new("C:/Windows/System32/PING.EXE");
        start_alone(ping, &["-n", "4", "127.0.0.1"], Path::new("C:/")).unwrap();
        drop(writer);
        let began = std::time::Instant::now();
        io::Read::read_to_end(&mut reader, &mut vec![]).unwrap();
        assert!(began.elapsed() < Duration::from_secs(2), "{:?}", began.elapsed());
    }

    #[link(name = "user32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn GetDoubleClickTime() -> u32;
        fn SetDoubleClickTime(ms: u32) -> BOOL;
    }

    /// Red when a Studio could hold the owner's mouse (F169). This test starts itself like a Studio, and there asks Windows to set the time
    /// of a double click to what it is: that needs the same right as holding the pointer, and changes nothing. Red, too, when it would hold
    /// a pipe that is open here just now: who reads from that waits until Studio ends.
    #[test]
    fn a_program_of_ours_holds_neither_the_mouse_nor_our_pipes() {
        if std::env::args().any(|a| a == "as-studio") {
            let may = unsafe { SetDoubleClickTime(GetDoubleClickTime()) };
            let mut tries = 0..500;
            while !Path::new("go").exists() && tries.next().is_some() {
                std::thread::sleep(Duration::from_millis(10));
            }
            return std::fs::write("said", format!("{may} {tries:?}")).unwrap();
        }
        let dir = std::env::temp_dir().join(format!("kit-test-mouse-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let me = "win::tests::a_program_of_ours_holds_neither_the_mouse_nor_our_pipes";
        let exe = std::env::current_exe().unwrap();
        let (mut reader, writer) = io::pipe().unwrap();
        inherited(&writer).unwrap();
        let program = Program::start(&exe, &["--exact", me, "as-studio"], &dir, 1.0).unwrap();
        drop(writer);
        io::copy(&mut reader, &mut io::sink()).unwrap();
        std::fs::write(dir.join("go"), "").unwrap();
        while program.lives() {
            std::thread::sleep(Duration::from_millis(10));
        }
        let said = std::fs::read_to_string(dir.join("said")).unwrap();
        assert!(said.starts_with("0 ") && said != "0 500..500", "mouse or pipe: {said}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
