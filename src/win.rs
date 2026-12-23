//! Every call to Windows, one small function each, with a stand-in for other systems so that the rest builds and passes its tests there.

use std::fs::File;
use std::io;
use std::path::Path;
#[cfg(windows)]
use std::ptr::{null, null_mut};
#[cfg(windows)]
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*};
#[cfg(windows)]
use windows_sys::core::BOOL;

/// Opens a file for reading so that nobody can write into it, replace it or take it away meanwhile. An error while a writer has it.
#[cfg(windows)]
pub fn open_unwritten(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
}
#[cfg(not(windows))]
pub fn open_unwritten(path: &Path) -> io::Result<File> {
    File::open(path)
}

/// A path as Windows wants it: 16-bit letters and a zero.
#[cfg(windows)]
pub fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str().encode_wide().chain([0]).collect()
}
#[cfg(windows)]
fn check(ok: BOOL) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Several files written in one move: until `commit` nobody else sees a byte of it, and nobody else can write to these files.
/// Dropped, or the program killed: nothing has happened. An old interface of NTFS; `save.rs` has the test that turns red when
/// Windows drops it. The stand-in for other systems writes at once.
#[cfg(windows)]
pub struct Transaction(std::os::windows::io::OwnedHandle);
#[cfg(not(windows))]
pub struct Transaction;

impl Transaction {
    #[cfg(windows)]
    pub fn new() -> io::Result<Transaction> {
        use std::os::windows::io::{FromRawHandle, OwnedHandle};
        let h = unsafe { CreateTransaction(null_mut(), null_mut(), 0, 0, 0, 0, null()) };
        if h == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        Ok(Transaction(unsafe { OwnedHandle::from_raw_handle(h) }))
    }

    /// `new`: the file must not exist yet; else it must. Close it before `commit`.
    #[cfg(windows)]
    pub fn file(&self, path: &Path, new: bool) -> io::Result<File> {
        use std::os::windows::io::{AsRawHandle, FromRawHandle};
        let h = unsafe {
            CreateFileTransactedW(
                wide(path).as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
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

    #[cfg(windows)]
    pub fn commit(self) -> io::Result<()> {
        use std::os::windows::io::AsRawHandle;
        check(unsafe { CommitTransaction(self.0.as_raw_handle()) })
    }

    #[cfg(not(windows))]
    pub fn new() -> io::Result<Transaction> {
        Ok(Transaction)
    }
    #[cfg(not(windows))]
    pub fn file(&self, path: &Path, new: bool) -> io::Result<File> {
        File::options()
            .read(true)
            .write(true)
            .create_new(new)
            .open(path)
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

/// GB of memory nobody uses, and GB Windows can still promise to programs.
#[cfg(windows)]
pub fn memory() -> (f64, f64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return (0.0, 0.0); // unknown counts as none: no Studio starts
    }
    (m.ullAvailPhys as f64 / GB, m.ullAvailPageFile as f64 / GB)
}
#[cfg(not(windows))]
pub fn memory() -> (f64, f64) {
    (64.0, 64.0)
}
#[cfg(windows)]
const GB: f64 = (1u64 << 30) as f64;

/// GB of its own that a process holds, and the processor seconds it has used.
#[cfg(windows)]
pub fn usage(pid: u32) -> Option<(f64, f64)> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::{ProcessStatus::*, Threading::*};
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return None;
    }
    let h = unsafe { OwnedHandle::from_raw_handle(h) };
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    let mut t = [FILETIME::default(); 4];
    let [a, b, kernel, user] = &mut t;
    let ok = unsafe {
        GetProcessMemoryInfo(h.as_raw_handle(), (&raw mut m).cast(), size) != 0
            && GetProcessTimes(h.as_raw_handle(), a, b, kernel, user) != 0
    };
    let seconds = |t: &FILETIME| {
        ((u64::from(t.dwHighDateTime) << 32) + u64::from(t.dwLowDateTime)) as f64 / 1e7
    };
    ok.then(|| (m.PrivateUsage as f64 / GB, seconds(kernel) + seconds(user)))
}
#[cfg(not(windows))]
pub fn usage(_: u32) -> Option<(f64, f64)> {
    None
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

/// Starts a program that lives on when we end: no window, below normal priority, out of the job of the agent's shell (F146),
/// and without our own output, else whoever reads that would wait for this program too (F147).
#[cfg(windows)]
pub fn start_alone(command: &mut std::process::Command) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    use windows_sys::Win32::System::{Console::*, Threading::*};
    for which in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        unsafe { SetHandleInformation(GetStdHandle(which), HANDLE_FLAG_INHERIT, 0) };
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let quiet = CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS;
    // Some shells do not let their children out (error 5): then it ends with that shell, and the next call starts another one.
    let out = command
        .creation_flags(quiet | CREATE_BREAKAWAY_FROM_JOB)
        .spawn();
    out.or_else(|_| command.creation_flags(quiet).spawn())
        .map(drop)
}
#[cfg(not(windows))]
pub fn start_alone(command: &mut std::process::Command) -> io::Result<()> {
    command.spawn().map(drop)
}

/// Is this the error of a file that somebody else has in his hand just now?
pub fn is_held(e: &io::Error) -> bool {
    cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33 | 1224 | 6800))
}
