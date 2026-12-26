//! The copy of a program's sources that an implicit project is built from (ADR-019). The folder the
//! sources come from is only read.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use idearm_domain::files::absolute_normalized;
use idearm_domain::port::SourceMirror;

/// What a mirror holds besides the sources and is never touched here: the project description, and the
/// folders a build, a package and the lock write.
const KEPT_FILE: &str = "idearm.toml";
const KEPT_FOLDERS: [&str; 3] = ["build", "dist", ".idearm"];

#[derive(Debug, Default)]
pub struct FileSourceMirror;

impl FileSourceMirror {
    pub fn new() -> Self {
        Self
    }
}

/// Windows names one file under any letter case.
fn fold(relative: &str) -> String {
    relative.replace('\\', "/").to_uppercase()
}

fn resolve(base: &Path, relative: &str) -> PathBuf {
    let mut path = base.to_path_buf();
    path.extend(relative.split(['/', '\\']).filter(|segment| !segment.is_empty()));
    path
}

/// The files under `folder` that are sources of the mirror, as paths relative to `root`.
fn mirrored(root: &Path, folder: &Path, found: &mut Vec<(PathBuf, String)>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        let relative = path
            .strip_prefix(root)
            .map_err(io::Error::other)?
            .to_string_lossy()
            .replace('\\', "/");
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if !(folder == root && KEPT_FOLDERS.contains(&relative.as_str())) {
                mirrored(root, &path, found)?;
            }
        } else if kind.is_file() && !relative.eq_ignore_ascii_case(KEPT_FILE) {
            found.push((path, relative));
        }
    }
    Ok(())
}

impl SourceMirror for FileSourceMirror {
    fn synchronize(&self, folder: &Path, mirror: &Path, files: &[String]) -> io::Result<()> {
        if absolute_normalized(mirror).starts_with(absolute_normalized(folder)) {
            return Err(io::Error::other("the mirror would be inside the folder it mirrors"));
        }
        fs::create_dir_all(mirror)?;
        let wanted: HashSet<String> = files.iter().map(|file| fold(file)).collect();
        let mut present = Vec::new();
        mirrored(mirror, mirror, &mut present)?;
        for (stale, _) in present.iter().filter(|(_, relative)| !wanted.contains(&fold(relative))) {
            fs::remove_file(stale)?;
        }
        for file in files {
            let content = fs::read(resolve(folder, file))?;
            let copy = resolve(mirror, file);
            if fs::read(&copy).ok().as_ref() != Some(&content) {
                if let Some(parent) = copy.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(copy, content)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    fn names(folder: &Path) -> Vec<String> {
        fn collect(root: &Path, folder: &Path, found: &mut Vec<String>) {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    collect(root, &path, found);
                } else {
                    found.push(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        let mut found = Vec::new();
        collect(folder, folder, &mut found);
        found.sort();
        found
    }

    fn files(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn the_mirror_holds_exactly_the_files_asked_for_and_the_folder_is_only_read() {
        let temp = TempDir::new();
        temp.write("student/GAME.ASM", "; game\n");
        temp.write("student/lib/keys.inc", "ESCAPE EQU 27\n");
        temp.write("student/notes.txt", "homework\n");
        let (student, mirror) = (temp.file("student"), temp.file("settings/implicit/student-1f"));
        let before = names(&student);

        FileSourceMirror::new()
            .synchronize(&student, &mirror, &files(&["GAME.ASM", "lib/keys.inc"]))
            .unwrap();

        assert_eq!(names(&mirror), ["GAME.ASM", "lib/keys.inc"]);
        assert_eq!(
            fs::read_to_string(mirror.join("lib/keys.inc")).unwrap(),
            "ESCAPE EQU 27\n"
        );
        assert_eq!(names(&student), before);
    }

    #[test]
    fn an_unchanged_file_keeps_its_time_and_what_left_the_program_is_removed() {
        let temp = TempDir::new();
        temp.write("student/one.asm", "; one\n");
        temp.write("student/two.asm", "; two\n");
        let (student, mirror) = (temp.file("student"), temp.file("mirror"));
        let sources = FileSourceMirror::new();
        sources.synchronize(&student, &mirror, &files(&["one.asm"])).unwrap();
        // What a build and the project description left there.
        temp.write("mirror/build/debug/bin/one.exe", "MZ");
        temp.write("mirror/.idearm/operation.lock", "");
        temp.write("mirror/idearm.toml", "schema = 1\n");
        let written = || fs::metadata(mirror.join("one.asm")).unwrap().modified().unwrap();
        let first = written();

        std::thread::sleep(std::time::Duration::from_millis(30));
        sources.synchronize(&student, &mirror, &files(&["one.asm"])).unwrap();
        assert_eq!(written(), first, "so the build can tell that nothing changed");

        temp.write("student/one.asm", "; one, edited\n");
        sources.synchronize(&student, &mirror, &files(&["one.asm"])).unwrap();
        assert!(written() > first);
        assert_eq!(fs::read_to_string(mirror.join("one.asm")).unwrap(), "; one, edited\n");

        // The other program of the folder takes the mirror over.
        sources.synchronize(&student, &mirror, &files(&["two.asm"])).unwrap();
        assert_eq!(
            names(&mirror),
            [
                ".idearm/operation.lock",
                "build/debug/bin/one.exe",
                "idearm.toml",
                "two.asm"
            ]
        );
    }

    #[test]
    fn a_mirror_inside_the_folder_it_mirrors_is_refused() {
        let temp = TempDir::new();
        temp.write("student/one.asm", "; one\n");
        let student = temp.file("student");

        let refused = FileSourceMirror::new().synchronize(&student, &student.join("mirror"), &files(&["one.asm"]));

        assert!(refused.is_err());
        assert_eq!(names(&student), ["one.asm"]);
    }
}
