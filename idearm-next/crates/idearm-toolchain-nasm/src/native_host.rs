//! Facts about the machine the native tools run on.

use std::path::PathBuf;

use idearm_domain::model::HostKind;

pub(crate) fn windows() -> bool {
    cfg!(windows)
}

pub(crate) fn kind() -> HostKind {
    if windows() { HostKind::Win64 } else { HostKind::LinuxElf }
}

/// The Windows folder holding the system DLLs a program of the given width
/// imports. GNU ld can link straight against a DLL, so a program only needs the
/// linker, not a MinGW import library of the right width.
pub(crate) fn system_libraries(wide: bool) -> PathBuf {
    let root = std::env::var("SystemRoot").ok().filter(|root| !root.trim().is_empty());
    PathBuf::from(root.unwrap_or_else(|| "C:\\Windows".to_string())).join(if wide { "System32" } else { "SysWOW64" })
}
