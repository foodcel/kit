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

/// Is this the error of a file that somebody else has in his hand just now?
pub fn is_held(e: &io::Error) -> bool {
    cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33 | 1224 | 6800))
}
