//! The built-in emulator as a debug environment: reads the program and its listings from disk
//! and starts an [`Emu8086DebugSession`].

use std::fs;
use std::path::Path;
use std::sync::Arc;

use idearm_domain::CodedError;
use idearm_domain::debug::DebugLaunchSpec;
use idearm_domain::model::TargetProfile;
use idearm_domain::port::{DebugEnvironmentProvider, DebugEventSink, DebugSession};

use crate::session::Emu8086DebugSession;
use crate::source_map::SourceMap;

/// The id the debug use case asks for.
pub const ENVIRONMENT_ID: &str = "emu8086";

#[derive(Debug, Clone, Copy, Default)]
pub struct Emu8086DebugEnvironmentProvider;

impl DebugEnvironmentProvider for Emu8086DebugEnvironmentProvider {
    fn id(&self) -> &str {
        ENVIRONMENT_ID
    }

    /// 16-bit DOS programs, which is what the emulated machine runs.
    fn supports(&self, profile: &TargetProfile) -> bool {
        profile.is_dos() && profile.code_mode == 16
    }

    fn launch_debug(&self, spec: DebugLaunchSpec, events: DebugEventSink) -> Result<Arc<dyn DebugSession>, CodedError> {
        let image = fs::read(&spec.executable).map_err(|failure| {
            let path = spec.executable.display().to_string();
            CodedError::new(
                "debug.executable.unreadable",
                format!("Cannot read the program {path}: {failure}"),
            )
            .with_arguments([path])
        })?;
        let source_map = source_map(&spec);
        Ok(Arc::new(Emu8086DebugSession::launch(
            &image,
            &spec.args,
            source_map,
            &spec.breakpoints,
            events,
        )))
    }
}

/// The source lines of the entry module, from its listing, which the build reports first.
/// Only that module's offsets line up with the start of the code segment: the listing of any
/// other module also starts at 0000, wherever the linker placed its code. A listing that cannot
/// be read maps nothing: the program is still debugged, by its disassembly.
fn source_map(spec: &DebugLaunchSpec) -> SourceMap {
    let Some((source, listing)) = spec.listings.first() else {
        return SourceMap::new();
    };
    let Some(listing) = read_bytes_as_text(listing) else {
        return SourceMap::new();
    };
    match read_bytes_as_text(&spec.project_root.join(source)) {
        Some(text) => SourceMap::parse_listing_with_source(source, &listing, &text.lines().collect::<Vec<_>>()),
        None => SourceMap::parse_listing(source, &listing),
    }
}

/// A file with every byte read as the character with that code. The assembler echoes the bytes
/// of the source in its listing, so the two compare equal whatever the encoding of the source.
fn read_bytes_as_text(path: &Path) -> Option<String> {
    Some(fs::read(path).ok()?.into_iter().map(char::from).collect())
}
