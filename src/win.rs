//! Every call to Windows, one small function each, with a stand-in for other systems so that the rest builds and passes its tests there.

use std::fs::File;
use std::io;
use std::path::Path;

/// Opens a file for reading so that nobody can write into it, replace it or take it away meanwhile. An error while a writer has it.
#[cfg(windows)]
pub fn open_unwritten(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
}
#[cfg(not(windows))]
pub fn open_unwritten(path: &Path) -> io::Result<File> {
    File::open(path)
}
