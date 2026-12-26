//! Finds tool installations on this machine: well-known install folders, the
//! IDE's own tools folder (`%LOCALAPPDATA%\IDEARM\tools`), the folders listed in
//! `IDEARM_TOOL_PATH`, and the system PATH.
//!
//! DOS tools are identified by reading their binaries, because a 16-bit program
//! cannot run on 64-bit Windows. Native tools (NASM, GNU ld, gcc, GDB) are asked
//! for their version, so the Doctor reports what is really installed; a tool that
//! does not answer is reported as `unknown`.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use idearm_domain::execution::dosbox;
use idearm_domain::model::{HostKind, ToolInstallation};
use idearm_domain::port::{DetectedRoles, ToolDetector};
use regex::Regex;

use super::binary_scanner;
use crate::process::hide_console;

pub(crate) const UNKNOWN_VERSION: &str = "unknown";
pub(crate) const SOURCE_DETECTED: &str = "detected";
/// Folders under a tools root are searched this deep: `dosbox-x-<version>\bin\x64\Release`.
const TOOLS_ROOT_DEPTH: usize = 4;
/// A folder the user picks may be the installation root, with the programs one or two levels down.
const PICKED_FOLDER_DEPTH: usize = 3;
const MAX_FOLDERS_PER_ROOT: usize = 400;
const VERSION_TIMEOUT: Duration = Duration::from_secs(5);

static VERSION_AFTER_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bversion\s+(\d+(?:\.\d+)+)").expect("a valid pattern"));
static VERSION_NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+(?:\.\d+)+").expect("a valid pattern"));

/// The installations found for each role, in the order they were found; the
/// preferred installation of a role comes first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DetectedTools(Vec<(String, Vec<ToolInstallation>)>);

impl DetectedTools {
    pub fn get(&self, role: &str) -> Option<&[ToolInstallation]> {
        self.0
            .iter()
            .find(|(known, _)| known == role)
            .map(|(_, tools)| tools.as_slice())
    }

    /// The preferred installation for a role.
    pub fn first(&self, role: &str) -> Option<&ToolInstallation> {
        self.get(role)?.first()
    }

    pub fn contains(&self, role: &str) -> bool {
        self.get(role).is_some()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &[ToolInstallation])> {
        self.0.iter().map(|(role, tools)| (role.as_str(), tools.as_slice()))
    }

    fn add(&mut self, role: &str, tool: &ToolInstallation) {
        let found = match self.0.iter().position(|(known, _)| known == role) {
            Some(index) => &mut self.0[index].1,
            None => {
                self.0.push((role.to_string(), Vec::new()));
                &mut self.0.last_mut().expect("just pushed").1
            }
        };
        if found.iter().all(|existing| existing.executable != tool.executable) {
            found.push(tool.clone());
        }
    }
}

/// The detector of this machine: it searches the folders named at the top of this file.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemToolDetector;

impl ToolDetector for SystemToolDetector {
    fn detect_all(&self) -> DetectedRoles {
        detect_all().0
    }

    fn detect_under(&self, folder: &Path) -> DetectedRoles {
        detect_under(folder).0
    }
}

/// Every tool found on this machine, keyed by the role it can fill.
pub fn detect_all() -> DetectedTools {
    let mut results = DetectedTools::default();
    for folder in candidate_folders() {
        detect_into(&folder, &mut results);
    }
    results
}

/// The tools in one folder, without looking into its subfolders.
pub fn detect_in_directory(directory: &Path) -> DetectedTools {
    let mut results = DetectedTools::default();
    detect_into(directory, &mut results);
    results
}

/// The tools in a folder and its subfolders, for a folder the user picked as "my tools are here".
pub fn detect_under(root: &Path) -> DetectedTools {
    let mut results = DetectedTools::default();
    for folder in folders_under(root, PICKED_FOLDER_DEPTH) {
        detect_into(&folder, &mut results);
    }
    results
}

fn detect_into(directory: &Path, results: &mut DetectedTools) {
    if !directory.is_dir() {
        return;
    }
    let mut add = |roles: &[&str], tool: Option<ToolInstallation>| {
        if let Some(tool) = tool {
            roles.iter().for_each(|role| results.add(role, &tool));
        }
    };
    add(&["tasm"], dos_tool_named(directory, "tasm", "TASM.EXE", "4.1", &[]));
    add(
        &["tlink"],
        dos_tool_named(directory, "tlink", "TLINK.EXE", "7.1", &["RTM.EXE", "DPMI16BI.OVL"]),
    );
    // Turbo Debugger runs in protected mode, as TLINK does: without the DPMI runtime beside it, it ends
    // at once and shows nothing (hand check D20).
    add(
        &["td", "turbo-debugger"],
        dos_tool_named(
            directory,
            "td",
            "TD.EXE",
            "3.1",
            &["TDHELP.TDH", "TDMEM.EXE", "RTM.EXE", "DPMI16BI.OVL"],
        ),
    );
    add(&["ml"], detect_masm(directory));
    add(&["link"], detect_link(directory));
    add(
        &["cv", "codeview"],
        dos_tool_named(directory, "cv", "CV.EXE", "4.10", &["CVPACK.EXE"]),
    );
    if let Some(emulator) = detect_dosbox(directory) {
        // Each dialect keeps its own role, so a project can name one; all of them also fill "any DOSBox".
        let id = emulator.tool_id.clone();
        add(&[id.as_str(), dosbox::AUTO], Some(emulator));
    }
    add(&["nasm"], detect_host_tool(directory, "nasm", "-v"));
    add(&["gcc"], detect_host_tool(directory, "gcc", "--version"));
    add(&["ld"], detect_host_tool(directory, "ld", "--version"));
    add(&["gdb"], detect_host_tool(directory, "gdb", "--version"));
}

/// A DOS tool by its program name, with the files it needs beside it.
fn dos_tool_named(
    directory: &Path,
    id: &str,
    file_name: &str,
    fallback_version: &str,
    companion_names: &[&str],
) -> Option<ToolInstallation> {
    let file = find_executable(directory, file_name)?;
    let companions = companion_names
        .iter()
        .filter_map(|name| Some((name.to_string(), find_executable(directory, name)?)))
        .collect();
    dos_tool(id, file, fallback_version, companions)
}

/// MASM 6.x only: the `ML.EXE` Visual Studio ships cannot build 16-bit DOS programs.
fn detect_masm(directory: &Path) -> Option<ToolInstallation> {
    let tool = dos_tool_named(directory, "ml", "ML.EXE", "6.11", &[])?;
    let major = VERSION_NUMBER.find(&tool.version).and_then(|number| {
        number
            .as_str()
            .split('.')
            .next()
            .and_then(|major| major.parse::<u32>().ok())
    });
    (tool.host_kind != HostKind::Win64 && major.is_none_or(|major| major <= 6)).then_some(tool)
}

/// The DOS linker only: the `LINK.EXE` Visual Studio ships is a Windows program.
fn detect_link(directory: &Path) -> Option<ToolInstallation> {
    dos_tool_named(directory, "link", "LINK.EXE", "5.31", &[])
        .filter(|tool| matches!(tool.host_kind, HostKind::DosReal | HostKind::DosDpmi))
}

/// DOSBox-X ships as `dosbox-x.exe`. DOSBox Staging and the classic 0.74 both
/// ship as `dosbox.exe`, so a bare `dosbox` binary is told apart by the name it
/// carries inside ("DOSBox 0.74-3", "dosbox-staging 0.82.2"); a binary without
/// either falls back to its install folder ("staging" in the name means Staging).
fn detect_dosbox(directory: &Path) -> Option<ToolInstallation> {
    for dialect in [dosbox::X, dosbox::STAGING] {
        if let Some(file) = find_dosbox(directory, dialect) {
            return dos_tool(dialect, file, UNKNOWN_VERSION, BTreeMap::new());
        }
    }
    let bare = find_dosbox(directory, dosbox::AUTO)?;
    let identity = binary_scanner::identify_dosbox(&bare).ok().flatten();
    let by_folder = if directory.to_string_lossy().to_lowercase().contains("staging") {
        dosbox::STAGING
    } else {
        dosbox::CLASSIC
    };
    let (id, version) = match identity {
        Some(identity) => (identity.dialect, identity.version),
        None => (by_folder, UNKNOWN_VERSION.to_string()),
    };
    dos_tool(id, bare, &version, BTreeMap::new())
}

/// A DOSBox executable named `<stem>.exe`, or bare `<stem>` outside Windows.
fn find_dosbox(directory: &Path, stem: &str) -> Option<PathBuf> {
    find_executable(directory, &format!("{stem}.exe")).or_else(|| find_executable(directory, stem))
}

/// A tool read from its binary: its version text, or for a Windows program its
/// version resource. The fallback is the version the product line is known by,
/// for binaries whose text is compressed; DOSBox gets none, since nothing depends
/// on its version.
fn dos_tool(
    id: &str,
    file: PathBuf,
    fallback_version: &str,
    companions: BTreeMap<String, PathBuf>,
) -> Option<ToolInstallation> {
    let host_kind = binary_scanner::detect_host_kind(&file).ok()?;
    let mut version = binary_scanner::scan_version(&file, id).ok()?;
    if version.is_none() && matches!(host_kind, HostKind::Win64 | HostKind::Win32Console) {
        version = binary_scanner::product_version(&file).ok()?;
    }
    let sha256 = binary_scanner::compute_sha256(&file).ok()?;
    Some(ToolInstallation {
        tool_id: id.to_string(),
        version: version.unwrap_or_else(|| fallback_version.to_string()),
        executable: file,
        host_kind,
        companions,
        sha256: Some(sha256),
        source: SOURCE_DETECTED.to_string(),
    })
}

/// A native tool; a file with the right name that is not a program this machine
/// family runs is ignored, because it cannot be asked for its version.
fn detect_host_tool(directory: &Path, id: &str, version_flag: &str) -> Option<ToolInstallation> {
    let file = find_executable(directory, &format!("{id}.exe")).or_else(|| find_executable(directory, id))?;
    let host_kind = binary_scanner::detect_host_kind(&file).ok()?;
    if !matches!(host_kind, HostKind::Win64 | HostKind::Win32Console | HostKind::LinuxElf) {
        return None;
    }
    let version = ask_version(&file, version_flag).unwrap_or_else(|| UNKNOWN_VERSION.to_string());
    let sha256 = binary_scanner::compute_sha256(&file).ok()?;
    Some(ToolInstallation {
        tool_id: id.to_string(),
        version,
        executable: file,
        host_kind,
        companions: BTreeMap::new(),
        sha256: Some(sha256),
        source: SOURCE_DETECTED.to_string(),
    })
}

/// Runs `tool --version` (NASM: `-v`) and reads the version from its first line.
fn ask_version(executable: &Path, version_flag: &str) -> Option<String> {
    let (mut output, writer) = std::io::pipe().ok()?;
    let mut command = Command::new(executable);
    command
        .arg(version_flag)
        .stdin(Stdio::null())
        .stdout(writer.try_clone().ok()?)
        .stderr(writer);
    if let Some(folder) = executable.parent() {
        command.current_dir(folder);
    }
    hide_console(&mut command);
    let mut process = command.spawn().ok()?;
    // The command keeps the writing ends of the pipe; the output only ends once they are closed.
    drop(command);

    let (sender, head) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = output.by_ref().take(4096).read_to_end(&mut bytes);
        let _ = sender.send(bytes);
    });
    let deadline = Instant::now() + VERSION_TIMEOUT;
    let head = head.recv_timeout(VERSION_TIMEOUT).ok();
    let mut exited = false;
    while !exited && Instant::now() < deadline {
        exited = !matches!(process.try_wait(), Ok(None));
        if !exited {
            thread::sleep(Duration::from_millis(10));
        }
    }
    if !exited {
        let _ = process.kill();
        let _ = process.wait();
        return None;
    }
    parse_version(String::from_utf8_lossy(&head?).lines().next().unwrap_or(""))
}

/// "NASM version 3.01 compiled on ..." gives 3.01; "GNU ld (GNU Binutils) 2.46"
/// and "gcc.exe (Rev5, Built by MSYS2 project) 16.1.0" give their last number.
fn parse_version(first_line: &str) -> Option<String> {
    if let Some(after_word) = VERSION_AFTER_WORD.captures(first_line) {
        return Some(after_word[1].to_string());
    }
    VERSION_NUMBER
        .find_iter(first_line)
        .last()
        .map(|number| number.as_str().to_string())
}

/// A file in a folder by name; DOS tool names are matched without regard to case.
fn find_executable(directory: &Path, file_name: &str) -> Option<PathBuf> {
    let direct = directory.join(file_name);
    if direct.is_file() {
        return Some(direct);
    }
    fs::read_dir(directory)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(file_name))
                && path.is_file()
        })
}

fn candidate_folders() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = Vec::new();
    let variable = |name: &str| {
        env::var(name)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|v| !v.is_empty())
    };

    // Folders the user or the IDE set aside for tools come first.
    if let Some(tool_path) = env::var_os("IDEARM_TOOL_PATH") {
        for part in env::split_paths(&tool_path).filter(|part| !part.as_os_str().is_empty()) {
            folders.extend(folders_under(&part, PICKED_FOLDER_DEPTH));
        }
    }
    if let Some(local) = variable("LOCALAPPDATA") {
        folders.extend(folders_under(
            &Path::new(&local).join("IDEARM").join("tools"),
            TOOLS_ROOT_DEPTH,
        ));
    }

    if cfg!(windows) {
        folders.extend(
            [
                "C:\\Program Files\\DOSBox-X",
                "C:\\DOSBox-X",
                "C:\\Program Files\\DOSBox Staging",
                "C:\\Program Files (x86)\\DOSBox-0.74-3",
                "C:\\masm\\MASM611\\BIN",
                "C:\\MASM611\\BIN",
                "C:\\TASM\\BIN",
                "C:\\TASM",
                "C:\\msys64\\ucrt64\\bin",
                "C:\\msys64\\mingw64\\bin",
                "C:\\msys64\\mingw32\\bin",
                "C:\\Program Files\\NASM",
            ]
            .map(PathBuf::from),
        );
    } else {
        // The counterpart of %LOCALAPPDATA%\IDEARM\tools, then where Linux packages and macOS bundles put DOSBox.
        let data = match variable("XDG_DATA_HOME") {
            Some(data) => PathBuf::from(data),
            None => env::home_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join(".local")
                .join("share"),
        };
        folders.extend(folders_under(&data.join("idearm").join("tools"), TOOLS_ROOT_DEPTH));
        folders.extend(
            [
                "/usr/games",
                "/Applications/DOSBox.app/Contents/MacOS",
                "/Applications/dosbox-x.app/Contents/MacOS",
                "/Applications/DOSBox Staging.app/Contents/MacOS",
            ]
            .map(PathBuf::from),
        );
    }

    if let Some(path) = env::var_os("PATH") {
        folders.extend(env::split_paths(&path).filter(|part| !part.as_os_str().is_empty()));
    }
    let mut unique = Vec::new();
    for folder in folders {
        if !unique.contains(&folder) {
            unique.push(folder);
        }
    }
    unique
}

/// A folder and its subfolders, shallow first, capped so a mistaken pick such as `C:\` stays quick.
fn folders_under(root: &Path, depth: usize) -> Vec<PathBuf> {
    fn collect(folder: &Path, depth: usize, folders: &mut Vec<PathBuf>) {
        if folders.len() >= MAX_FOLDERS_PER_ROOT {
            return;
        }
        folders.push(folder.to_path_buf());
        if depth == 0 {
            return;
        }
        // A folder that cannot be read is listed but not searched.
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            // Links are not followed.
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                collect(&entry.path(), depth - 1, folders);
            }
        }
    }
    let mut folders = Vec::new();
    if fs::symlink_metadata(root).is_ok_and(|metadata| metadata.is_dir()) {
        collect(root, depth, &mut folders);
        folders.sort_by_key(|folder| folder.components().count());
    }
    folders
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    /// A program header that names a 32-bit or 64-bit Windows program, followed by a banner.
    fn pe(machine: [u8; 2], banner: &str) -> Vec<u8> {
        let mut bytes = vec![0u8; 256];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[0x3C] = 64;
        bytes[64..68].copy_from_slice(b"PE\0\0");
        bytes[68..70].copy_from_slice(&machine);
        bytes[80..80 + banner.len()].copy_from_slice(banner.as_bytes());
        bytes
    }

    const I386: [u8; 2] = [0x4C, 0x01];
    const X64: [u8; 2] = [0x64, 0x86];

    #[test]
    fn detects_turbo_debugger_and_its_companions() {
        let temp = TempDir::new();
        temp.write("TD.EXE", "MZfake");
        temp.write("TDHELP.TDH", "fake help");
        temp.write("TDMEM.EXE", "fake mem");
        temp.write("RTM.EXE", "MZfake");
        temp.write("DPMI16BI.OVL", "fake dpmi");

        let detected = detect_in_directory(temp.path());
        assert!(detected.contains("td") && detected.contains("turbo-debugger"));

        let td = detected.first("td").unwrap();
        assert_eq!((td.tool_id.as_str(), td.source.as_str()), ("td", "detected"));
        assert_eq!(td.executable, temp.file("TD.EXE"));
        assert!(td.companions.contains_key("TDHELP.TDH") && td.companions.contains_key("TDMEM.EXE"));
        // The DPMI runtime goes to the debugger's drive with it.
        assert!(td.companions.contains_key("RTM.EXE") && td.companions.contains_key("DPMI16BI.OVL"));
    }

    #[test]
    fn detects_codeview_and_its_companions() {
        let temp = TempDir::new();
        temp.write("CV.EXE", "MZfake");
        temp.write("CVPACK.EXE", "fake cvpack");

        let detected = detect_in_directory(temp.path());
        assert!(detected.contains("cv") && detected.contains("codeview"));

        let cv = detected.first("cv").unwrap();
        assert_eq!(cv.tool_id, "cv");
        assert_eq!(cv.executable, temp.file("CV.EXE"));
        assert!(cv.companions.contains_key("CVPACK.EXE"));
    }

    #[test]
    fn reads_the_version_from_the_first_line_tools_print() {
        assert_eq!(
            parse_version("NASM version 3.01 compiled on Dec  3 2025").as_deref(),
            Some("3.01")
        );
        assert_eq!(parse_version("GNU ld (GNU Binutils) 2.46").as_deref(), Some("2.46"));
        assert_eq!(parse_version("GNU gdb (GDB) 17.2").as_deref(), Some("17.2"));
        assert_eq!(
            parse_version("gcc.exe (Rev5, Built by MSYS2 project) 16.1.0").as_deref(),
            Some("16.1.0")
        );
        assert_eq!(parse_version("usage: tool [options]"), None);
    }

    #[test]
    fn finds_tools_below_a_picked_folder() {
        let temp = TempDir::new();
        let exe = temp.write("TASM/BIN/TASM.EXE", "MZ Turbo Assembler Version 3.2 ");

        assert!(
            detect_in_directory(temp.path()).is_empty(),
            "Only the folder itself is searched"
        );
        let detected = detect_under(temp.path());
        let tasm = detected.first("tasm").unwrap();
        assert_eq!(tasm.version, "3.2");
        assert_eq!(tasm.executable, exe);
    }

    #[test]
    fn a_dosbox_whose_version_cannot_be_read_is_not_given_one() {
        let temp = TempDir::new();
        temp.write("dosbox-x.exe", "MZ no version text here");

        let detected = detect_in_directory(temp.path());

        assert_eq!(detected.first("dosbox-x").unwrap().version, UNKNOWN_VERSION);
        assert_eq!(detected.get("dosbox-x"), detected.get("dosbox"));
    }

    #[test]
    fn classic_dosbox_gets_its_own_dialect_key_not_just_the_generic_alias() {
        // Classic 0.74 ships as dosbox.exe; it must still be selectable by a distinct id, not only fill "dosbox".
        let temp = TempDir::new();
        temp.write("DOSBox-0.74-3/dosbox.exe", "MZ no version text");

        let detected = detect_in_directory(&temp.file("DOSBox-0.74-3"));

        assert_eq!(detected.first("dosbox-0.74").unwrap().tool_id, "dosbox-0.74");
        assert_eq!(
            detected.get("dosbox-0.74"),
            detected.get("dosbox"),
            "It also fills the generic auto-pick alias"
        );
    }

    #[test]
    fn dosbox_staging_is_recognized_by_its_folder_even_though_its_binary_is_named_dosbox() {
        // Staging's binary is also named dosbox.exe; only the install folder tells it apart from classic 0.74.
        let temp = TempDir::new();
        temp.write("DOSBox Staging/dosbox.exe", "MZ no version text");

        let detected = detect_in_directory(&temp.file("DOSBox Staging"));

        assert!(
            !detected.contains("dosbox-0.74"),
            "It must not be mistaken for the classic 0.74"
        );
        assert_eq!(detected.first("dosbox-staging").unwrap().tool_id, "dosbox-staging");
    }

    #[test]
    fn a_file_named_like_a_native_tool_that_is_not_a_program_is_ignored() {
        // A text file cannot be asked for its version; running it would fail or, worse, do something else.
        let temp = TempDir::new();
        temp.write("nasm.exe", "MZ");

        assert!(!detect_in_directory(temp.path()).contains("nasm"));
    }

    #[test]
    fn searching_below_a_folder_stays_bounded() {
        let temp = TempDir::new();
        temp.create_dir("a/b/c/d/e/f");

        let folders = folders_under(temp.path(), PICKED_FOLDER_DEPTH);

        assert_eq!(folders[0], temp.path());
        assert!(folders.contains(&temp.file("a/b/c")));
        assert!(!folders.contains(&temp.file("a/b/c/d")));
        assert!(folders_under(&temp.file("missing"), 2).is_empty());
    }

    #[test]
    fn a_pe_linker_is_ignored_for_the_16_bit_link_role() {
        let temp = TempDir::new();
        temp.write("LINK.EXE", pe(I386, ""));

        assert!(
            !detect_in_directory(temp.path()).contains("link"),
            "Visual Studio's LINK.EXE is not the DOS linker"
        );
    }

    #[test]
    fn modern_visual_studio_masm_is_ignored_for_the_16_bit_role() {
        let temp = TempDir::new();
        temp.write("ML.EXE", pe(X64, "Macro Assembler Version 14.34.31937"));
        assert!(!detect_in_directory(temp.path()).contains("ml"));

        temp.write("ML.EXE", pe(I386, "Macro Assembler Version 14.34.31937"));
        assert!(
            !detect_in_directory(temp.path()).contains("ml"),
            "a 32-bit ML newer than 6.x is not MASM 6.11 either"
        );
    }

    #[test]
    fn dos_link_and_masm_611_are_detected() {
        let temp = TempDir::new();
        temp.write("LINK.EXE", "MZ Linker Version 5.31");
        temp.write("ML.EXE", pe(I386, "Macro Assembler Version 6.11"));

        let detected = detect_in_directory(temp.path());
        assert_eq!(detected.first("link").unwrap().version, "5.31");
        assert_eq!(detected.first("ml").unwrap().version, "6.11");
    }
}
