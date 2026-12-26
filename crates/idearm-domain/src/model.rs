//! The project description and the machine state a build resolves it against.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::CodedError;
use crate::files::absolute_normalized;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildConfiguration {
    pub debug_info: bool,
    pub listing: bool,
    pub map: bool,
    pub defines: BTreeMap<String, String>,
    pub extra_args: Vec<String>,
}

impl BuildConfiguration {
    pub fn debug() -> Self {
        Self {
            debug_info: true,
            listing: true,
            map: true,
            defines: BTreeMap::new(),
            extra_args: Vec::new(),
        }
    }

    pub fn release() -> Self {
        Self {
            debug_info: false,
            listing: false,
            map: false,
            defines: BTreeMap::new(),
            extra_args: Vec::new(),
        }
    }
}

/// Which debugger a project uses, as stored in `[debug] backend`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebugConfiguration {
    pub backend: String,
}

impl DebugConfiguration {
    /// The built-in 8086 emulator. The default for DOS projects: it needs no
    /// proprietary tool, and stepping, registers, flags, memory and watches all
    /// work inside the IDE.
    pub const EMULATOR: &'static str = "emu8086";
    /// The name the emulator was also accepted under before it became the default.
    pub const EMULATOR_ALIAS: &'static str = "internal";
    /// Turbo Debugger or CodeView inside a DOSBox window. The debugging happens in
    /// that window, so the IDE cannot step, read registers or apply its own
    /// breakpoints.
    pub const EXTERNAL: &'static str = "external";
    /// GDB, used for 32-bit and 64-bit native targets.
    pub const GDB: &'static str = "gdb";

    pub fn new(backend: impl Into<String>) -> Self {
        Self {
            backend: backend.into(),
        }
    }

    /// Whether this project asks for the built-in emulator, under either of its names.
    pub fn uses_emulator(&self) -> bool {
        self.backend.eq_ignore_ascii_case(Self::EMULATOR) || self.backend.eq_ignore_ascii_case(Self::EMULATOR_ALIAS)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DistConfiguration {
    pub launcher: bool,
    pub zip: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HostKind {
    DosReal,
    DosDpmi,
    Win32Console,
    Win64,
    LinuxElf,
}

impl HostKind {
    pub const ALL: [HostKind; 5] = [
        HostKind::DosReal,
        HostKind::DosDpmi,
        HostKind::Win32Console,
        HostKind::Win64,
        HostKind::LinuxElf,
    ];

    /// The name in files and in what scripts read. It never changes: `tools.toml`, the command line's JSON
    /// and the contract carry it.
    pub fn name(self) -> &'static str {
        match self {
            HostKind::DosReal => "DOS_REAL",
            HostKind::DosDpmi => "DOS_DPMI",
            HostKind::Win32Console => "WIN32_CONSOLE",
            HostKind::Win64 => "WIN64",
            HostKind::LinuxElf => "LINUX_ELF",
        }
    }

    /// The host with this name, in any letter case.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|host| host.name().eq_ignore_ascii_case(name))
    }
}

/// Portable logical project settings; machine installations never belong here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub schema: u32,
    pub info: ProjectInfo,
    pub target: TargetSelection,
    pub toolchain: ToolchainSelection,
    pub sources: Sources,
    pub resources: Resources,
    /// Build flags by configuration name (`debug`, `release`).
    pub build: BTreeMap<String, BuildConfiguration>,
    pub run: RunConfiguration,
    pub debug: DebugConfiguration,
    pub dist: DistConfiguration,
}

impl Project {
    pub fn hello(name: &str) -> Self {
        Self {
            schema: 1,
            info: ProjectInfo::new(name, "0.1.0"),
            target: TargetSelection::new("dos-exe-16", "8086"),
            toolchain: ToolchainSelection::new("borland-tasm", ">=3.2"),
            sources: Sources::entry_only("src/main.asm"),
            resources: Resources::default(),
            build: default_build_configurations(),
            run: RunConfiguration::default(),
            debug: DebugConfiguration::new(DebugConfiguration::EMULATOR),
            dist: DistConfiguration {
                launcher: true,
                zip: false,
            },
        }
    }
}

/// The `debug` and `release` configurations every project the IDE writes starts with.
pub fn default_build_configurations() -> BTreeMap<String, BuildConfiguration> {
    BTreeMap::from([
        ("debug".to_string(), BuildConfiguration::debug()),
        ("release".to_string(), BuildConfiguration::release()),
    ])
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectInfo {
    pub name: String,
    pub version: String,
}

impl ProjectInfo {
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecentKind {
    Project,
    File,
}

/// A local project folder or file, ordered by its last successful opening.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RecentItem {
    kind: RecentKind,
    path: PathBuf,
}

impl RecentItem {
    /// The path is made absolute and normalized, so two spellings of one place are equal.
    pub fn new(kind: RecentKind, path: impl AsRef<Path>) -> Self {
        Self {
            kind,
            path: absolute_normalized(path.as_ref()),
        }
    }

    pub fn kind(&self) -> RecentKind {
        self.kind
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn name(&self) -> String {
        match self.path.file_name() {
            Some(name) => name.to_string_lossy().into_owned(),
            None => self.path.to_string_lossy().into_owned(),
        }
    }
}

/// What the workbench showed when it was last closed, so the next start can show it again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkSession {
    /// The project or plain folder that was open, as an absolute path.
    pub folder: Option<String>,
    /// The documents that had a file, in the order of their tabs.
    pub documents: Vec<SessionDocument>,
    /// Which of `documents` was showing.
    pub active: Option<usize>,
}

/// One open document of a [`WorkSession`], named as the editor names it, with its caret (1-based).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionDocument {
    /// `None` for a file opened on its own; its `path` is then absolute.
    pub project_root: Option<String>,
    pub path: String,
    pub line: u32,
    pub column: u32,
}

/// Where the window was when it was last closed, in physical pixels: the place and size it has when it
/// is not maximized, and whether it was maximized.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPlacement {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

impl WindowPlacement {
    /// How much of the window's top edge must be on a screen for the window to count as reachable.
    const REACHABLE: (i64, i64) = (120, 40);

    /// Whether the window can still be reached with the pointer on one of these screens, each given as
    /// its left, top, width and height. A window saved on a monitor that is gone would open out of sight.
    pub fn reachable_on(&self, screens: &[(i32, i32, u32, u32)]) -> bool {
        if self.width == 0 || self.height == 0 {
            return false;
        }
        let (left, top) = (i64::from(self.x), i64::from(self.y));
        let right = left + i64::from(self.width);
        screens.iter().any(|&(x, y, width, height)| {
            let (x, y) = (i64::from(x), i64::from(y));
            let shared = right.min(x + i64::from(width)) - left.max(x);
            shared >= Self::REACHABLE.0 && top >= y && top + Self::REACHABLE.1 <= y + i64::from(height)
        })
    }

    /// The placement a window that is not maximized can have inside `area`, the part of its screen that
    /// is free for windows, given as its left, top, width and height.
    ///
    /// A window that fits and leaves some of the area free is not touched, wherever it is. One that is
    /// larger is cut to the area and moved inside it; one that would then cover all of it gets four
    /// fifths of each side, so that it can be told from a maximized window and its buttons stay on the
    /// screen. Some systems give the whole screen as the area, panels included.
    pub fn fitted_to(self, area: (i32, i32, u32, u32)) -> Self {
        let (left, top, area_width, area_height) = area;
        if area_width == 0 || area_height == 0 {
            return self;
        }
        let covers = self.width >= area_width && self.height >= area_height;
        if self.width <= area_width && self.height <= area_height && !covers {
            return self;
        }
        let side = |own: u32, free: u32| if covers { free / 5 * 4 } else { own.min(free) };
        let (width, height) = (side(self.width, area_width), side(self.height, area_height));
        let inside = |at: i32, start: i32, free: u32, own: u32| {
            let end = i64::from(start) + i64::from(free) - i64::from(own);
            i64::from(at).clamp(i64::from(start), end) as i32
        };
        Self {
            x: inside(self.x, left, area_width, width),
            y: inside(self.y, top, area_height, height),
            width,
            height,
            maximized: self.maximized,
        }
    }

    /// The placement to remember after the window changed, given the one remembered `before`.
    ///
    /// `now` is where the window is and whether it is maximized; `own` says its place and size are its own,
    /// which they are not while it is maximized, minimized or in full screen. Then only the maximized state
    /// is taken. A place that could not be restored is not taken either: while a window is being maximized
    /// it already covers the screen, borders outside it, before it says it is maximized.
    pub fn following(before: Option<Self>, now: Self, own: bool, screens: &[(i32, i32, u32, u32)]) -> Option<Self> {
        if own && now.reachable_on(screens) {
            return Some(now);
        }
        before.map(|placement| Self {
            maximized: if own { placement.maximized } else { now.maximized },
            ..placement
        })
    }
}

/// How one loose source is built when its folder has no project description: what the user answered
/// when the source alone did not say. Kept by folder, one answer per file (ADR-019).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplicitChoice {
    folder: PathBuf,
    /// The source, relative to the folder, with forward slashes.
    pub file: String,
    pub toolchain: String,
    pub target_profile: String,
}

impl ImplicitChoice {
    /// The folder is made absolute and normalized, so two spellings of one place are equal.
    pub fn new(
        folder: impl AsRef<Path>,
        file: impl Into<String>,
        toolchain: impl Into<String>,
        target_profile: impl Into<String>,
    ) -> Self {
        Self {
            folder: absolute_normalized(folder.as_ref()),
            file: file.into(),
            toolchain: toolchain.into(),
            target_profile: target_profile.into(),
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }
}

/// One thing in a source that tells which assembler it is written for. A mark is looked for only where a
/// directive can stand, never in a symbol name, an operand, a comment or a string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceMark {
    /// A directive that opens a statement: `IDEAL`, `SECTION .text`.
    Leading(&'static str),
    /// A directive that follows the name it defines: `show PROTO`, `code SEGMENT`.
    Named(&'static str),
    /// A directive that opens a statement and the word after it: `OPTION CASEMAP`.
    Pair(&'static str, &'static str),
    /// A directive that opens a statement whose operands carry no `:type`: NASM's `extern printf`,
    /// which MASM writes `EXTERN printf:PROC`.
    Untyped(&'static str),
}

/// How the sources written for a toolchain are recognized (ADR-019). Each toolchain provider declares
/// its own; a toolchain that declares nothing is only offered when the user is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SourceDialect {
    /// The version constraint a project written for the toolchain starts with.
    pub default_version: &'static str,
    /// What only this dialect has.
    pub own: &'static [SourceMark],
    /// The syntax it shares with other dialects; a source that only uses this is built by any of them.
    pub shared: &'static [SourceMark],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedToolchain {
    pub provider_id: String,
    /// Installations by the role they fill in the build.
    pub tools: BTreeMap<String, ToolInstallation>,
    /// The emulator the tools run in, for toolchains that need one.
    pub environment: Option<ToolInstallation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Resources {
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunConfiguration {
    pub environment: String,
    pub isolation: String,
    pub keep_open: bool,
    pub cycles: String,
    pub memsize: u32,
    pub args: Vec<String>,
}

impl Default for RunConfiguration {
    fn default() -> Self {
        Self {
            environment: "dosbox".into(),
            isolation: "required".into(),
            keep_open: true,
            cycles: "auto".into(),
            memsize: 16,
            args: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sources {
    pub entry: String,
    pub modules: Vec<String>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
}

impl Sources {
    pub fn entry_only(entry: impl Into<String>) -> Self {
        Self {
            entry: entry.into(),
            modules: Vec::new(),
            include: Vec::new(),
            exclude: Vec::new(),
        }
    }
}

/// Generated-code properties, independent of the host binary that assembles it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetProfile {
    pub id: String,
    pub architecture: String,
    pub cpu_baseline: String,
    pub code_mode: u32,
    pub processor_mode: String,
    pub platform: String,
    pub executable_format: String,
    pub memory_model: String,
    pub object_format: String,
}

impl TargetProfile {
    pub fn support(&self) -> TargetSupport {
        TargetSupport::new(
            self.code_mode,
            &self.object_format,
            &self.executable_format,
            &self.platform,
        )
    }

    /// Whether programs for this target run under DOS, whose tools only accept 8.3 file names.
    pub fn is_dos(&self) -> bool {
        self.platform.eq_ignore_ascii_case("DOS")
    }

    /// The extension of object files for this target, without the dot, always lower case.
    pub fn object_extension(&self) -> &'static str {
        if self.object_format.eq_ignore_ascii_case("ELF") {
            "o"
        } else {
            "obj"
        }
    }

    /// The extension of the program file, without the dot, always lower case; empty
    /// for formats that use none (a Linux ELF program is just its name).
    pub fn executable_extension(&self) -> &'static str {
        match self.executable_format.to_ascii_uppercase().as_str() {
            "COM" => "com",
            "ELF32" | "ELF64" => "",
            "RAW" => "bin",
            _ => "exe",
        }
    }
}

/// The targets with a tested toolchain and execution path. The catalog grows when
/// a new target has both.
pub mod target_profiles {
    use super::{CodedError, TargetProfile};

    #[allow(clippy::too_many_arguments)]
    fn profile(
        id: &str,
        cpu_baseline: &str,
        code_mode: u32,
        processor_mode: &str,
        platform: &str,
        executable_format: &str,
        memory_model: &str,
        object_format: &str,
    ) -> TargetProfile {
        TargetProfile {
            id: id.into(),
            architecture: "x86".into(),
            cpu_baseline: cpu_baseline.into(),
            code_mode,
            processor_mode: processor_mode.into(),
            platform: platform.into(),
            executable_format: executable_format.into(),
            memory_model: memory_model.into(),
            object_format: object_format.into(),
        }
    }

    pub fn dos_exe_16() -> TargetProfile {
        profile("dos-exe-16", "8086", 16, "real", "DOS", "MZ", "small", "OMF")
    }

    pub fn win_pe64_console() -> TargetProfile {
        profile(
            "win-pe64-console",
            "x86-64",
            64,
            "long",
            "Windows",
            "PE32+",
            "flat",
            "COFF",
        )
    }

    pub fn win_pe32_console() -> TargetProfile {
        profile(
            "win-pe32-console",
            "80386",
            32,
            "protected",
            "Windows",
            "PE32",
            "flat",
            "COFF",
        )
    }

    pub fn linux_elf64() -> TargetProfile {
        profile("linux-elf64", "x86-64", 64, "long", "Linux", "ELF64", "flat", "ELF")
    }

    pub fn all() -> Vec<TargetProfile> {
        vec![dos_exe_16(), win_pe64_console(), win_pe32_console(), linux_elf64()]
    }

    pub fn require(id: &str) -> Result<TargetProfile, CodedError> {
        all().into_iter().find(|profile| profile.id == id).ok_or_else(|| {
            CodedError::new(
                "target.profile.unsupported",
                format!("Unsupported target profile: {id}"),
            )
            .with_arguments([id])
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetSelection {
    pub profile: String,
    pub cpu: String,
}

impl TargetSelection {
    pub fn new(profile: impl Into<String>, cpu: impl Into<String>) -> Self {
        Self {
            profile: profile.into(),
            cpu: cpu.into(),
        }
    }
}

/// What a toolchain must be able to produce to build a target.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TargetSupport {
    pub code_mode: u32,
    pub object_format: String,
    pub executable_format: String,
    pub platform: String,
}

impl TargetSupport {
    pub fn new(code_mode: u32, object_format: &str, executable_format: &str, platform: &str) -> Self {
        Self {
            code_mode,
            object_format: object_format.into(),
            executable_format: executable_format.into(),
            platform: platform.into(),
        }
    }
}

/// Local machine state, never serialized into a portable project file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolInstallation {
    pub tool_id: String,
    pub version: String,
    pub executable: PathBuf,
    pub host_kind: HostKind,
    /// Files the tool needs beside its executable, by role.
    pub companions: BTreeMap<String, PathBuf>,
    pub sha256: Option<String>,
    /// Where the installation came from: `registered`, `system`, ...
    pub source: String,
}

impl ToolInstallation {
    /// An installation the user registered, without companions or checksum.
    pub fn registered(
        tool_id: impl Into<String>,
        version: impl Into<String>,
        executable: impl Into<PathBuf>,
        host_kind: HostKind,
    ) -> Self {
        Self {
            tool_id: tool_id.into(),
            version: version.into(),
            executable: executable.into(),
            host_kind,
            companions: BTreeMap::new(),
            sha256: None,
            source: "registered".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolchainSelection {
    pub id: String,
    pub version: String,
}

impl ToolchainSelection {
    pub fn new(id: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            version: version.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::BuildStatus;
    use crate::diagnostic::Severity;
    use crate::execution::SessionState;

    /// These names are written to tools.toml and printed for scripts: a change here breaks both.
    #[test]
    fn the_names_scripts_and_files_read_are_spelled_once_and_stay_as_they_are() {
        let hosts: Vec<&str> = HostKind::ALL.iter().map(|host| host.name()).collect();
        assert_eq!(hosts, ["DOS_REAL", "DOS_DPMI", "WIN32_CONSOLE", "WIN64", "LINUX_ELF"]);
        for host in HostKind::ALL {
            assert_eq!(HostKind::named(&host.name().to_lowercase()), Some(host));
        }
        assert_eq!(HostKind::named("MACOS"), None);

        let statuses = [
            BuildStatus::Succeeded,
            BuildStatus::Failed,
            BuildStatus::Cancelled,
            BuildStatus::TimedOut,
        ];
        assert_eq!(
            statuses.map(BuildStatus::name),
            ["SUCCEEDED", "FAILED", "CANCELLED", "TIMED_OUT"]
        );
        let states = [
            SessionState::Starting,
            SessionState::Running,
            SessionState::Exited,
            SessionState::Stopped,
            SessionState::Failed,
        ];
        assert_eq!(
            states.map(SessionState::name),
            ["STARTING", "RUNNING", "EXITED", "STOPPED", "FAILED"]
        );
        let severities = [Severity::Info, Severity::Warning, Severity::Error, Severity::Fatal];
        assert_eq!(severities.map(Severity::name), ["INFO", "WARNING", "ERROR", "FATAL"]);
    }

    #[test]
    fn catalog_contains_dos_exe_16() {
        let profile = target_profiles::require("dos-exe-16").unwrap();
        assert_eq!(profile.architecture, "x86");
        assert_eq!(profile.cpu_baseline, "8086");
        assert_eq!(profile.code_mode, 16);
        assert_eq!(profile.processor_mode, "real");
        assert_eq!(profile.platform, "DOS");
        assert_eq!(profile.executable_format, "MZ");
        assert_eq!(profile.memory_model, "small");
        assert_eq!(profile.object_format, "OMF");
        assert_eq!(profile.support(), TargetSupport::new(16, "OMF", "MZ", "DOS"));
    }

    #[test]
    fn catalog_contains_32_and_64_bit_profiles() {
        let pe64 = target_profiles::require("win-pe64-console").unwrap();
        assert_eq!((pe64.code_mode, pe64.platform.as_str()), (64, "Windows"));
        assert_eq!(
            (pe64.executable_format.as_str(), pe64.object_format.as_str()),
            ("PE32+", "COFF")
        );

        let pe32 = target_profiles::require("win-pe32-console").unwrap();
        assert_eq!((pe32.code_mode, pe32.platform.as_str()), (32, "Windows"));
        assert_eq!(pe32.executable_format, "PE32");

        let elf64 = target_profiles::require("linux-elf64").unwrap();
        assert_eq!((elf64.code_mode, elf64.platform.as_str()), (64, "Linux"));
        assert_eq!(
            (elf64.executable_format.as_str(), elf64.object_format.as_str()),
            ("ELF64", "ELF")
        );
    }

    #[test]
    fn rejects_unsupported_profile() {
        let failure = target_profiles::require("linux-elf-64-unknown").unwrap_err();
        assert_eq!(failure.code, "target.profile.unsupported");
    }

    #[test]
    fn generated_extensions_follow_the_target() {
        assert_eq!(target_profiles::dos_exe_16().object_extension(), "obj");
        assert_eq!(target_profiles::dos_exe_16().executable_extension(), "exe");
        assert_eq!(target_profiles::linux_elf64().object_extension(), "o");
        assert_eq!(target_profiles::linux_elf64().executable_extension(), "");
    }

    #[test]
    fn a_recent_item_is_named_after_its_last_segment() {
        let item = RecentItem::new(
            RecentKind::File,
            Path::new("project").join("src").join("..").join("main.asm"),
        );
        assert_eq!(item.name(), "main.asm");
        assert_eq!(
            item,
            RecentItem::new(RecentKind::File, Path::new("project").join("main.asm"))
        );
    }

    #[test]
    fn a_window_is_reachable_when_enough_of_its_top_edge_is_on_a_screen() {
        let screens = [(0, 0, 1920, 1080), (1920, 0, 1280, 1024)];
        let window = |x, y| WindowPlacement {
            x,
            y,
            width: 1280,
            height: 800,
            maximized: false,
        };
        assert!(window(100, 50).reachable_on(&screens));
        assert!(window(2000, 100).reachable_on(&screens));
        // A strip of the left edge of the second screen is enough to drag it back.
        assert!(window(-1100, 10).reachable_on(&screens));
        // Saved on a monitor that is gone, above every screen, or under the bottom edge.
        assert!(!window(4000, 100).reachable_on(&screens));
        assert!(!window(100, -30).reachable_on(&screens));
        assert!(!window(100, 1070).reachable_on(&screens));
        assert!(!window(100, 50).reachable_on(&[]));
        assert!(
            !WindowPlacement {
                width: 0,
                ..window(100, 50)
            }
            .reachable_on(&screens)
        );
    }

    #[test]
    fn a_window_as_large_as_its_screen_is_fitted_before_it_is_restored() {
        let window = |x, y, width, height| WindowPlacement {
            x,
            y,
            width,
            height,
            maximized: true,
        };
        // The Linux check: the window's first size, 1280 x 800, on a screen of that size.
        assert_eq!(
            window(0, 0, 1280, 800).fitted_to((0, 0, 1280, 800)),
            window(0, 0, 1024, 640)
        );
        // The same window where the area leaves out a taskbar.
        assert_eq!(
            window(0, 0, 1280, 800).fitted_to((0, 0, 1280, 752)),
            window(0, 0, 1024, 600)
        );
        // Larger on one side only: cut to the area and moved inside it.
        assert_eq!(
            window(1000, 40, 1600, 600).fitted_to((67, 32, 1213, 768)),
            window(67, 40, 1213, 600)
        );
        // A window that fits is left alone, also when part of it is off the screen.
        for fits in [window(100, 50, 1280, 800), window(-1100, 10, 1280, 800)] {
            assert_eq!(fits.fitted_to((0, 0, 1920, 1040)), fits);
        }
        assert_eq!(window(0, 0, 1280, 800).fitted_to((0, 0, 0, 0)), window(0, 0, 1280, 800));
    }

    #[test]
    fn a_maximized_window_keeps_the_place_it_had_before_and_says_it_was_maximized() {
        let screens = [(0, 0, 1920, 1080)];
        let normal = WindowPlacement {
            x: 100,
            y: 50,
            width: 1280,
            height: 800,
            maximized: false,
        };
        // Maximizing first moves the window over the whole screen, and only then reports it as maximized.
        let covering = WindowPlacement {
            x: -8,
            y: -8,
            width: 1920,
            height: 1079,
            maximized: false,
        };
        let moved = WindowPlacement::following(Some(normal), covering, true, &screens);
        assert_eq!(moved, Some(normal));
        let maximized = WindowPlacement::following(
            moved,
            WindowPlacement {
                maximized: true,
                ..covering
            },
            false,
            &screens,
        );
        assert_eq!(
            maximized,
            Some(WindowPlacement {
                maximized: true,
                ..normal
            })
        );

        // Restoring it down makes its place its own again.
        let smaller = WindowPlacement {
            x: 300,
            y: 200,
            width: 900,
            height: 600,
            maximized: false,
        };
        assert_eq!(
            WindowPlacement::following(maximized, smaller, true, &screens),
            Some(smaller)
        );
        // Minimized, it is neither maximized nor anywhere worth keeping.
        let minimized = WindowPlacement {
            x: -32000,
            y: -32000,
            width: 160,
            height: 28,
            maximized: false,
        };
        assert_eq!(
            WindowPlacement::following(Some(smaller), minimized, false, &screens),
            Some(smaller)
        );
        assert_eq!(WindowPlacement::following(None, covering, false, &screens), None);
    }
}
