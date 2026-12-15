//! The 8.3 short name Windows keeps for an existing path (`C:\Users\JUANPE~1\...`).
//! Short names are ASCII without spaces, which DOSBox can mount; a volume may have
//! them turned off, in which case the long path comes back unchanged.

use std::path::Path;

#[cfg(windows)]
pub(crate) fn short_name(existing: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;

    use idearm_domain::files::absolute_normalized;
    use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;

    const CAPACITY: u32 = 1024;
    let long: Vec<u16> = absolute_normalized(existing)
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let mut buffer = [0u16; CAPACITY as usize];
    // SAFETY: `long` is NUL-terminated and `buffer` holds CAPACITY characters.
    let length = unsafe { GetShortPathNameW(long.as_ptr(), buffer.as_mut_ptr(), CAPACITY) };
    if length == 0 || length >= CAPACITY {
        return None;
    }
    String::from_utf16(&buffer[..length as usize]).ok()
}

#[cfg(not(windows))]
pub(crate) fn short_name(_existing: &Path) -> Option<String> {
    None
}
