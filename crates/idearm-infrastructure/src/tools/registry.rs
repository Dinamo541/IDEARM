//! The tools this machine offers: the ones the user registered, kept in
//! `%APPDATA%\IDEARM\tools.toml`, and the ones found by the detector. A registered
//! tool always wins over a detected one for the same role.
//!
//! Only registered tools are saved: a detected tool is found again on every
//! start, so writing it down would only freeze a path that may later move.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

use idearm_domain::CodedError;
use idearm_domain::execution::dosbox;
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::{HostKind, ToolInstallation};
use idearm_domain::port::{ToolDetector, ToolRegistry};
use toml::{Table, Value};

use super::detector::{SOURCE_DETECTED, SystemToolDetector, UNKNOWN_VERSION};
use crate::failure::reason;

const SOURCE_REGISTERED: &str = "registered";

#[derive(Clone)]
pub struct DefaultToolRegistry {
    state: Arc<State>,
}

struct State {
    registered: Mutex<BTreeMap<String, ToolInstallation>>,
    detected: Mutex<BTreeMap<String, ToolInstallation>>,
    /// Whether detection already ran; held while it runs, so it runs once.
    detection_done: Mutex<bool>,
    auto_detect: bool,
    config_file: Option<PathBuf>,
    detector: Arc<dyn ToolDetector>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl DefaultToolRegistry {
    /// A registry that remembers its tools in the user's configuration folder.
    pub fn new(auto_detect: bool) -> Self {
        Self::with_config(auto_detect, Some(global_config_path()))
    }

    /// A registry that remembers its tools in `config_file`, or nowhere.
    pub fn with_config(auto_detect: bool, config_file: Option<PathBuf>) -> Self {
        Self::with_detector(auto_detect, config_file, Arc::new(SystemToolDetector))
    }

    /// As [`DefaultToolRegistry::with_config`], finding tools with `detector` instead of searching this machine.
    pub fn with_detector(auto_detect: bool, config_file: Option<PathBuf>, detector: Arc<dyn ToolDetector>) -> Self {
        Self {
            state: Arc::new(State {
                registered: Mutex::default(),
                detected: Mutex::default(),
                detection_done: Mutex::new(false),
                auto_detect,
                config_file,
                detector,
            }),
        }
    }

    /// The registry of this machine: what the user registered, plus what detection finds.
    pub fn system() -> Self {
        let registry = Self::new(true);
        registry.load_from_global_config();
        registry.warm_up();
        registry
    }

    pub fn empty() -> Self {
        Self::with_config(false, None)
    }

    /// Registers a tool under its own id.
    pub fn register(&self, tool: ToolInstallation) {
        self.register_role(&tool.tool_id.clone(), tool);
    }

    pub fn register_role(&self, role: &str, tool: ToolInstallation) {
        let tools = if tool.source == SOURCE_DETECTED {
            &self.state.detected
        } else {
            &self.state.registered
        };
        locked(tools).insert(role.to_lowercase(), tool);
    }

    pub fn load_from_global_config(&self) {
        if let Some(file) = self.state.config_file.as_deref().filter(|file| file.is_file()) {
            // A damaged file must not stop the IDE; detection still finds the usual tools.
            let _ = self.load_from_file(file);
        }
    }

    pub fn save_to_global_config(&self) -> io::Result<()> {
        let Some(file) = &self.state.config_file else {
            return Ok(());
        };
        if let Some(folder) = absolute_normalized(file).parent() {
            fs::create_dir_all(folder)?;
        }
        self.save_to_file(file)
    }

    pub fn load_from_file(&self, path: &Path) -> io::Result<()> {
        let parsed: Result<Table, toml::de::Error> = fs::read_to_string(path)?.parse();
        let root = parsed.map_err(|error| reason(error.to_string()))?;
        let Some(Value::Array(tools)) = root.get("tools") else {
            return Ok(());
        };
        locked(&self.state.registered).clear();
        for item in tools.iter().filter_map(Value::as_table) {
            let text = |name: &str| {
                item.get(name)
                    .and_then(Value::as_str)
                    .filter(|text| !text.trim().is_empty())
            };
            let (Some(id), Some(executable)) = (text("id"), text("executable")) else {
                continue;
            };
            let Some(host_kind) = HostKind::named(text("host").unwrap_or("DOS_REAL")) else {
                continue;
            };
            let companions = item.get("companions").and_then(Value::as_table).into_iter().flatten();
            let tool = ToolInstallation {
                tool_id: id.to_string(),
                version: text("version").unwrap_or(UNKNOWN_VERSION).to_string(),
                executable: PathBuf::from(executable),
                host_kind,
                companions: companions
                    .filter_map(|(name, path)| Some((name.clone(), PathBuf::from(path.as_str()?))))
                    .collect(),
                sha256: text("sha256").map(str::to_string),
                source: SOURCE_REGISTERED.to_string(),
            };
            self.register_role(text("role").unwrap_or(id), tool);
        }
        Ok(())
    }

    pub fn save_to_file(&self, path: &Path) -> io::Result<()> {
        let text = |value: &str| Value::String(value.to_string());
        let path_text = |path: &Path| Value::String(path.to_string_lossy().into_owned());
        let mut tools = Vec::new();
        for (role, tool) in locked(&self.state.registered)
            .iter()
            .filter(|(_, tool)| tool.source != SOURCE_DETECTED)
        {
            let mut item = Table::new();
            item.insert("role".into(), text(role));
            item.insert("id".into(), text(&tool.tool_id));
            item.insert("version".into(), text(&tool.version));
            item.insert("executable".into(), path_text(&tool.executable));
            item.insert("host".into(), text(tool.host_kind.name()));
            if let Some(sha256) = &tool.sha256 {
                item.insert("sha256".into(), text(sha256));
            }
            if !tool.companions.is_empty() {
                let companions = tool
                    .companions
                    .iter()
                    .map(|(name, path)| (name.clone(), path_text(path)))
                    .collect();
                item.insert("companions".into(), Value::Table(companions));
            }
            tools.push(Value::Table(item));
        }
        let mut root = Table::new();
        root.insert("tools".into(), Value::Array(tools));
        let content = toml::to_string(&root).map_err(|error| reason(error.to_string()))?;

        // Written beside the file and moved over it, so a crash never leaves half a registry.
        let target = absolute_normalized(path);
        let mut temporary = target.clone().into_os_string();
        temporary.push(".tmp");
        fs::write(&temporary, content)?;
        fs::rename(&temporary, &target)
    }

    /// Detects once, lazily.
    fn ensure_detected(&self) {
        let mut done = locked(&self.state.detection_done);
        if !self.state.auto_detect || *done {
            return;
        }
        let found = self.state.detector.detect_all();
        let mut detected = locked(&self.state.detected);
        for (role, tools) in &found {
            if let Some(preferred) = tools.first() {
                detected.insert(role.to_lowercase(), preferred.clone());
            }
        }
        *done = true;
    }

    /// The installation a role resolves to: the registered one while its program
    /// is still there, otherwise the detected one, otherwise the registered one
    /// anyway so the user is told which path went missing.
    fn active_tool(&self, role: &str) -> Option<ToolInstallation> {
        let key = role.to_lowercase();
        let registered = locked(&self.state.registered).get(&key).cloned();
        let detected = || locked(&self.state.detected).get(&key).cloned();
        match registered {
            Some(registered) if registered.executable.is_file() => Some(registered),
            Some(registered) => detected().or(Some(registered)),
            None => detected(),
        }
    }

    /// "Any DOSBox" follows the IDE's preference (0.74-3 first), not the order the folders were searched in.
    fn automatic_dosbox(&self) -> Option<ToolInstallation> {
        // Older registries used the role names after the dialects.
        dosbox::PREFERENCE
            .iter()
            .chain(&["dosboxx", "staging", dosbox::AUTO])
            .find_map(|role| self.active_tool(role))
    }
}

impl ToolRegistry for DefaultToolRegistry {
    fn find(&self, tool_id: &str) -> Option<ToolInstallation> {
        let key = tool_id.to_lowercase();
        if key == dosbox::AUTO {
            // Every dialect installed on this machine must be known before "any DOSBox" is chosen.
            self.ensure_detected();
            return self.automatic_dosbox();
        }
        // A registered tool that is still there answers without waiting for detection.
        let registered = locked(&self.state.registered).get(&key).cloned();
        if registered.as_ref().is_some_and(|tool| tool.executable.is_file()) {
            return registered;
        }
        self.ensure_detected();
        self.active_tool(&key)
    }

    fn all(&self) -> BTreeMap<String, ToolInstallation> {
        self.ensure_detected();
        let mut roles: Vec<String> = locked(&self.state.detected).keys().cloned().collect();
        roles.extend(locked(&self.state.registered).keys().cloned());
        let mut all: BTreeMap<String, ToolInstallation> = roles
            .into_iter()
            .filter_map(|role| Some((role.clone(), self.active_tool(&role)?)))
            .collect();
        if let Some(emulator) = self.automatic_dosbox() {
            all.insert(dosbox::AUTO.to_string(), emulator);
        }
        all
    }

    /// Registers every tool found in a folder the user picked, and its subfolders,
    /// then saves the registry. Tools found there replace the ones used before for
    /// the same role.
    fn register_folder(&self, folder: &Path) -> Result<Vec<ToolInstallation>, CodedError> {
        if !folder.is_dir() {
            let folder = folder.display().to_string();
            return Err(
                CodedError::new("tools.folder.missing", format!("Tool folder not found: {folder}"))
                    .with_arguments([folder]),
            );
        }
        self.ensure_detected();
        let mut added: Vec<ToolInstallation> = Vec::new();
        for (role, tools) in &self.state.detector.detect_under(&absolute_normalized(folder)) {
            let Some(found) = tools.first() else {
                continue;
            };
            let registered = ToolInstallation {
                source: SOURCE_REGISTERED.to_string(),
                ..found.clone()
            };
            self.register_role(role, registered.clone());
            if added.iter().all(|tool| tool.executable != registered.executable) {
                added.push(registered);
            }
        }
        if !added.is_empty() {
            self.save_to_global_config().map_err(|failure| {
                let file = self
                    .state
                    .config_file
                    .as_ref()
                    .map(|file| file.display().to_string())
                    .unwrap_or_default();
                CodedError::new(
                    "tools.save.failed",
                    format!("The tools were found but could not be saved to {file}: {failure}"),
                )
                .with_arguments([file, failure.to_string()])
            })?;
        }
        Ok(added)
    }

    /// Clears cached detection results, reloads the registered tools, and rescans.
    fn refresh(&self) {
        locked(&self.state.detected).clear();
        *locked(&self.state.detection_done) = false;
        self.load_from_global_config();
        self.ensure_detected();
    }

    /// Detects in the background, so the first build does not wait for it.
    fn warm_up(&self) {
        if self.state.auto_detect {
            let registry = self.clone();
            thread::spawn(move || registry.ensure_detected());
        }
    }
}

fn global_config_path() -> PathBuf {
    match env::var("APPDATA").ok().filter(|folder| !folder.trim().is_empty()) {
        Some(folder) => Path::new(&folder).join("IDEARM").join("tools.toml"),
        None => env::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".config")
            .join("idearm")
            .join("tools.toml"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;
    use idearm_domain::port::DetectedRoles;

    fn registered(id: &str, version: &str, executable: PathBuf, host_kind: HostKind) -> ToolInstallation {
        ToolInstallation::registered(id, version, executable, host_kind)
    }

    fn detected(id: &str, version: &str, executable: PathBuf, host_kind: HostKind) -> ToolInstallation {
        ToolInstallation {
            source: SOURCE_DETECTED.into(),
            ..registered(id, version, executable, host_kind)
        }
    }

    /// A detector that finds what a test says, wherever it is asked to look.
    struct Finds(DetectedRoles);

    impl ToolDetector for Finds {
        fn detect_all(&self) -> DetectedRoles {
            self.0.clone()
        }

        fn detect_under(&self, _folder: &Path) -> DetectedRoles {
            self.0.clone()
        }
    }

    #[test]
    fn the_registry_asks_its_detector_and_searches_nothing_itself() {
        let temp = TempDir::new();
        let nasm = temp.write("anywhere/nasm.exe", "");
        let config = temp.file("config/tools.toml");
        let found = detected("nasm", "3.02", nasm.clone(), HostKind::Win64);
        let finds = || Arc::new(Finds(vec![("nasm".to_string(), vec![found.clone()])]));

        // Detection: the role resolves to what the detector reports, and only when detection is on.
        let registry = DefaultToolRegistry::with_detector(true, None, finds());
        assert_eq!(registry.find("NASM").unwrap().executable, nasm);
        assert_eq!(registry.all().keys().collect::<Vec<_>>(), ["nasm"]);
        assert!(
            DefaultToolRegistry::with_detector(false, None, finds())
                .find("nasm")
                .is_none()
        );

        // A picked folder: what the detector reports there is registered and saved.
        let registry = DefaultToolRegistry::with_detector(false, Some(config.clone()), finds());
        let added = registry.register_folder(&temp.file("anywhere")).unwrap();
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].source, SOURCE_REGISTERED);
        let reloaded = DefaultToolRegistry::with_config(false, Some(config));
        reloaded.load_from_global_config();
        assert_eq!(reloaded.find("nasm").unwrap().executable, nasm);
    }

    #[test]
    fn a_registered_folder_is_remembered_with_its_roles() {
        let temp = TempDir::new();
        let tasm = temp.write("tasm/bin/TASM.EXE", "MZ Turbo Assembler Version 4.1 ");
        let td = temp.write("tasm/bin/TD.EXE", "MZ");
        let config = temp.file("config/tools.toml");

        let registry = DefaultToolRegistry::with_config(false, Some(config.clone()));
        let added = registry.register_folder(&temp.file("tasm")).unwrap();

        assert_eq!(added.len(), 2, "TD is registered once even though it fills two roles");
        assert!(added.iter().all(|tool| tool.source == "registered"));
        assert_eq!(registry.find("tasm").unwrap().version, "4.1");
        assert!(config.is_file());

        let reloaded = DefaultToolRegistry::with_config(false, Some(config));
        reloaded.load_from_global_config();
        assert_eq!(reloaded.find("tasm").unwrap(), registry.find("tasm").unwrap());
        assert_eq!(reloaded.find("tasm").unwrap().executable, tasm);
        assert_eq!(reloaded.find("turbo-debugger").unwrap().executable, td);
    }

    #[test]
    fn any_dosbox_means_the_classic_one_first() {
        let temp = TempDir::new();
        let registry = DefaultToolRegistry::empty();
        let dosbox_x = registered("dosbox-x", "2026.08.31", temp.file("dosbox-x.exe"), HostKind::Win64);
        let classic = registered("dosbox-0.74", "0.74-3", temp.file("dosbox.exe"), HostKind::Win32Console);
        // Detection puts whatever it finds first in the "dosbox" role; the preference must still win.
        registry.register_role("dosbox", dosbox_x.clone());
        registry.register_role("dosbox-x", dosbox_x.clone());
        registry.register_role("dosbox-0.74", classic.clone());

        assert_eq!(registry.find("dosbox"), Some(classic.clone()));
        assert_eq!(
            registry.all().get("dosbox"),
            Some(&classic),
            "Tool Doctor shows the DOSBox the IDE will use"
        );
        assert_eq!(registry.find("dosbox-x"), Some(dosbox_x));
    }

    #[test]
    fn detected_tools_are_not_written_down() {
        let temp = TempDir::new();
        let config = temp.file("tools.toml");
        let registry = DefaultToolRegistry::with_config(false, Some(config.clone()));
        registry.register(detected("nasm", "3.01", temp.file("n.exe"), HostKind::Win64));
        registry.register(registered("tasm", "4.1", temp.file("TASM.EXE"), HostKind::DosReal));

        registry.save_to_global_config().unwrap();

        let saved = fs::read_to_string(config).unwrap();
        assert!(saved.contains("tasm"));
        assert!(!saved.contains("nasm"), "{saved}");
        assert!(!temp.file("tools.toml.tmp").exists());
    }

    #[test]
    fn a_damaged_file_does_not_stop_the_registry() {
        let temp = TempDir::new();
        const UNKNOWN_HOST: &str = "{ id = \"tasm\", host = \"NOT_A_HOST\", executable = \"x\" }";
        let config = temp.write("tools.toml", format!("tools = [ {UNKNOWN_HOST}, broken"));

        let registry = DefaultToolRegistry::with_config(false, Some(config.clone()));
        registry.load_from_global_config();
        assert_eq!(registry.find("tasm"), None);

        // An entry that names no known host is skipped; the others are kept.
        fs::write(
            &config,
            format!("tools = [ {UNKNOWN_HOST}, {{ id = \"td\", executable = \"y\" }} ]"),
        )
        .unwrap();
        registry.load_from_global_config();
        assert_eq!(registry.find("tasm"), None);
        assert_eq!(registry.find("td").unwrap().host_kind, HostKind::DosReal);
    }

    #[test]
    fn a_missing_folder_is_reported() {
        let temp = TempDir::new();
        let registry = DefaultToolRegistry::with_config(false, Some(temp.file("tools.toml")));

        let error = registry.register_folder(&temp.file("nowhere")).unwrap_err();
        assert_eq!(error.code, "tools.folder.missing");
        assert_eq!(error.arguments, [temp.file("nowhere").display().to_string()]);
    }

    #[test]
    fn a_folder_without_tools_registers_nothing_and_writes_nothing() {
        let temp = TempDir::new();
        let config = temp.file("tools.toml");
        temp.create_dir("empty");

        let registry = DefaultToolRegistry::with_config(false, Some(config.clone()));
        assert!(registry.register_folder(&temp.file("empty")).unwrap().is_empty());
        assert!(!config.exists());
    }

    #[test]
    fn falls_back_to_detection_when_the_registered_executable_no_longer_exists() {
        let temp = TempDir::new();
        let existing = temp.write("detected-tasm.exe", "");
        let registry = DefaultToolRegistry::empty();
        let detected_tool = detected("tasm", "3.2", existing, HostKind::DosReal);
        registry.register_role(
            "tasm",
            registered("tasm", "4.1", temp.file("old-tasm.exe"), HostKind::DosReal),
        );
        registry.register_role("tasm", detected_tool.clone());

        assert_eq!(registry.find("tasm"), Some(detected_tool.clone()));
        assert_eq!(registry.all().get("tasm"), Some(&detected_tool));
    }

    #[test]
    fn a_registered_tool_that_went_missing_is_still_named_when_nothing_replaces_it() {
        let temp = TempDir::new();
        let registry = DefaultToolRegistry::empty();
        let gone = registered("tasm", "4.1", temp.file("old-tasm.exe"), HostKind::DosReal);
        registry.register(gone.clone());

        assert_eq!(registry.find("TASM"), Some(gone));
        assert_eq!(registry.find("tlink"), None);
    }

    #[test]
    fn refresh_clears_the_detected_cache_and_reloads_the_configuration() {
        let temp = TempDir::new();
        let config = temp.file("tools.toml");
        let (first, second) = (temp.write("tasm1.exe", ""), temp.write("tasm2.exe", ""));
        let saved_with = |executable: &Path| {
            let writer = DefaultToolRegistry::with_config(false, Some(config.clone()));
            writer.register(registered("tasm", "4.1", executable.to_path_buf(), HostKind::DosReal));
            writer.save_to_global_config().unwrap();
        };

        saved_with(&first);
        let registry = DefaultToolRegistry::with_config(false, Some(config.clone()));
        registry.load_from_global_config();
        assert_eq!(registry.find("tasm").unwrap().executable, first);

        // The configuration changes behind the registry's back; it keeps what it loaded until refreshed.
        saved_with(&second);
        assert_eq!(registry.find("tasm").unwrap().executable, first);
        registry.refresh();
        assert_eq!(registry.find("tasm").unwrap().executable, second);
    }
}
