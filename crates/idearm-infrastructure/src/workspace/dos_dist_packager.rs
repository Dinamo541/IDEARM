//! Packages a standalone distribution of a DOS MZ or COM program: the release program and its
//! resources, laid out as Run lays them out, a `dosbox.conf` that starts the program, a Windows
//! launcher (`run.bat`) that looks for DOSBox, a readme, and optionally a zip of them all.

use std::fs;
use std::path::{Path, PathBuf};

use idearm_domain::CodedError;
use idearm_domain::dist::DistResult;
use idearm_domain::files::absolute_normalized;
use idearm_domain::files::file_names::with_lower_case_extension;
use idearm_domain::model::{DistConfiguration, Project, TargetProfile};
use idearm_domain::port::{DistPackager, GENERATED_MARKER, GENERATED_MARKER_CONTENT};

use super::dist_packager::{copy_resources, create_zip, reset_generated_directory};
use crate::failure::{Failure, reason};

/// `lfn=true` lets DOSBox-X open resources whose names are not 8.3, such as `inv_bottom.spr`;
/// older DOSBox builds do not know the setting, log that it is unknown and run as before.
const DOSBOX_CONF: &str = r#"[sdl]
fullscreen=false
autolock=false

[dos]
lfn=true

[autoexec]
@echo off
mount C .
C:
{{EXE_NAME}}
exit
"#;

const RUN_BAT: &str = r#"@echo off
setlocal enabledelayedexpansion

cd /d "%~dp0"

:: 1. Search in PATH for dosbox-x or dosbox
where dosbox-x.exe >nul 2>&1
if %ERRORLEVEL% equ 0 (
    dosbox-x.exe -fastlaunch -conf dosbox.conf
    exit /b %ERRORLEVEL%
)

where dosbox.exe >nul 2>&1
if %ERRORLEVEL% equ 0 (
    dosbox.exe -conf dosbox.conf
    exit /b %ERRORLEVEL%
)

:: 2. Check IDEARM local AppData tools
for /d %%D in ("%LOCALAPPDATA%\IDEARM\tools\dosbox-x-*") do (
    if exist "%%D\bin\x64\Release\dosbox-x.exe" (
        "%%D\bin\x64\Release\dosbox-x.exe" -fastlaunch -conf dosbox.conf
        exit /b !ERRORLEVEL!
    )
    if exist "%%D\dosbox-x.exe" (
        "%%D\dosbox-x.exe" -fastlaunch -conf dosbox.conf
        exit /b !ERRORLEVEL!
    )
)

:: 3. Check standard installation directories
if exist "%ProgramFiles%\DOSBox-X\dosbox-x.exe" (
    "%ProgramFiles%\DOSBox-X\dosbox-x.exe" -fastlaunch -conf dosbox.conf
    exit /b %ERRORLEVEL%
)
if exist "%ProgramFiles(x86)%\DOSBox-0.74-3\dosbox.exe" (
    "%ProgramFiles(x86)%\DOSBox-0.74-3\dosbox.exe" -conf dosbox.conf
    exit /b %ERRORLEVEL%
)
if exist "%ProgramFiles%\DOSBox-Staging\dosbox.exe" (
    "%ProgramFiles%\DOSBox-Staging\dosbox.exe" -conf dosbox.conf
    exit /b %ERRORLEVEL%
)

echo.
echo =======================================================================
echo ERROR: DOSBox or DOSBox-X was not found on your system!
echo.
echo This application is a 16-bit DOS program ({{EXE_NAME}}) and requires an
echo emulator to run on 64-bit Windows.
echo.
echo Please install DOSBox-X (https://dosbox-x.com/) or DOSBox 0.74-3,
echo or place dosbox.exe into this directory or your system PATH.
echo =======================================================================
echo.
pause
exit /b 1
"#;

const README: &str = r#"=======================================================================
{{NAME}} version {{VERSION}}
Target: 16-bit DOS Executable (x86 8086)
Packaged by IDEARM (IDE Specialized in x86 Assembly)
=======================================================================

HOW TO RUN:

1. On 64-bit Windows (Windows 10 / 11):
   - Double-click run.bat.
   - run.bat will automatically detect DOSBox-X, DOSBox-Staging, or
     DOSBox 0.74 on your system and launch the program.

2. On Real DOS / FreeDOS / Virtual Machine:
   - Boot your machine into MS-DOS or FreeDOS.
   - Copy this folder or {{EXE_NAME}} to your drive.
   - Run: {{EXE_NAME}}

3. Manual DOSBox execution:
   - Open your DOSBox emulator.
   - Mount this folder as drive C:
       mount c .
       c:
       {{EXE_NAME}}

=======================================================================
"#;

#[derive(Debug, Default)]
pub struct DosDistPackager;

impl DosDistPackager {
    pub fn new() -> Self {
        Self
    }
}

impl DistPackager for DosDistPackager {
    fn supports(&self, profile: &TargetProfile) -> bool {
        profile.platform.eq_ignore_ascii_case("DOS")
            && ["MZ", "COM"]
                .iter()
                .any(|format| profile.executable_format.eq_ignore_ascii_case(format))
    }

    fn package(
        &self,
        project: &Project,
        release_executable: &Path,
        dist_directory: &Path,
        resources: &[PathBuf],
        config: &DistConfiguration,
    ) -> Result<DistResult, CodedError> {
        package(project, release_executable, dist_directory, resources, config).map_err(|failure| {
            failure.coded_or(|cause| {
                let reason = cause.to_string();
                CodedError::new("dist.packaging.failed", format!("Failed to package project: {reason}"))
                    .with_arguments([reason])
            })
        })
    }
}

fn package(
    project: &Project,
    release_executable: &Path,
    dist_directory: &Path,
    resources: &[PathBuf],
    config: &DistConfiguration,
) -> Result<DistResult, Failure> {
    reset_generated_directory(dist_directory)?;
    fs::write(dist_directory.join(GENERATED_MARKER), GENERATED_MARKER_CONTENT)?;

    // 1. The release program, with the extension spelled as the IDE writes it.
    let name = release_executable
        .file_name()
        .ok_or_else(|| reason("The release executable has no name."))?;
    let executable_name = with_lower_case_extension(&name.to_string_lossy());
    let main_executable = dist_directory.join(&executable_name);
    fs::copy(release_executable, &main_executable)?;
    let mut packaged_files = vec![main_executable.clone()];

    // 2. The resources where Run puts them: at their project path, next to the program.
    let project_root = absolute_normalized(dist_directory).parent().map(Path::to_path_buf);
    let mut warnings = Vec::new();
    for copied in copy_resources(project_root.as_deref(), dist_directory, resources)? {
        for part in copied.strip_prefix(dist_directory).unwrap_or(&copied) {
            let name = part.to_string_lossy();
            if !is_dos_83(&name) {
                warnings.push(format!(
                    "Resource '{name}' exceeds DOS 8.3 naming and requires an LFN-enabled emulator."
                ));
            }
        }
        packaged_files.push(copied);
    }

    // 3. What starts the program: the DOSBox configuration, the launcher and the readme.
    let launcher_script = dist_directory.join("run.bat");
    let readme = README
        .replace("{{NAME}}", &project.info.name)
        .replace("{{VERSION}}", &project.info.version);
    // cmd.exe reads a batch file by its CRLF line ends; with bare LF it can lose its place at a label or a
    // block. The templates are LF in this source whatever the checkout does.
    let launcher = RUN_BAT.replace("\r\n", "\n").replace('\n', "\r\n");
    for (file, template) in [
        (dist_directory.join("dosbox.conf"), DOSBOX_CONF),
        (launcher_script.clone(), launcher.as_str()),
        (dist_directory.join("readme.txt"), readme.as_str()),
    ] {
        fs::write(&file, template.replace("{{EXE_NAME}}", &executable_name))?;
        packaged_files.push(file);
    }

    // 4. The optional zip, inside dist so Clean removes it with the rest.
    if config.zip {
        let bundle = format!("{}-{}.zip", project.info.name.to_lowercase(), project.info.version);
        let bundle = dist_directory.join(bundle);
        create_zip(dist_directory, &bundle)?;
        packaged_files.push(bundle);
    }

    Ok(DistResult {
        dist_directory: dist_directory.to_path_buf(),
        main_executable,
        launcher_script: Some(launcher_script),
        packaged_files,
        warnings,
    })
}

/// Whether a file or folder name fits DOS: up to eight characters, then at most one extension
/// of up to three.
fn is_dos_83(name: &str) -> bool {
    let (stem, extension) = name.split_once('.').unwrap_or((name, ""));
    !stem.is_empty() && stem.len() <= 8 && extension.len() <= 3 && !extension.contains('.')
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs::File;

    use idearm_domain::model::target_profiles;

    use super::*;
    use crate::testing::TempDir;

    const NO_ZIP: DistConfiguration = DistConfiguration {
        launcher: true,
        zip: false,
    };

    fn stored_names(directory: &Path) -> BTreeSet<String> {
        fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }

    fn names(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn supports_dos_programs_only() {
        let packager = DosDistPackager::new();
        assert!(packager.supports(&target_profiles::dos_exe_16()));
        assert!(!packager.supports(&target_profiles::win_pe64_console()));
        assert!(!packager.supports(&target_profiles::linux_elf64()));
    }

    #[test]
    fn packages_the_program_with_what_starts_it() {
        let temp = TempDir::new();
        let release = temp.write("game/build/release/MAIN.EXE", "MZ");
        let resource = temp.write("game/LEVEL.DAT", "LEVEL_DATA");
        let dist = temp.file("game/dist");

        let result = DosDistPackager::new()
            .package(&Project::hello("demo"), &release, &dist, &[resource], &NO_ZIP)
            .unwrap();

        // The user's resource keeps its name, because the program opens it by that name.
        assert_eq!(
            stored_names(&dist),
            names(&[
                ".idearm-generated",
                "MAIN.exe",
                "LEVEL.DAT",
                "dosbox.conf",
                "run.bat",
                "readme.txt"
            ])
        );
        assert_eq!(result.main_executable, dist.join("MAIN.exe"));
        assert_eq!(result.launcher_script, Some(dist.join("run.bat")));
        assert_eq!(result.packaged_files.len(), 5);
        assert!(result.warnings.is_empty(), "{:?}", result.warnings);

        let conf = fs::read_to_string(dist.join("dosbox.conf")).unwrap();
        assert!(
            conf.contains("lfn=true"),
            "DOSBox-X needs long file names for non 8.3 resources: {conf}"
        );
        assert!(conf.contains("mount C .\nC:\nMAIN.exe\nexit\n"), "{conf}");

        let launcher = fs::read_to_string(dist.join("run.bat")).unwrap();
        assert!(launcher.contains("dosbox-x.exe -fastlaunch -conf dosbox.conf"));
        assert!(launcher.contains(r#"for /d %%D in ("%LOCALAPPDATA%\IDEARM\tools\dosbox-x-*") do ("#));
        assert!(launcher.contains("16-bit DOS program (MAIN.exe)"));
        // Hand check C20: run.bat had LF line ends.
        assert!(launcher.starts_with("@echo off\r\n"), "{launcher:?}");
        assert_eq!(launcher.matches('\n').count(), launcher.matches("\r\n").count());

        let readme = fs::read_to_string(dist.join("readme.txt")).unwrap();
        assert!(readme.contains("demo version 0.1.0"), "{readme}");
        assert!(readme.contains("HOW TO RUN"));
        assert!(!readme.contains("{{"), "{readme}");
    }

    #[test]
    fn resource_folders_keep_their_layout_and_long_names_are_warned_about() {
        let temp = TempDir::new();
        let release = temp.write("game/build/release/bin/game.exe", "MZ");
        temp.write("game/sprites/hero.spr", "S");
        temp.write("game/sprites/player_right.spr", "S");
        let dist = temp.file("game/dist");

        let result = DosDistPackager::new()
            .package(
                &Project::hello("demo"),
                &release,
                &dist,
                &[temp.file("game/sprites")],
                &NO_ZIP,
            )
            .unwrap();

        assert!(dist.join("sprites").join("hero.spr").is_file());
        assert!(dist.join("sprites").join("player_right.spr").is_file());
        assert_eq!(result.warnings.len(), 1, "{:?}", result.warnings);
        assert!(result.warnings[0].contains("player_right.spr"));
        assert!(result.warnings[0].contains("8.3"));
    }

    #[test]
    fn dos_names_are_eight_characters_and_an_extension_of_three() {
        for name in ["MAIN.EXE", "sprites", "a.b", "level.d"] {
            assert!(is_dos_83(name), "{name}");
        }
        for name in ["inv_bottom.spr", "a.html", "a.b.c", ".cfg", "a.b."] {
            assert!(!is_dos_83(name), "{name}");
        }
    }

    #[test]
    fn the_zip_holds_the_whole_distribution() {
        let temp = TempDir::new();
        let release = temp.write("game/build/release/MAIN.EXE", "MZ");
        let dist = temp.file("game/dist");

        let result = DosDistPackager::new()
            .package(
                &Project::hello("demo"),
                &release,
                &dist,
                &[],
                &DistConfiguration {
                    launcher: true,
                    zip: true,
                },
            )
            .unwrap();

        let zip = dist.join("demo-0.1.0.zip");
        assert!(result.packaged_files.contains(&zip));
        let mut archive = zip::ZipArchive::new(File::open(&zip).unwrap()).unwrap();
        for entry in ["MAIN.exe", "run.bat", "dosbox.conf", "readme.txt"] {
            assert!(archive.by_name(entry).is_ok(), "{entry}");
        }
        assert!(archive.by_name(".idearm-generated").is_err());
    }

    #[test]
    fn packaging_again_replaces_an_older_package() {
        let temp = TempDir::new();
        let release = temp.write("game/build/release/bin/game.exe", "MZ");
        // What an older IDEARM left behind: upper-case names and a resource no longer declared.
        temp.write("game/dist/.idearm-generated", GENERATED_MARKER_CONTENT);
        temp.write("game/dist/DOSBOX.CONF", "old");
        temp.write("game/dist/OLD.DAT", "old");
        let dist = temp.file("game/dist");

        DosDistPackager::new()
            .package(&Project::hello("demo"), &release, &dist, &[], &NO_ZIP)
            .unwrap();

        assert_eq!(
            stored_names(&dist),
            names(&[".idearm-generated", "game.exe", "dosbox.conf", "run.bat", "readme.txt"])
        );
    }

    #[test]
    fn an_empty_dist_folder_without_the_marker_is_accepted() {
        let temp = TempDir::new();
        let release = temp.write("game/build/release/main.exe", "MZ");
        let dist = temp.file("game/dist");
        fs::create_dir_all(&dist).unwrap();

        DosDistPackager::new()
            .package(&Project::hello("demo"), &release, &dist, &[], &NO_ZIP)
            .unwrap();

        assert!(dist.join(GENERATED_MARKER).is_file());
        assert!(
            fs::read_dir(&dist).unwrap().count() > 1,
            "The program was packaged next to the marker"
        );
    }

    #[test]
    fn a_dist_folder_the_user_owns_is_refused() {
        let temp = TempDir::new();
        let release = temp.write("game/build/release/main.exe", "MZ");
        temp.write("game/dist/notes.txt", "mine");

        let failure = DosDistPackager::new()
            .package(&Project::hello("demo"), &release, &temp.file("game/dist"), &[], &NO_ZIP)
            .unwrap_err();

        assert_eq!(failure.code, "workspace.dist.foreign");
        assert_eq!(fs::read_to_string(temp.file("game/dist/notes.txt")).unwrap(), "mine");
    }
}
