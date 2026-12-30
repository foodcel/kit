//! Every call to Windows, one small function each. The one idea: no other file needs to know Windows.

use std::ffi::{OsString, c_void};
use std::fs::{File, OpenOptions};
use std::io;
use std::marker::PhantomData;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::ptr::{null, null_mut};
use std::sync::{Mutex, atomic::AtomicBool};
use std::time::{Duration, SystemTime};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoInitializeEx};
use windows_sys::Win32::System::Memory::{
    QUOTA_LIMITS_HARDWS_MAX_DISABLE, QUOTA_LIMITS_HARDWS_MAX_ENABLE, SetProcessWorkingSetSizeEx,
};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::System::{JobObjects::*, ProcessStatus::*, StationsAndDesktops::*};
use windows_sys::core::{BOOL, GUID};

const GB: f64 = (1u64 << 30) as f64;

fn check(ok: BOOL) -> io::Result<()> {
    if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

/// What Windows gave us, closed by itself when we let go of it.
fn owned(h: HANDLE) -> io::Result<OwnedHandle> {
    check((!h.is_null() && h != INVALID_HANDLE_VALUE).into())?;
    Ok(unsafe { OwnedHandle::from_raw_handle(h) })
}

/// Windows counts from 1601, in steps of 100 ns.
fn time(steps: u64) -> SystemTime {
    let since_1970 = steps.saturating_sub(116_444_736_000_000_000);
    SystemTime::UNIX_EPOCH + Duration::from_nanos(since_1970 * 100)
}

/// A path as Windows wants it: 16-bit letters and a zero. A long one needs a mark in front, or it does not exist for Windows.
fn wide(path: &Path) -> Vec<u16> {
    let network = path.to_string_lossy().starts_with(r"\\");
    let long = path.as_os_str().len() > 240 && path.is_absolute() && !network;
    let whole = std::path::absolute(path).ok().filter(|_| long); // only \ behind the mark
    let mark = if whole.is_some() { r"\\?\" } else { "" };
    let path = whole.as_deref().unwrap_or(path);
    mark.encode_utf16().chain(path.as_os_str().encode_wide()).chain([0]).collect()
}

/// Opens a file for reading so that nobody can write into it, replace it or take it away meanwhile. An error while a writer has it.
pub fn open_unwritten(path: &Path) -> io::Result<File> {
    OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path)
}

/// A file to `try_lock`. While somebody has it open, nobody can take it away and put another one in its place, or two would hold the lock.
pub fn lock_file(path: &Path) -> io::Result<File> {
    let mut how = OpenOptions::new();
    how.write(true).create(true).truncate(false);
    how.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE).open(path)
}

/// Somebody in our own program rings, and whoever waits in `Watch::wait` wakes up, now or at its next wait.
pub struct Bell(OwnedHandle);
impl Bell {
    pub fn new() -> io::Result<Bell> {
        owned(unsafe { CreateEventW(null(), 0, 0, null()) }).map(Bell)
    }
    pub fn ring(&self) {
        unsafe { SetEvent(self.0.as_raw_handle()) };
    }
}

/// Hears of each name that comes or goes in one folder. What happens between two waits ends the next one at once, so nothing is missed.
pub struct Watch(Option<HANDLE>);
impl Watch {
    pub fn new(dir: &Path) -> Watch {
        let how = FILE_NOTIFY_CHANGE_FILE_NAME;
        let h = unsafe { FindFirstChangeNotificationW(wide(dir).as_ptr(), 0, how) };
        Watch(Some(h).filter(|h| *h != INVALID_HANDLE_VALUE))
    }

    /// Until a name comes or goes, the bell rings or `most` is over. Windows does not watch this folder (any more): back at once. So whoever calls
    /// this in a loop makes a short pause of his own first: that is all he has then, and in a storm of rings he looks no more often.
    pub fn wait(&mut self, bell: Option<&Bell>, most: Duration) {
        #[cfg(test)]
        WAITS.set(WAITS.get() + 1);
        let Some(folder) = self.0 else { return };
        let all = [folder, bell.map_or(null_mut(), |b| b.0.as_raw_handle())];
        let (n, ms) = (1 + u32::from(bell.is_some()), most.as_millis() as u32 + 1);
        let on = match unsafe { WaitForMultipleObjects(n, all.as_ptr(), 0, ms) } {
            WAIT_OBJECT_0 => unsafe { FindNextChangeNotification(folder) != 0 },
            other => other != WAIT_FAILED,
        };
        if !on {
            *self = Watch(None);
        }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.0.iter().for_each(|h| unsafe { _ = FindCloseChangeNotification(*h) });
    }
}
#[cfg(test)]
thread_local! {
    /// How often this thread has waited: the tests of the two loops count their looks by it.
    pub static WAITS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Is this the error of a file that somebody else has in his hand just now? Or of a transaction that Windows has dropped by itself (6701,
/// 6704): nothing of it has happened. Both times the whole may begin again (F393).
pub fn is_held(e: &io::Error) -> bool {
    matches!(e.raw_os_error(), Some(5 | 32 | 33 | 1224 | 6701 | 6704 | 6800))
}

/// Somebody has it open and lets nobody else read or write it.
pub fn is_shut(e: &io::Error) -> bool {
    matches!(e.raw_os_error(), Some(32 | 33))
}

/// When a file was last changed in any way. Its time of writing can be old though somebody has just put it there (F156).
pub fn changed(path: &Path) -> io::Result<SystemTime> {
    changed_at(&OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES).open(path)?)
}
pub fn changed_at(file: &File) -> io::Result<SystemTime> {
    let mut info = FILE_BASIC_INFO::default();
    let (to, size) = ((&raw mut info).cast(), size_of::<FILE_BASIC_INFO>() as u32);
    check(unsafe { GetFileInformationByHandleEx(file.as_raw_handle(), FileBasicInfo, to, size) })?;
    Ok(time(info.ChangeTime.max(0) as u64))
}

fn info(file: &File) -> Option<BY_HANDLE_FILE_INFORMATION> {
    let mut m = BY_HANDLE_FILE_INFORMATION::default();
    (unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut m) } != 0).then_some(m)
}

/// Which file this is: its drive and its number there. All its names and handles have the same one. `None`: this drive has no numbers.
pub fn number(file: &File) -> Option<(u64, u64)> {
    let m = info(file)?;
    let n = u64::from(m.nFileIndexHigh) << 32 | u64::from(m.nFileIndexLow);
    (n != 0 && n != u64::MAX).then_some((m.dwVolumeSerialNumber.into(), n))
}

/// Bytes that would be free without this name: a file with four names counts a quarter for each.
pub fn size(file: &Path) -> u64 {
    let Some(m) = File::open(file).ok().and_then(|f| info(&f)) else { return 0 };
    let bytes = u64::from(m.nFileSizeHigh) << 32 | u64::from(m.nFileSizeLow);
    bytes / u64::from(m.nNumberOfLinks.max(1))
}

/// Several files written in one move: until `commit` nobody else sees a byte of it, and nobody else can write to these files.
/// Dropped, or the program killed: nothing has happened. An old interface of NTFS; `save.rs` has the test that turns red when
/// Windows drops it.
pub struct Transaction(OwnedHandle);

impl Transaction {
    pub fn new() -> io::Result<Transaction> {
        owned(unsafe { CreateTransaction(null_mut(), null_mut(), 0, 0, 0, 0, null()) })
            .map(Transaction)
    }

    /// `new`: the file must not exist yet; else it must. Close it before `commit`.
    pub fn file(&self, path: &Path, new: bool) -> io::Result<File> {
        let (path, all, no) = (wide(path), self.0.as_raw_handle(), null_mut());
        let rights = GENERIC_READ | GENERIC_WRITE;
        let others = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE; // they may, until we write
        let how = if new { CREATE_NEW } else { OPEN_EXISTING };
        let (path, none) = (path.as_ptr(), null());
        owned(unsafe {
            CreateFileTransactedW(path, rights, others, none, how, 0, no, all, null(), null())
        })
        .map(File::from)
    }

    /// The folders this file will lie in, as far as they are missing.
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

    pub fn delete(&self, path: &Path) -> io::Result<()> {
        check(unsafe { DeleteFileTransactedW(wide(path).as_ptr(), self.0.as_raw_handle()) })
    }

    pub fn commit(self) -> io::Result<()> {
        check(unsafe { CommitTransaction(self.0.as_raw_handle()) })
    }
}

/// Does the drive of this folder know transactions? NTFS does; a USB stick or a network folder does not.
pub fn has_transactions(dir: &Path) -> bool {
    let (mut root, mut flags, name, no) = ([0u16; 261], 0, null_mut(), null_mut());
    unsafe {
        GetVolumePathNameW(wide(dir).as_ptr(), root.as_mut_ptr(), 261) != 0
            && GetVolumeInformationW(root.as_ptr(), name, 0, no, no, &mut flags, name, 0) != 0
            && flags & 0x0020_0000 != 0 // FILE_SUPPORTS_TRANSACTIONS
    }
}

pub fn disk(dir: &Path) -> f64 {
    let mut free = 0;
    unsafe { GetDiskFreeSpaceExW(wide(dir).as_ptr(), &mut free, null_mut(), null_mut()) };
    free as f64 / GB
}

/// GB of memory nobody uses, and GB Windows can still promise to programs. Unknown counts as none: no Studio starts.
pub fn memory() -> (f64, f64) {
    let mut m =
        MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut m) };
    (m.ullAvailPhys as f64 / GB, m.ullAvailPageFile as f64 / GB)
}

/// GB of memory built into this PC, also what Windows keeps for itself; 0 when it does not say.
pub fn installed() -> f64 {
    let mut kb = 0;
    unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) };
    kb as f64 * 1024.0 / GB
}

/// Milliseconds since this PC was started.
pub fn uptime() -> u64 {
    unsafe { GetTickCount64() }
}

/// Seconds that the processors have had nothing to do, all of them together, since the PC was started.
pub fn idle() -> f64 {
    let mut t = FILETIME::default();
    unsafe { GetSystemTimes(&mut t, null_mut(), null_mut()) };
    (u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)) as f64 / 1e7
}

/// Like `2026-12-23`.
pub fn today() -> String {
    let mut t = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut t) };
    format!("{}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}

/// Started by a click: whoever does that says how the window shall be shown, and gives nothing to print to. An agent's program that gives
/// nothing either says no word of a window. No black box comes with the click (icon/kit.manifest).
pub fn by_icon() -> bool {
    let mut start = STARTUPINFOW::default();
    unsafe {
        GetStartupInfoW(&mut start);
        let shown = start.dwFlags & STARTF_USESHOWWINDOW != 0 && start.wShowWindow != 0;
        shown && GetFileType(io::stdout().as_raw_handle()) == FILE_TYPE_UNKNOWN
    }
}

/// Starts a program that lives on when we end, out of the job of the agent's shell (F146).
pub fn start_alone(exe: &Path, args: &[&str], cwd: &Path) -> io::Result<()> {
    // Some shells do not let their children out (error 5): then it ends with that shell, and the next call starts another one.
    create(exe, args, cwd, null_mut(), CREATE_BREAKAWAY_FROM_JOB)
        .or_else(|_| create(exe, args, cwd, null_mut(), 0))
        .map(drop)
}

/// Itself, its first thread, its number.
type New = (OwnedHandle, OwnedHandle, u32);

/// A program without a window that gets none of our handles: one of them can be the output of some other call, and whoever reads that would wait
/// for this program, too (F147; 59 of 72 calls sent at once hung). Only a Studio stands behind everything else on the processor: the hub, and the
/// link that it starts, need next to nothing, and need it at once (F347).
fn create(exe: &Path, args: &[&str], cwd: &Path, desktop: *mut u16, how: u32) -> io::Result<New> {
    let args: String = args.iter().map(|a| format!(" \"{a}\"")).collect();
    let mut line = wide(format!("\"{}\"{args}", exe.display()).as_ref());
    unsafe {
        let mut start = STARTUPINFOEXW::default();
        start.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        start.StartupInfo.lpDesktop = desktop;
        // All desktops share one mouse pointer, and a game would hold the owner's (F169). So Studio gets one handle after all, and that one
        // alone: our window station without the right to change it (0x10). It takes it because the name of its desktop has no station in front.
        let (us, mut station) = (GetCurrentProcess(), null_mut());
        let (rights, studio) = (0xF037F & !0x10, !desktop.is_null());
        let rank = if studio { BELOW_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS };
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
        let mut made = PROCESS_INFORMATION::default();
        check(CreateProcessW(
            wide(exe).as_ptr(),
            line.as_mut_ptr(),
            null(),
            null(),
            studio.into(),
            how | rank | CREATE_NO_WINDOW | EXTENDED_STARTUPINFO_PRESENT,
            null(),
            wide(cwd).as_ptr(),
            (&raw const start).cast(),
            &mut made,
        ))?;
        Ok((owned(made.hProcess)?, owned(made.hThread)?, made.dwProcessId))
    }
}

/// Studio as `Program::start` made it, in a job object of Windows together with all it starts itself (the crash handler).
pub struct Program {
    process: OwnedHandle,
    group: OwnedHandle,
    pub pid: u32,
    /// What it plays now, for the board: `play.rs` says it, the hub reads it once a second.
    pub part: Mutex<String>,
    /// That part plays in a game, so all of the place is loaded.
    pub game: AtomicBool,
}

impl Program {
    /// On a desktop nobody sees, so not even a crash window reaches the owner's screen; behind everything else on the processor;
    /// with `gb` of memory at most. It outlives us until `holds` says otherwise: nobody may be killed while it signs in (F24).
    pub fn start(exe: &Path, args: &[&str], cwd: &Path, gb: f64) -> io::Result<Program> {
        let mut desktop = wide("kit".as_ref());
        unsafe {
            // It lives as long as somebody holds it (F168), so its handle is never closed.
            let desk = CreateDesktopW(desktop.as_ptr(), null(), null(), 0, GENERIC_ALL, null());
            check((!desk.is_null()).into())?;
            let group = group(gb, false)?;
            let new = create(exe, args, cwd, desktop.as_mut_ptr(), CREATE_SUSPENDED)?;
            let (process, thread, pid) = new;
            let its = process.as_raw_handle();
            let grouped = check(AssignProcessToJobObject(group.as_raw_handle(), its));
            if grouped.is_err() || ResumeThread(thread.as_raw_handle()) == u32::MAX {
                TerminateProcess(its, 1);
                return Err(grouped.err().unwrap_or_else(io::Error::last_os_error));
            }
            Ok(Program { process, group, pid, part: Mutex::default(), game: false.into() })
        }
    }

    /// From now on it may take so much, and `with_us`: Windows ends it when we end, however we end. Not while it or programs it has
    /// started sign in: nobody may be killed then (F24).
    pub fn holds(&self, gb: f64, with_us: bool) -> io::Result<()> {
        limit(&self.group, gb, with_us)
    }

    pub fn lives(&self) -> bool {
        lives(&self.process, 0)
    }

    /// Ends it and all it started, and waits until their files are free. Gives back their numbers, its own also when it had died before: nobody
    /// else gets one as long as its handle is held.
    pub fn end(&self) -> Vec<(u32, OwnedHandle)> {
        let its = |pid| Some((pid, process(pid, PROCESS_SYNCHRONIZE)?));
        let itself = self.process.try_clone().map(|its| (self.pid, its));
        let all: Vec<_> = self.pids().into_iter().filter_map(its).chain(itself).collect();
        unsafe { TerminateJobObject(self.group.as_raw_handle(), 1) };
        all.iter().for_each(|(_, its)| _ = lives(its, 10_000));
        all
    }

    /// Itself and all it has started that still lives.
    pub fn pids(&self) -> Vec<u32> {
        let mut list = [0usize; 65]; // how many, then each
        self.ask(JobObjectBasicProcessIdList, &mut list);
        list[1..].iter().map(|pid| *pid as u32).take_while(|pid| *pid != 0).collect()
    }

    /// Beside everybody's programs, or behind them, as at its start. What it starts later stands where it stands.
    pub fn rank(&self, beside: bool) {
        let class = if beside { NORMAL_PRIORITY_CLASS } else { BELOW_NORMAL_PRIORITY_CLASS };
        for h in self.pids().into_iter().filter_map(|pid| process(pid, PROCESS_SET_INFORMATION)) {
            unsafe { SetPriorityClass(h.as_raw_handle(), class) };
        }
    }

    /// While it only waits, 0.6 GB of what it holds stay as they are, and Windows packs the rest to a quarter (F360).
    pub fn rests(&self, yes: bool) {
        let rights = PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION;
        let how =
            if yes { QUOTA_LIMITS_HARDWS_MAX_ENABLE } else { QUOTA_LIMITS_HARDWS_MAX_DISABLE };
        if let Some(h) = process(self.pid, rights) {
            unsafe { SetProcessWorkingSetSizeEx(h.as_raw_handle(), 1 << 20, 600 << 20, how) };
        }
    }

    /// All that it and its copies hold leaves their memory, and what they touch comes back at once. The rest Windows packs to a quarter, a GB
    /// in 3 s, with one processor (F361).
    pub fn pack(&self) {
        let rights = PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION;
        for h in self.pids().into_iter().filter_map(|pid| process(pid, rights)) {
            unsafe { K32EmptyWorkingSet(h.as_raw_handle()) };
        }
    }

    /// Seconds of one core it has used since it was started.
    pub fn cpu(&self) -> f64 {
        let mut a = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        self.ask(JobObjectBasicAccountingInformation, &mut a);
        (a.TotalUserTime + a.TotalKernelTime) as f64 / 1e7
    }

    fn ask<T>(&self, kind: JOBOBJECTINFOCLASS, to: &mut T) {
        ask(&self.group, kind, to);
    }

    /// The GB that it and its copies may have, if they have ever come up to that.
    pub fn used_up(&self) -> Option<f64> {
        used_up(&self.group)
    }

    /// GB of memory that nobody else can have meanwhile, and GB Windows has promised it (`PrivateUsage`), of all its programs (F136).
    pub fn gb(&self) -> (f64, f64) {
        let (gb, promised) =
            self.pids().into_iter().filter_map(mem).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        (gb as f64 / GB, promised as f64 / GB)
    }
}

fn mem(pid: u32) -> Option<(usize, usize)> {
    let mut m = PROCESS_MEMORY_COUNTERS_EX2::default();
    let (h, size) = (process(pid, PROCESS_QUERY_LIMITED_INFORMATION)?, size_of_val(&m));
    m.cb = size as u32;
    unsafe { K32GetProcessMemoryInfo(h.as_raw_handle(), (&raw mut m).cast(), size as u32) };
    Some((m.PrivateWorkingSetSize, m.PrivateUsage))
}

fn lives(process: &OwnedHandle, ms: u32) -> bool {
    unsafe { WaitForSingleObject(process.as_raw_handle(), ms) == WAIT_TIMEOUT }
}

/// Programs that have `gb` of memory together. `with_us`: Windows ends them when we end.
fn group(gb: f64, with_us: bool) -> io::Result<OwnedHandle> {
    let group = owned(unsafe { CreateJobObjectW(null(), null()) })?;
    limit(&group, gb, with_us).map(|()| group)
}
fn limit(group: &OwnedHandle, gb: f64, with_us: bool) -> io::Result<()> {
    let mut l = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    let ends = if with_us { JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE } else { 0 };
    l.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_JOB_MEMORY | ends;
    l.JobMemoryLimit = (gb * GB) as usize;
    let (kind, size) = (JobObjectExtendedLimitInformation, size_of_val(&l) as u32);
    let group = group.as_raw_handle();
    check(unsafe { SetInformationJobObject(group, kind, (&raw const l).cast(), size) })
}

fn ask<T>(group: &OwnedHandle, kind: JOBOBJECTINFOCLASS, to: &mut T) {
    let (group, size) = (group.as_raw_handle(), size_of::<T>() as u32);
    unsafe { QueryInformationJobObject(group, kind, (&raw mut *to).cast(), size, null_mut()) };
}

/// Windows does not count what it refuses, and the bit that was too much may have been a big one: so a little below is there, too (F404).
fn used_up(group: &OwnedHandle) -> Option<f64> {
    let mut l = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    ask(group, JobObjectExtendedLimitInformation, &mut l);
    let (most, peak) = (l.JobMemoryLimit as f64 / GB, l.PeakJobMemoryUsed as f64 / GB);
    (peak > 0.95 * most).then_some(most)
}

/// Runs a small program of our own to its end. It gets no more than `gb` of memory, and ends when we end.
pub fn output_within(command: &mut Command, gb: f64) -> io::Result<Output> {
    let command = no_window(command).stdin(Stdio::null()).stdout(Stdio::piped());
    let child = command.stderr(Stdio::piped()).spawn()?;
    let group = group(gb, true)?;
    unsafe { AssignProcessToJobObject(group.as_raw_handle(), child.as_raw_handle()) }; // it may have ended already
    child.wait_with_output()
}

pub fn no_window(command: &mut Command) -> &mut Command {
    command.creation_flags(CREATE_NO_WINDOW)
}

/// One at a time on the whole PC, whoever it is. Windows gives a lock back when its holder dies. Only the thread that took it can give it
/// back, so it can not be sent to another one.
pub struct Lock(OwnedHandle, PhantomData<*const ()>);
/// A Studio starts (F20).
pub const START: &str = "Local\\kit-lab-one-start";
/// A new Studio looks for its number on the link.
pub const WHOSE: &str = "Local\\kit-whose-number";

impl Lock {
    pub fn take(name: &str, limit: Duration) -> io::Result<Lock> {
        let h = owned(unsafe { CreateMutexW(null(), 0, wide(name.as_ref()).as_ptr()) })?;
        match unsafe { WaitForSingleObject(h.as_raw_handle(), limit.as_millis() as u32) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Lock(h, PhantomData)),
            _ => Err(io::ErrorKind::TimedOut.into()),
        }
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        unsafe { ReleaseMutex(self.0.as_raw_handle()) };
    }
}

/// The program started next gets this end of the pipe, too, and holds it for as long as it lives.
pub fn inherited(end: &io::PipeWriter) -> io::Result<()> {
    let flag = HANDLE_FLAG_INHERIT;
    check(unsafe { SetHandleInformation(end.as_raw_handle(), flag, flag) })
}

fn process(pid: u32, rights: u32) -> Option<OwnedHandle> {
    owned(unsafe { OpenProcess(rights, 0, pid) }).ok()
}

pub fn programs() -> Vec<(u32, PathBuf)> {
    let (mut all, mut bytes) = (vec![0u32; 16384], 0);
    unsafe { K32EnumProcesses(all.as_mut_ptr(), (all.len() * 4) as u32, &mut bytes) };
    all.truncate(bytes as usize / 4);
    let path = |pid: u32| {
        let h = process(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
        let (h, mut name, mut n) = (h.as_raw_handle(), [0u16; 1024], 1024);
        check(unsafe { QueryFullProcessImageNameW(h, 0, name.as_mut_ptr(), &mut n) }).ok()?;
        Some((pid, OsString::from_wide(&name[..n as usize]).into()))
    };
    all.into_iter().filter_map(path).collect()
}

/// When a program was started. `None`: it is gone, or not ours to ask.
pub fn born(pid: u32) -> Option<SystemTime> {
    times(pid).map(|t| time(t[0]))
}

/// Seconds of one core that this one program has used since its start.
pub fn burnt(pid: u32) -> Option<f64> {
    times(pid).map(|t| (t[2] + t[3]) as f64 / 1e7)
}

/// Its start, its end, and what it has used of the processor: inside Windows, and by itself.
fn times(pid: u32) -> Option<[u64; 4]> {
    let h = process(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let [mut a, mut b, mut c, mut d] = [FILETIME::default(); 4];
    check(unsafe { GetProcessTimes(h.as_raw_handle(), &mut a, &mut b, &mut c, &mut d) }).ok()?;
    Some([a, b, c, d].map(|t| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)))
}

/// The program that listens on this port of the PC.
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

/// A program that nobody holds any more. While we have this, its number belongs to nobody else.
pub struct Left(OwnedHandle);
impl Left {
    pub fn hold(pid: u32) -> Option<Left> {
        process(pid, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE).map(Left)
    }
    pub fn lives(&self) -> bool {
        lives(&self.0, 0)
    }
    pub fn end(&self) {
        unsafe { TerminateProcess(self.0.as_raw_handle(), 1) };
        lives(&self.0, 10_000);
    }
}

/// The piece `[x, y, wide, high]` (shares of the whole) of a JPEG or PNG in its own size, or all of it, `most` wide at most, as a new file: a PNG
/// or a BMP when its name ends so, else a JPEG. By GDI+, which every Windows has. Gives the new size and the mean brightness of 16 x 9 dots,
/// 0 to 255. Of a film (.mp4) its first picture; Studio makes that a few rows lower, so it gets `shape` times its width as height again (0: as it is).
pub fn picture(
    from: &Path,
    piece: Option<[f64; 4]>,
    most: f64,
    shape: f64,
    to: &Path,
) -> Result<(i32, i32, u32), String> {
    use std::result::Result::Ok; // GDI+ has an `Ok` of its own
    use windows_sys::Win32::Graphics::GdiPlus::*;
    const RGB24: i32 = 0x21808;
    const RGB32: i32 = 0x22009;
    let film = from.extension().is_some_and(|e| e == "mp4").then(|| first_of(from)).flatten();
    let ends = |e: &str| to.extension().is_some_and(|t| t.eq_ignore_ascii_case(e));
    // Windows' own numbers for its writers.
    let kind = u128::from(!ends("bmp")) * if ends("png") { 6 } else { 1 };
    let kind = GUID::from_u128(0x557cf400_1a04_11d3_9a73_0000f81ef32e + (kind << 96));
    let start = GdiplusStartupInput { GdiplusVersion: 1, ..Default::default() };
    let (mut token, mut old, mut new, mut on) = (0, null_mut(), null_mut(), null_mut());
    let (mut w, mut h) = (0, 0);
    unsafe {
        GdiplusStartup(&mut token, &start, null_mut());
        match &film {
            Some((dots, w, h, row)) => {
                let top = if *row < 0 { (h - 1) * -row } else { 0 };
                let dots = dots.as_ptr().add(top as usize);
                GdipCreateBitmapFromScan0(*w, *h, *row, RGB32, dots, &mut old)
            }
            None => GdipCreateBitmapFromFile(wide(from).as_ptr(), &mut old),
        };
        GdipGetImageWidth(old.cast(), &mut w);
        GdipGetImageHeight(old.cast(), &mut h);
        let (all_w, all_h) = (w as f64, h as f64);
        let [x, y, w, h] = piece.unwrap_or([0.0, 0.0, 1.0, 1.0]);
        let [x, y, w, h] = [x * all_w, y * all_h, w * all_w, h * all_h];
        let by = if piece.is_none() { (most / w).min(1.0) } else { 1.0 };
        let tall = if film.is_some() && shape > 0.0 { shape * all_w / all_h } else { 1.0 };
        let [x, y, w, h, tw, th] = [x, y, w, h, w * by, h * by * tall].map(|n| n.round() as i32);
        GdipCreateBitmapFromScan0(tw, th, 0, RGB24, null(), &mut new);
        GdipGetImageGraphicsContext(new.cast(), &mut on);
        GdipSetInterpolationMode(on, InterpolationModeHighQualityBicubic);
        GdipSetPixelOffsetMode(on, PixelOffsetModeHalf);
        let (all, no) = (old.cast(), null_mut());
        GdipDrawImageRectRectI(on, all, 0, 0, tw, th, x, y, w, h, UnitPixel, null(), 0, no);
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
            n => Err(format!("Windows can not make the picture {} (GDI+: {n})", to.display())),
        }
    }
}

/// An object of Windows' services for sound and film: a table of functions that take whole words.
struct Com(*mut c_void);
impl Com {
    /// Function `n` of its table. None of them takes more than six words; Windows does not look at those too many.
    unsafe fn call(&self, n: usize, words: &[usize]) -> bool {
        type W = usize;
        type F = unsafe extern "system" fn(*mut c_void, W, W, W, W, W, W) -> i32;
        let mut w = [0; 6];
        w[..words.len()].copy_from_slice(words);
        let [a, b, c, d, e, f] = w;
        unsafe { (*(*(self.0 as *const *const F)).add(n))(self.0, a, b, c, d, e, f) >= 0 }
    }
    /// The object that function `n` hands out; its place is the word behind `w`.
    unsafe fn get(&self, n: usize, w: &[usize]) -> Option<Com> {
        let mut out = null_mut::<c_void>();
        let all = [w, &[&raw mut out as usize]].concat();
        (unsafe { self.call(n, &all) } && !out.is_null()).then(|| Com(out)) // not then_some: that makes it first, and to let go of nothing is a crash
    }
    unsafe fn number(&self, n: usize) -> u32 {
        let mut out = 0u32;
        unsafe { self.call(n, &[&raw mut out as usize]) };
        out
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { self.call(2, &[]) };
    }
}

#[link(name = "mfplat", kind = "raw-dylib")]
unsafe extern "system" {
    fn MFStartup(version: u32, light: u32) -> i32;
    fn MFCreateAttributes(out: *mut *mut c_void, size: u32) -> i32;
    fn MFCreateMediaType(out: *mut *mut c_void) -> i32;
}
#[link(name = "mfreadwrite", kind = "raw-dylib")]
unsafe extern "system" {
    fn MFCreateSourceReaderFromURL(
        film: *const u16,
        how: *mut c_void,
        out: *mut *mut c_void,
    ) -> i32;
}

/// The first picture of a film: four bytes a dot, wide, high, and bytes from one row to the next (below 0: the lowest row comes first).
fn first_of(film: &Path) -> Option<(Vec<u8>, i32, i32, i32)> {
    const CONVERTS: GUID = GUID::from_u128(0xFB394F3D_CCF1_42EE_BBB3_F9B845D5681D);
    const MAJOR: GUID = GUID::from_u128(0x48EBA18E_F8C9_4687_BF11_0A74C9F96A8F);
    const MINOR: GUID = GUID::from_u128(0xF7E34C9A_42E8_4714_B74B_CB29D72C35E5);
    const SIZE: GUID = GUID::from_u128(0x1652C33D_D6B2_4012_B834_72030849A37D);
    const ROW: GUID = GUID::from_u128(0x644B4E48_1E02_4516_B0EB_C01CA9D49AC6);
    const VIDEO: GUID = GUID::from_u128(0x73646976_0000_0010_8000_00AA00389B71);
    const RGB32: GUID = GUID::from_u128(0x00000016_0000_0010_8000_00AA00389B71);
    const PICTURES: usize = 0xFFFF_FFFC; // the first track that has some
    let id = |g: &'static GUID| &raw const *g as usize;
    let made = |f: &dyn Fn(*mut *mut c_void) -> i32| {
        let mut out = null_mut();
        (f(&mut out) >= 0 && !out.is_null()).then(|| Com(out))
    };
    unsafe {
        CoInitializeEx(null(), 0);
        MFStartup(0x20070, 1);
        let how = made(&|out| MFCreateAttributes(out, 1))?;
        how.call(21, &[id(&CONVERTS), 1]);
        let dots = made(&|out| MFCreateMediaType(out))?;
        dots.call(24, &[id(&MAJOR), id(&VIDEO)]);
        dots.call(24, &[id(&MINOR), id(&RGB32)]);
        let name = wide(film);
        let film = made(&|out| MFCreateSourceReaderFromURL(name.as_ptr(), how.0, out))?;
        film.call(7, &[PICTURES, 0, dots.0 as usize]).then_some(())?;
        // It says something else first now and then, with no picture
        let (mut word, mut time) = ([0u32; 2], 0u64);
        let more = [&raw mut word[0] as usize, &raw mut word[1] as usize, &raw mut time as usize];
        let one = (0..9).find_map(|_| film.get(9, &[&[PICTURES, 0][..], &more].concat()))?;
        let (kind, held) = (film.get(6, &[PICTURES])?, one.get(41, &[])?);
        let (mut size, mut row, mut at, mut long) = (0u64, 0i32, null::<u8>(), 0u32);
        kind.call(8, &[id(&SIZE), &raw mut size as usize]);
        kind.call(7, &[id(&ROW), &raw mut row as usize]);
        held.call(3, &[&raw mut at as usize, 0, &raw mut long as usize]);
        let (w, h) = ((size >> 32) as i32, size as i32);
        let wide = row.unsigned_abs();
        let rows = u64::from(wide) * h.max(0) as u64;
        let whole = !at.is_null() && w > 0 && wide / 4 >= w as u32 && rows == u64::from(long);
        let all = whole.then(|| std::slice::from_raw_parts(at, long as usize).to_vec());
        held.call(4, &[]);
        Some((all?, w, h, row))
    }
}

/// Does `work`, and puts one text of this Windows user's registry back as it was before. One after the other, else the second keeps what
/// the first has set.
pub fn keeps<T>(key: &str, name: &str, work: impl FnOnce() -> T) -> T {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (key, name, user) = (wide(key.as_ref()), wide(name.as_ref()), HKEY_CURRENT_USER);
    let (key, name, mut was) = (key.as_ptr(), name.as_ptr(), [0u16; 64]);
    let (to, mut size) = (was.as_mut_ptr().cast(), size_of_val(&was) as u32);
    let had = unsafe { RegGetValueW(user, key, name, RRF_RT_REG_SZ, null_mut(), to, &mut size) };
    let done = work();
    match had {
        ERROR_SUCCESS => unsafe {
            RegSetKeyValueW(user, key, name, REG_SZ, was.as_ptr().cast(), size)
        },
        ERROR_FILE_NOT_FOUND => unsafe { RegDeleteKeyValueW(user, key, name) },
        other => other,
    };
    done
}

/// Switches a program's sound off in Windows' own mixer. Windows keeps that for its path: every later Studio from our folder, a player's
/// copy too, is silent from its first second, and the owner's keeps its sound (F264). `false`: it has no switch there yet.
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
            Some(ours && session.get(0, &[id(&VOLUME)])?.call(5, &[1]))
        };
        Some((0..sessions.number(3) as usize).filter_map(one).filter(|off| *off).count())
    };
    unsafe {
        CoInitializeEx(null(), 0);
        if CoCreateInstance(&DEVICES, null_mut(), CLSCTX_ALL, &LIST, &mut list) < 0 {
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

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetDoubleClickTime, SetDoubleClickTime};

    /// Red when a save is refused for good because Windows has dropped its transaction in the middle: nothing has happened, so it may begin again.
    #[test]
    fn a_dropped_transaction_is_no_refusal() {
        use {std::io::Write, windows_sys::Win32::Storage::FileSystem::RollbackTransaction};
        let file = std::env::temp_dir().join(format!("kit-test-dropped-{}", std::process::id()));
        std::fs::write(&file, "his").unwrap();
        let one = Transaction::new().unwrap();
        let mut f = one.file(&file, false).unwrap();
        f.write_all(b"ours").unwrap();
        check(unsafe { RollbackTransaction(one.0.as_raw_handle()) }).unwrap();
        let late = [f.write_all(b"ours").err(), one.file(&file, false).err(), {
            drop(f);
            one.commit().err()
        }];
        assert!(late.iter().all(|e| e.as_ref().is_some_and(is_held)), "{late:?}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "his");
        let _ = std::fs::remove_file(file);
    }

    /// Red when a film gives no picture, or one on its head, or one of another shape than the screen. This one is white above and black below.
    #[test]
    fn the_first_picture_of_a_film() {
        let dir = std::env::temp_dir().join(format!("kit-test-film-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let [film, half, whole] = ["film.mp4", "half.png", "whole.bmp"].map(|f| dir.join(f));
        std::fs::write(&film, include_bytes!("../lab/shot/film.mp4")).unwrap();
        let bright = |y| picture(&film, Some([0.0, y, 1.0, 0.5]), 9.0, 0.0, &half).unwrap();
        assert!(matches!(bright(0.0), (64, 32, 250..)), "{:?}", bright(0.0));
        assert!(matches!(bright(0.5), (64, 32, ..5)), "{:?}", bright(0.5));
        assert_eq!(picture(&film, None, f64::MAX, 1.25, &whole).map(|p| (p.0, p.1)), Ok((64, 80)));
        assert!(std::fs::read(&whole).unwrap().starts_with(b"BM"));
        std::fs::write(&film, "no film").unwrap();
        assert!(picture(&film, None, 9.0, 0.0, &half).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Red when a ring between two waits is lost, or when a folder that can not be watched stops somebody for longer than his own pause.
    #[test]
    fn what_rings_between_two_waits_ends_the_next_one() {
        let dir = std::env::temp_dir().join(format!("kit-test-watch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (bell, long) = (Bell::new().unwrap(), Duration::from_secs(30));
        let began = std::time::Instant::now();
        let mut watch = Watch::new(&dir);
        for _ in 0..3 {
            std::fs::write(dir.join("812"), "").unwrap();
            watch.wait(Some(&bell), long);
            bell.ring();
            watch.wait(Some(&bell), long);
            std::fs::remove_file(dir.join("812")).unwrap();
            watch.wait(None, long);
        }
        std::fs::remove_dir_all(&dir).unwrap();
        Watch::new(&dir).wait(Some(&bell), long);
        assert!(began.elapsed() < long, "a ring was lost");
    }

    /// Red when a program that was refused memory at our own limit passes for one that hangs, or one far below it for one that was refused.
    #[test]
    fn who_has_used_up_what_we_give() {
        let eats = |code: &str| {
            let group = group(0.25, true).unwrap();
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-Command", code]).stdin(Stdio::piped());
            let mut child =
                no_window(&mut c).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
            check(unsafe {
                AssignProcessToJobObject(group.as_raw_handle(), child.as_raw_handle())
            })
            .unwrap();
            drop(child.stdin.take());
            child.wait().unwrap();
            used_up(&group)
        };
        let much = "$a = @(); foreach ($i in 1..60) { $a += ,(New-Object byte[] 8MB) }";
        assert_eq!((eats("1"), eats(much)), (None, Some(0.25)));
    }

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
        assert_eq!(program.end().last().map(|p| p.0), Some(program.pid), "it had died before");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Red when `gb()` stops reading `PrivateUsage` alongside `PrivateWorkingSetSize`.
    #[test]
    fn process_memory_reads_both_held_and_promised() {
        use windows_sys::Win32::System::Memory::{
            MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
        };
        let size = 64 << 20;
        let before = mem(std::process::id()).unwrap();
        let p = unsafe { VirtualAlloc(null(), size, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) };
        assert!(!p.is_null(), "VirtualAlloc failed");
        let after = mem(std::process::id()).unwrap();
        unsafe { VirtualFree(p, 0, MEM_RELEASE) };
        let (held, promised) = (after.0.saturating_sub(before.0), after.1.saturating_sub(before.1));
        assert!(
            after.0 > 0 && promised >= 48 << 20 && held < 16 << 20,
            "before={before:?} after={after:?} delta=({held}, {promised})"
        );
    }
}
