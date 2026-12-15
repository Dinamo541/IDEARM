//! Packages a standalone distribution for native 32-bit and 64-bit Windows PE or
//! Linux ELF executables: the release program and its resources, laid out as Run
//! lays them out, and optionally a zip of both inside `dist`.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use idearm_domain::CodedError;
use idearm_domain::dist::DistResult;
use idearm_domain::files::absolute_normalized;
use idearm_domain::files::file_names::with_lower_case_extension;
use idearm_domain::model::{DistConfiguration, Project, TargetProfile};
use idearm_domain::port::{DistPackager, GENERATED_MARKER, GENERATED_MARKER_CONTENT};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::failure::{Failure, reason};

#[derive(Debug, Default)]
pub struct NativeDistPackager;

impl NativeDistPackager {
    pub fn new() -> Self {
        Self
    }
}

impl DistPackager for NativeDistPackager {
    fn supports(&self, profile: &TargetProfile) -> bool {
        let one_of = |value: &str, accepted: &[&str]| accepted.iter().any(|name| value.eq_ignore_ascii_case(name));
        one_of(&profile.platform, &["Windows", "Linux"])
            && one_of(&profile.executable_format, &["PE32+", "PE32", "ELF64", "ELF32"])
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
                CodedError::new(
                    "dist.package-failed",
                    format!("Failed packaging project distribution: {reason}"),
                )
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
    let main_executable = dist_directory.join(with_lower_case_extension(&name.to_string_lossy()));
    fs::copy(release_executable, &main_executable)?;
    let mut packaged_files = vec![main_executable.clone()];

    // 2. The resources where Run puts them: at their project path, next to the program.
    let project_root = absolute_normalized(dist_directory).parent().map(Path::to_path_buf);
    packaged_files.extend(copy_resources(project_root.as_deref(), dist_directory, resources)?);

    // 3. The optional zip, inside dist so Clean removes it with the rest.
    if config.zip {
        let bundle = format!("{}-{}.zip", project.info.name.to_lowercase(), project.info.version);
        let bundle = dist_directory.join(bundle);
        create_zip(dist_directory, &bundle)?;
        packaged_files.push(bundle);
    }

    Ok(DistResult {
        dist_directory: dist_directory.to_path_buf(),
        main_executable,
        launcher_script: None,
        packaged_files,
        warnings: Vec::new(),
    })
}

pub(super) fn copy_resources(
    project_root: Option<&Path>,
    destination: &Path,
    resources: &[PathBuf],
) -> Result<Vec<PathBuf>, Failure> {
    let mut copied = Vec::new();
    for resource in resources {
        let absolute = absolute_normalized(resource);
        let Some(relative) = project_root.and_then(|root| absolute.strip_prefix(root).ok()) else {
            let resource = resource.display().to_string();
            return Err(CodedError::new(
                "dist.resource.traversal",
                format!("Resource attempts directory traversal: {resource}"),
            )
            .with_arguments([resource])
            .into());
        };
        let target = destination.join(relative);
        let files = if is_dir(&absolute) {
            regular_files(&absolute)?
        } else {
            vec![absolute.clone()]
        };
        for file in files {
            let copy = match file.strip_prefix(&absolute) {
                Ok(below) if !below.as_os_str().is_empty() => target.join(below),
                _ => target.clone(),
            };
            if let Some(parent) = copy.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&file, &copy)?;
            copied.push(copy);
        }
    }
    Ok(copied)
}

/// Empties a folder the IDE generated. A folder that holds something and has no marker is
/// someone else's and is refused; an empty one has nothing to lose and is taken.
pub(super) fn reset_generated_directory(directory: &Path) -> Result<(), Failure> {
    if !directory.exists() {
        fs::create_dir_all(directory)?;
        return Ok(());
    }
    if fs::read_dir(directory)?.next().is_none() {
        return Ok(());
    }
    if !directory.join(GENERATED_MARKER).exists() {
        let directory = directory.display().to_string();
        return Err(CodedError::new(
            "workspace.dist.foreign",
            format!("Directory {directory} was not generated by IDEARM (marker missing). Refusing to overwrite."),
        )
        .with_arguments([directory])
        .into());
    }
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        let removed = if is_dir(&path) {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        if removed.is_err() {
            let path = path.display().to_string();
            return Err(
                CodedError::new("workspace.delete.failed", format!("Cannot clean {path}"))
                    .with_arguments([path])
                    .into(),
            );
        }
    }
    Ok(())
}

pub(super) fn create_zip(source_directory: &Path, zip_file: &Path) -> io::Result<()> {
    // The zip itself and the IDE's marker file stay out of the archive.
    let files: Vec<PathBuf> = regular_files(source_directory)?
        .into_iter()
        .filter(|path| path != zip_file && path.file_name().is_some_and(|name| name != GENERATED_MARKER))
        .collect();
    let mut archive = ZipWriter::new(File::create(zip_file)?);
    for file in files {
        let below = file
            .strip_prefix(source_directory)
            .map_err(|_| reason("workspace.path.outsideBoundary"))?;
        let segments: Vec<_> = below
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect();
        archive.start_file(segments.join("/"), SimpleFileOptions::default())?;
        io::copy(&mut File::open(&file)?, &mut archive)?;
    }
    archive.finish()?;
    Ok(())
}

fn is_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

/// Every regular file under a folder; links are neither followed nor listed.
fn regular_files(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            files.extend(regular_files(&entry.path())?);
        } else if kind.is_file() {
            files.push(entry.path());
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use idearm_domain::model::target_profiles;

    use super::*;
    use crate::testing::TempDir;

    const NO_ZIP: DistConfiguration = DistConfiguration {
        launcher: false,
        zip: false,
    };

    #[test]
    fn supports_windows_pe_and_linux_elf() {
        let packager = NativeDistPackager::new();
        assert!(packager.supports(&target_profiles::win_pe64_console()));
        assert!(packager.supports(&target_profiles::win_pe32_console()));
        assert!(packager.supports(&target_profiles::linux_elf64()));
        assert!(!packager.supports(&target_profiles::dos_exe_16()));
    }

    #[test]
    fn packages_the_native_executable_and_its_resources() {
        let temp = TempDir::new();
        let release = temp.write("program.EXE", "binary content");
        let resource = temp.write("config.json", "{}");
        // dist lives in the project, so resources are laid out relative to its parent.
        let dist = temp.file("dist");

        let result = NativeDistPackager::new()
            .package(&Project::hello("demo"), &release, &dist, &[resource], &NO_ZIP)
            .unwrap();

        assert_eq!(result.main_executable, dist.join("program.exe"));
        assert_eq!(fs::read_dir(&dist).unwrap().count(), 3);
        assert!(dist.join("config.json").is_file());
        assert_eq!(
            fs::read_to_string(dist.join(".idearm-generated")).unwrap(),
            GENERATED_MARKER_CONTENT
        );
        assert_eq!(result.packaged_files.len(), 2);
        assert_eq!(result.launcher_script, None);
    }

    #[test]
    fn resources_keep_their_project_layout_and_the_zip_stays_in_dist() {
        let temp = TempDir::new();
        let release = temp.write("proj/build/release/bin/main.exe", "MZ");
        temp.write("proj/data/levels/one.txt", "1");
        temp.write("proj/data/levels/two.txt", "2");
        temp.write("proj/font.bin", "f");
        let dist = temp.file("proj/dist");

        let result = NativeDistPackager::new()
            .package(
                &Project::hello("demo"),
                &release,
                &dist,
                &[temp.file("proj/data"), temp.file("proj/font.bin")],
                &DistConfiguration {
                    launcher: false,
                    zip: true,
                },
            )
            .unwrap();

        assert!(dist.join("data").join("levels").join("one.txt").is_file());
        assert!(dist.join("data").join("levels").join("two.txt").is_file());
        assert!(dist.join("font.bin").is_file());
        let zip = dist.join("demo-0.1.0.zip");
        assert!(zip.is_file(), "The zip is created inside dist, where Clean removes it");
        assert!(!temp.file("proj/demo-0.1.0.zip").exists());
        let mut archive = zip::ZipArchive::new(File::open(&zip).unwrap()).unwrap();
        assert!(archive.by_name("main.exe").is_ok());
        assert!(archive.by_name("data/levels/one.txt").is_ok());
        assert!(archive.by_name(".idearm-generated").is_err());
        assert!(archive.by_name("demo-0.1.0.zip").is_err());
        assert!(result.packaged_files.contains(&zip));
    }

    #[test]
    fn packaging_again_replaces_the_previous_distribution() {
        let temp = TempDir::new();
        let release = temp.write("main.exe", "MZ");
        let dist = temp.file("dist");
        let packager = NativeDistPackager::new();
        packager
            .package(&Project::hello("demo"), &release, &dist, &[], &NO_ZIP)
            .unwrap();
        temp.write("dist/stale/old.txt", "old");

        packager
            .package(&Project::hello("demo"), &release, &dist, &[], &NO_ZIP)
            .unwrap();
        assert!(!dist.join("stale").exists());
    }

    #[test]
    fn an_empty_dist_folder_without_the_marker_is_accepted() {
        let temp = TempDir::new();
        let release = temp.write("proj/main.exe", "MZ");
        let dist = temp.file("proj/dist");
        fs::create_dir_all(&dist).unwrap();

        NativeDistPackager::new()
            .package(&Project::hello("demo"), &release, &dist, &[], &NO_ZIP)
            .unwrap();

        assert!(dist.join("main.exe").is_file());
        assert!(dist.join(GENERATED_MARKER).is_file());
    }

    #[test]
    fn a_folder_the_ide_did_not_generate_and_outside_resources_are_refused() {
        let temp = TempDir::new();
        let release = temp.write("proj/main.exe", "MZ");
        let outside = temp.write("secret.txt", "x");
        let packager = NativeDistPackager::new();

        let failure = packager
            .package(
                &Project::hello("demo"),
                &release,
                &temp.file("proj/dist"),
                &[outside],
                &NO_ZIP,
            )
            .unwrap_err();
        assert_eq!(failure.code, "dist.resource.traversal");

        temp.write("proj/mine/notes.txt", "mine");
        let failure = packager
            .package(&Project::hello("demo"), &release, &temp.file("proj/mine"), &[], &NO_ZIP)
            .unwrap_err();
        assert_eq!(failure.code, "workspace.dist.foreign");
        assert!(temp.file("proj/mine/notes.txt").is_file());
    }
}
