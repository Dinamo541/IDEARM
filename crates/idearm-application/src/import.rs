use std::fs;
use std::path::{Path, PathBuf};

use idearm_domain::CodedError;
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::target_profiles;
use idearm_domain::model::{
    DebugConfiguration, DistConfiguration, Project, ProjectInfo, Resources, RunConfiguration, Sources, TargetSelection,
    ToolchainSelection, default_build_configurations,
};
use idearm_domain::port::{GENERATED_MARKER, GENERATED_MARKER_CONTENT, ProjectRepository, ToolchainProvider};

use crate::create::{GITIGNORE, chosen, require_valid_name};
use crate::{classify, paths};

/// Folders that hold tools, outputs or editor state, never the sources of the program.
const IGNORED_DIRS: [&str; 12] = [
    ".git",
    ".vscode",
    "build",
    "dist",
    ".idearm",
    "target",
    "node_modules",
    ".idea",
    "herramientas",
    "tools",
    "tool",
    "bin",
];

const ENTRY_PROCEDURES: [&str; 3] = ["MAIN", "START", "INICIO"];

/// What to import and the choices that override what the sources suggest. Blank values count as absent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportRequest {
    pub directory: PathBuf,
    pub project_name: Option<String>,
    pub target_profile: Option<String>,
    pub cpu: Option<String>,
    pub preferred_toolchain: Option<String>,
}

impl ImportRequest {
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
            ..Self::default()
        }
    }
}

/// Turns a folder of existing x86 Assembly code into a project: finds the entry
/// point and the other modules, infers the dialect (TASM or MASM), and writes the
/// project description and a `.gitignore`.
pub struct ImportProject<'a> {
    repository: &'a dyn ProjectRepository,
    toolchains: Vec<&'a dyn ToolchainProvider>,
}

impl<'a> ImportProject<'a> {
    /// `toolchains` are in order of preference: sources that fit several equally go to the first one.
    pub fn new(repository: &'a dyn ProjectRepository, toolchains: Vec<&'a dyn ToolchainProvider>) -> Self {
        Self { repository, toolchains }
    }

    pub fn execute(&self, request: &ImportRequest) -> Result<Project, CodedError> {
        let root = absolute_normalized(&request.directory);
        let shown = root.to_string_lossy();
        let fail = |code: &str, message: String| CodedError::new(code, message).with_arguments([shown.clone()]);
        if !root.is_dir() {
            return Err(fail(
                "project.import.invalid_dir",
                format!("Directory does not exist or is not a directory: {shown}"),
            ));
        }
        if root.join("idearm.toml").exists() {
            return Err(fail(
                "project.already.configured",
                format!("Project is already configured at: {shown}"),
            ));
        }
        let sources = discover_sources(&root).map_err(|failure| {
            fail(
                "project.import.scan_failed",
                format!("Failed to scan directory for assembly sources: {shown}: {failure}"),
            )
        })?;
        let Some(entry) = entry_point(&sources) else {
            return Err(fail(
                "project.no_sources",
                format!("No .ASM source files found in: {shown}"),
            ));
        };
        let relative = |file: &PathBuf| paths::relative_slashed(&root, file).unwrap_or_default();
        let mut modules: Vec<String> = sources.iter().filter(|file| *file != entry).map(relative).collect();
        modules.sort();

        let profile = chosen(&request.target_profile).unwrap_or("dos-exe-16");
        let (toolchain, version) = self.toolchain(chosen(&request.preferred_toolchain), profile, &sources)?;
        let name = match chosen(&request.project_name) {
            Some(name) => require_valid_name(name)?,
            None => sanitized_name(&root),
        };

        if !root.join(".gitignore").exists() {
            // The project works without it, so a folder that cannot be written to is not a reason to fail.
            let _ = fs::write(root.join(".gitignore"), GITIGNORE);
        }
        mark_generated_folders(&root);

        let project = Project {
            schema: 1,
            info: ProjectInfo::new(name, "0.1.0"),
            target: TargetSelection::new(profile, chosen(&request.cpu).unwrap_or("8086")),
            toolchain: ToolchainSelection::new(toolchain, version),
            sources: Sources {
                modules,
                ..Sources::entry_only(relative(entry))
            },
            resources: Resources::default(),
            build: default_build_configurations(),
            run: RunConfiguration::default(),
            debug: DebugConfiguration::new(DebugConfiguration::EMULATOR),
            dist: DistConfiguration {
                launcher: true,
                zip: false,
            },
        };
        self.repository.save(&root, &project)?;
        Ok(project)
    }
}

impl ImportProject<'_> {
    /// The toolchain of the project and the version constraint it starts with: the one asked for, else
    /// the one most of the sources are written for among those that build the target.
    fn toolchain(
        &self,
        preferred: Option<&str>,
        profile: &str,
        sources: &[PathBuf],
    ) -> Result<(String, &'static str), CodedError> {
        if let Some(preferred) = preferred {
            let known = self.toolchains.iter().find(|provider| provider.id() == preferred);
            return Ok((
                preferred.to_string(),
                known.map_or("", |provider| provider.dialect().default_version),
            ));
        }
        let target = target_profiles::require(profile)?.support();
        let able: Vec<&dyn ToolchainProvider> = self
            .toolchains
            .iter()
            .copied()
            .filter(|provider| provider.supports().contains(&target))
            .collect();
        let provider = classify::toolchain_of(sources, &able).ok_or_else(|| {
            CodedError::new(
                "toolchain.provider.unavailable",
                format!("No toolchain builds {profile} programs."),
            )
            .with_arguments([profile])
        })?;
        Ok((provider.id().to_string(), provider.dialect().default_version))
    }
}

/// Every `.asm` file of the folder, in path order, outside the folders that never hold sources.
pub(crate) fn discover_sources(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut sources: Vec<PathBuf> = paths::walk_files(root, usize::MAX)?
        .into_iter()
        .filter(|file| {
            let relative = paths::relative_slashed(root, file).unwrap_or_default().to_lowercase();
            relative.ends_with(".asm") && !relative.split('/').any(|part| IGNORED_DIRS.contains(&part))
        })
        .collect();
    sources.sort();
    Ok(sources)
}

/// `main.asm` wherever it is, else the first file that declares a start, else the first file.
fn entry_point(sources: &[PathBuf]) -> Option<&PathBuf> {
    let named_main = |file: &&PathBuf| {
        file.file_name()
            .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("main.asm"))
    };
    sources
        .iter()
        .find(named_main)
        .or_else(|| sources.iter().find(|file| declares_start(file)))
        .or(sources.first())
}

/// Whether the source says a program starts in it: with `.STARTUP`, or with a procedure of a usual name.
pub(crate) fn declares_start(file: &Path) -> bool {
    paths::read_source(file).is_ok_and(|content| {
        let words = words(&content);
        words.iter().any(|word| word.text == ".STARTUP")
            || words.windows(2).any(|pair| {
                ENTRY_PROCEDURES.contains(&pair[0].text.as_str()) && pair[1].text == "PROC" && pair[1].spaced
            })
    })
}

/// One identifier of a source, in upper case.
struct Word {
    text: String,
    /// Whether only white space separates it from the word before it.
    spaced: bool,
}

/// The identifiers of a source: runs of letters, digits and underscores, with a
/// leading dot kept so `.STARTUP` reads as one word.
fn words(content: &str) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    let mut current = String::new();
    // Whether everything since the previous word is white space; nothing precedes the first word.
    let mut gap_is_space = false;
    for c in content.chars().chain([' ']) {
        if c.is_ascii_alphanumeric() || c == '_' || (c == '.' && current.is_empty()) {
            current.push(c.to_ascii_uppercase());
            continue;
        }
        if current == "." {
            // A dot that starts no word is punctuation like any other.
            current.clear();
            gap_is_space = false;
        } else if !current.is_empty() {
            words.push(Word {
                text: std::mem::take(&mut current),
                spaced: gap_is_space,
            });
            gap_is_space = true;
        }
        gap_is_space &= c.is_whitespace();
    }
    words
}

pub(crate) fn sanitized_name(root: &Path) -> String {
    let folder = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let cleaned: String = folder
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "_.-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.trim().is_empty() {
        "ImportedProject".to_string()
    } else {
        cleaned
    }
}

/// Marks pre-existing `build` and `dist` folders as generated, so cleaning and invalidation may remove them.
fn mark_generated_folders(root: &Path) {
    for folder in ["build", "dist"].map(|name| root.join(name)) {
        let marker = folder.join(GENERATED_MARKER);
        if folder.is_dir() && !marker.exists() {
            // Without the marker the folder is simply never cleaned, which is the safe outcome.
            let _ = fs::write(marker, GENERATED_MARKER_CONTENT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classify::tests::Offered;
    use crate::testing::{FakeRepository, TempDir};
    use idearm_domain::model::SourceDialect;

    /// Imports with TASM, MASM and NASM known, in that order.
    fn importing(repository: &FakeRepository, request: &ImportRequest) -> Result<Project, CodedError> {
        let (tasm, masm, nasm) = (Offered::tasm(true), Offered::masm(true), Offered::nasm(true));
        ImportProject::new(repository, vec![&tasm, &masm, &nasm]).execute(request)
    }

    fn import(directory: &Path) -> Result<Project, CodedError> {
        importing(&FakeRepository::empty(), &ImportRequest::new(directory))
    }

    #[test]
    fn imports_multi_module_project_with_main_entry() {
        let outer = TempDir::new("import-multi");
        outer.write(
            "MyGame/src/main.asm",
            ".model small\n.code\nmain proc\n    ret\nmain endp\nend main\n",
        );
        outer.write(
            "MyGame/src/extras.asm",
            ".model small\n.code\ncalc proc\n    ret\ncalc endp\nend\n",
        );
        let repository = FakeRepository::empty();

        let project = importing(&repository, &ImportRequest::new(outer.file("MyGame"))).unwrap();

        assert_eq!(project.info.name, "MyGame");
        assert_eq!(project.sources.entry, "src/main.asm");
        assert_eq!(project.sources.modules, ["src/extras.asm"]);
        assert_eq!(repository.saved_roots(), [outer.file("MyGame")]);
        assert_eq!(fs::read_to_string(outer.file("MyGame/.gitignore")).unwrap(), GITIGNORE);
    }

    #[test]
    fn infers_masm_when_masm_directives_present() {
        let folder = TempDir::new("import-masm");
        folder.write(
            "MAIN.ASM",
            ".386\n.model flat\noption scoped\ninvoke ExitProcess, 0\nend\n",
        );
        let project = import(folder.path()).unwrap();
        assert_eq!(
            (project.toolchain.id.as_str(), project.toolchain.version.as_str()),
            ("microsoft-masm", ">=6.11")
        );
    }

    #[test]
    fn infers_tasm_when_tasm_directives_present() {
        let folder = TempDir::new("import-tasm");
        folder.write("MAIN.ASM", "ideal\nmodel small\np386\nends\nend\n");
        let project = import(folder.path()).unwrap();
        assert_eq!(
            (project.toolchain.id.as_str(), project.toolchain.version.as_str()),
            ("borland-tasm", ">=3.2")
        );
    }

    #[test]
    fn respects_explicit_preferred_toolchain() {
        let folder = TempDir::new("import-preferred");
        folder.write("MAIN.ASM", "; simple code");
        let request = ImportRequest {
            project_name: Some("CustomApp".into()),
            target_profile: Some("dos-exe-16".into()),
            cpu: Some("8086".into()),
            preferred_toolchain: Some("microsoft-masm".into()),
            ..ImportRequest::new(folder.path())
        };
        let project = importing(&FakeRepository::empty(), &request).unwrap();
        assert_eq!(project.toolchain.id, "microsoft-masm");
        assert_eq!(project.info.name, "CustomApp");
    }

    /// The import knows no toolchain by name: it asks the providers which one builds the target.
    #[test]
    fn the_toolchain_is_one_that_builds_the_target_and_its_version_is_the_providers() {
        let folder = TempDir::new("import-providers");
        folder.write("MAIN.ASM", "; simple code");
        let request = ImportRequest {
            target_profile: Some("win-pe64-console".into()),
            ..ImportRequest::new(folder.path())
        };
        let project = importing(&FakeRepository::empty(), &request).unwrap();
        assert_eq!(
            (project.toolchain.id.as_str(), project.toolchain.version.as_str()),
            ("nasm", ">=2.14")
        );

        let dos = [idearm_domain::model::target_profiles::dos_exe_16()];
        let other = Offered::new(
            "other-assembler",
            dos.to_vec(),
            SourceDialect {
                default_version: ">=9",
                ..Default::default()
            },
            true,
        );
        let project =
            ImportProject::new(&FakeRepository::empty(), vec![&other]).execute(&ImportRequest::new(folder.path()));
        let project = project.unwrap();
        assert_eq!(
            (project.toolchain.id.as_str(), project.toolchain.version.as_str()),
            ("other-assembler", ">=9")
        );

        let nobody =
            ImportProject::new(&FakeRepository::empty(), Vec::new()).execute(&ImportRequest::new(folder.path()));
        assert_eq!(nobody.unwrap_err().code, "toolchain.provider.unavailable");
    }

    #[test]
    fn rejects_already_configured_directory() {
        let folder = TempDir::new("import-configured");
        folder.write("idearm.toml", "");
        folder.write("MAIN.ASM", "");
        assert_eq!(import(folder.path()).unwrap_err().code, "project.already.configured");
    }

    #[test]
    fn rejects_directory_with_no_asm_sources() {
        let folder = TempDir::new("import-empty");
        folder.write("README.md", "No code here");
        folder.write("tools/tasm/DEMO.ASM", "; a sample shipped with the assembler");
        assert_eq!(import(folder.path()).unwrap_err().code, "project.no_sources");
    }

    #[test]
    fn marks_pre_existing_build_and_dist_directories() {
        let folder = TempDir::new("import-legacy");
        folder.write("main.asm", ".code\nmain proc\nret\nmain endp\nend main");
        folder.create_dir("build");
        folder.create_dir("dist");

        import(folder.path()).unwrap();

        for generated in ["build", "dist"] {
            let marker = folder.file(generated).join(GENERATED_MARKER);
            assert_eq!(fs::read_to_string(marker).unwrap(), GENERATED_MARKER_CONTENT);
        }
    }

    #[test]
    fn without_a_main_file_the_one_that_declares_a_start_is_the_entry() {
        let folder = TempDir::new("import-entry");
        folder.write("alpha.asm", "helper proc\nret\nhelper endp\nend\n");
        folder.write("juego.asm", ".code\ninicio  PROC\nret\ninicio endp\nend inicio\n");
        let project = import(folder.path()).unwrap();
        assert_eq!(project.sources.entry, "juego.asm");
        assert_eq!(project.sources.modules, ["alpha.asm"]);
    }

    #[test]
    fn reads_directives_as_whole_words() {
        let texts = |content: &str| words(content).into_iter().map(|word| word.text).collect::<Vec<_>>();
        assert_eq!(texts("  .startup\nmov ax,@data"), [".STARTUP", "MOV", "AX", "DATA"]);
        assert_eq!(texts("idealism p386x"), ["IDEALISM", "P386X"]);
        let spaced: Vec<bool> = words("option  scoped, proto:near")
            .into_iter()
            .map(|word| word.spaced)
            .collect();
        assert_eq!(spaced, [false, true, false, false]);
    }
}
