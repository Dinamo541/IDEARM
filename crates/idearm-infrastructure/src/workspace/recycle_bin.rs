//! Moves entries to the Windows Recycle Bin through `SHFileOperationW`, so a
//! deletion from the explorer can be undone.
//!
//! The shell is told never to destroy silently: if an entry cannot be recycled (a
//! network drive, a file too large for the bin) Windows asks the user instead of
//! deleting it outright.

use std::io;
use std::path::Path;

/// Whether this machine has a recycle bin the IDE can use.
pub(crate) fn available() -> bool {
    cfg!(windows)
}

#[cfg(windows)]
pub(crate) fn move_to_trash(entry: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    use idearm_domain::files::absolute_normalized;
    use windows_sys::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW,
        SHFileOperationW,
    };

    use crate::failure::reason;

    // pFrom is a list of NUL-terminated paths ending in an extra NUL.
    let from: Vec<u16> = absolute_normalized(entry)
        .as_os_str()
        .encode_wide()
        .chain([0, 0])
        .collect();
    // SAFETY: an all-zero SHFILEOPSTRUCTW is a valid "nothing set" value.
    let mut operation: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    operation.wFunc = FO_DELETE as _;
    operation.pFrom = from.as_ptr();
    operation.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING) as _;

    // SAFETY: `operation` is initialised and `from` outlives the call.
    let result = unsafe { SHFileOperationW(&mut operation) };
    let aborted = operation.fAnyOperationsAborted != 0;
    if result != 0 || aborted {
        let cancelled = if aborted { " (cancelled)" } else { "" };
        return Err(reason(format!(
            "explorer.trash.failed: SHFileOperationW returned {result}{cancelled}"
        )));
    }
    if std::fs::symlink_metadata(entry).is_ok() {
        return Err(reason("explorer.trash.failed: the entry is still there"));
    }
    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn move_to_trash(_entry: &Path) -> io::Result<()> {
    Err(crate::failure::reason("explorer.trash.unavailable"))
}
