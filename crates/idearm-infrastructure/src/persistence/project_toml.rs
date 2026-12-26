//! The project description, kept in `idearm.toml`. Unsupported fields are rejected
//! instead of silently discarded.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use idearm_domain::CodedError;
use idearm_domain::model::{
    BuildConfiguration, DebugConfiguration, DistConfiguration, Project, ProjectInfo, Resources, RunConfiguration,
    Sources, TargetSelection, ToolchainSelection, default_build_configurations,
};
use idearm_domain::port::ProjectRepository;
use toml::{Table, Value};

use crate::failure::reason;
use crate::is_configuration_name;
use crate::workspace::safe_paths::is_link_free;

pub const CURRENT_SCHEMA: u32 = 1;
const MAX_FILE_BYTES: u64 = 1024 * 1024;
const FILE_NAME: &str = "idearm.toml";
/// The copy `replace` keeps of a description that could not be read.
const BACKUP_NAME: &str = "idearm.toml.bak";
const INVALID: &str = "project.toml.invalid";

#[derive(Debug, Default)]
pub struct TomlProjectRepository;

impl TomlProjectRepository {
    pub fn new() -> Self {
        Self
    }
}

impl ProjectRepository for TomlProjectRepository {
    /// A description that cannot be read fails with `project.toml.invalid`, whose arguments are what is
    /// wrong (the parser's words, or the name of the field), the file, and the 1-based line it is on,
    /// empty when the line is not known.
    fn load(&self, project_root: &Path) -> Result<Project, CodedError> {
        let file = project_root.join(FILE_NAME);
        let shown = file.display().to_string();
        let unreadable = |reason: String, line: Option<usize>| {
            let place = line.map_or(String::new(), |line| format!(", line {line}"));
            CodedError::new(INVALID, format!("Cannot read project {shown}{place}: {reason}")).with_arguments([
                reason,
                shown.clone(),
                line.map_or(String::new(), |line| line.to_string()),
            ])
        };
        let text = read(&file).map_err(|error| unreadable(error.to_string(), None))?;
        let root: Table = text.parse().map_err(|error: toml::de::Error| {
            let line = error
                .span()
                .map(|span| text[..span.start.min(text.len())].matches('\n').count() + 1);
            unreadable(error.message().to_string(), line)
        })?;
        describe(&root).map_err(|failure| {
            // Any other failure, such as a schema of a later version, is not about one line.
            let Some(field) = failure.arguments.first().filter(|_| failure.code == INVALID).cloned() else {
                return failure;
            };
            let line = line_of_field(&text, &field);
            let place = line.map_or(String::new(), |line| format!(" (line {line})"));
            CodedError::new(INVALID, format!("{}{place}", failure.message)).with_arguments([
                field,
                shown.clone(),
                line.map_or(String::new(), |line| line.to_string()),
            ])
        })
    }

    fn save(&self, project_root: &Path, project: &Project) -> Result<(), CodedError> {
        // Do not overwrite unknown future settings or malformed hand-authored data.
        if fs::symlink_metadata(project_root.join(FILE_NAME)).is_ok() {
            self.load(project_root)?;
        }
        self.replace(project_root, project)
    }

    fn replace(&self, project_root: &Path, project: &Project) -> Result<(), CodedError> {
        if project.schema != CURRENT_SCHEMA {
            return Err(unsupported_schema(i64::from(project.schema)));
        }
        let file = project_root.join(FILE_NAME);
        let unreadable = fs::symlink_metadata(&file).is_ok() && self.load(project_root).is_err();
        // What the user wrote by hand is kept beside the new file; an older copy gives way to it.
        let kept = if unreadable {
            fs::copy(&file, project_root.join(BACKUP_NAME)).map(drop)
        } else {
            Ok(())
        };
        kept.and_then(|()| write(project_root, &file, project))
            .map_err(|failure| {
                let file = file.display().to_string();
                CodedError::new(
                    "project.save.failed",
                    format!("Cannot save project: {file} ({failure})"),
                )
                .with_arguments([file])
            })
    }

    /// A folder is a project when its description file is there; reading it is a separate question.
    fn exists(&self, project_root: &Path) -> bool {
        fs::symlink_metadata(project_root.join(FILE_NAME)).is_ok_and(|metadata| metadata.is_file())
    }
}

/// The text of the description file.
fn read(file: &Path) -> io::Result<String> {
    let metadata = fs::symlink_metadata(file).ok().filter(|metadata| metadata.is_file());
    let Some(metadata) = metadata.filter(|_| is_link_free(file).unwrap_or(false)) else {
        return Err(reason("project.file.unsafeOrMissing"));
    };
    if metadata.len() > MAX_FILE_BYTES {
        return Err(reason("Project file exceeds the 1 MiB limit."));
    }
    fs::read_to_string(file)
}

/// The 1-based line that sets `field` or opens the table of that name, when exactly one line does: a name
/// two sections share, such as `version`, has no line of its own.
fn line_of_field(text: &str, field: &str) -> Option<usize> {
    let names = |line: &str| {
        let line = line.trim();
        if let Some(header) = line.strip_prefix('[') {
            let header = header
                .trim_start_matches('[')
                .split(']')
                .next()
                .unwrap_or_default()
                .trim();
            return header
                .rsplit('.')
                .next()
                .is_some_and(|last| last.trim().trim_matches(['"', '\'']) == field);
        }
        let key = line
            .split('=')
            .next()
            .unwrap_or_default()
            .trim()
            .trim_matches(['"', '\'']);
        line.contains('=') && key == field
    };
    let mut lines = text
        .lines()
        .enumerate()
        .filter(|(_, line)| names(line))
        .map(|(index, _)| index + 1);
    let first = lines.next()?;
    lines.next().is_none().then_some(first)
}

/// The project a parsed description holds.
fn describe(root: &Table) -> Result<Project, CodedError> {
    let schema = integer(root, "schema", -1)?;
    if schema != i64::from(CURRENT_SCHEMA) {
        return Err(unsupported_schema(schema));
    }
    const SECTIONS: [&str; 10] = [
        "schema",
        "project",
        "target",
        "toolchain",
        "sources",
        "resources",
        "build",
        "run",
        "debug",
        "dist",
    ];
    fields(root, &SECTIONS)?;
    let project = table(root, "project", true)?;
    fields(&project, &["name", "version"])?;
    let target = table(root, "target", true)?;
    fields(&target, &["profile", "cpu"])?;
    let toolchain = table(root, "toolchain", true)?;
    fields(&toolchain, &["id", "version"])?;
    let sources = table(root, "sources", true)?;
    fields(&sources, &["entry", "modules", "include", "exclude"])?;
    let resources = table(root, "resources", false)?;
    fields(&resources, &["files"])?;

    let build = table(root, "build", false)?;
    let mut configurations = BTreeMap::new();
    for name in build.keys() {
        if !is_configuration_name(name) {
            return Err(invalid(format!("Invalid build configuration: {name}"), name));
        }
        let configuration = table(&build, name, true)?;
        fields(
            &configuration,
            &["debug-info", "listing", "map", "defines", "extra-args"],
        )?;
        let defines = table(&configuration, "defines", false)?;
        configurations.insert(
            name.clone(),
            BuildConfiguration {
                debug_info: boolean(&configuration, "debug-info", false)?,
                listing: boolean(&configuration, "listing", false)?,
                map: boolean(&configuration, "map", false)?,
                defines: defines
                    .keys()
                    .map(|define| Ok((define.clone(), string(&defines, define, None)?)))
                    .collect::<Result<_, CodedError>>()?,
                extra_args: array(&configuration, "extra-args")?,
            },
        );
    }
    if configurations.is_empty() {
        configurations = default_build_configurations();
    }

    let run = table(root, "run", false)?;
    fields(
        &run,
        &["environment", "isolation", "keep-open", "cycles", "memsize", "args"],
    )?;
    let debug = table(root, "debug", false)?;
    fields(&debug, &["backend"])?;
    let dist = table(root, "dist", false)?;
    fields(&dist, &["launcher", "zip"])?;
    let memsize = integer(&run, "memsize", 16)?;

    Ok(Project {
        schema: CURRENT_SCHEMA,
        info: ProjectInfo::new(
            string(&project, "name", None)?,
            string(&project, "version", Some("0.1.0"))?,
        ),
        target: TargetSelection::new(string(&target, "profile", None)?, string(&target, "cpu", Some("8086"))?),
        toolchain: ToolchainSelection::new(
            string(&toolchain, "id", None)?,
            string(&toolchain, "version", Some(">=3.2"))?,
        ),
        sources: Sources {
            entry: string(&sources, "entry", None)?,
            modules: array(&sources, "modules")?,
            include: array(&sources, "include")?,
            exclude: array(&sources, "exclude")?,
        },
        resources: Resources {
            files: array(&resources, "files")?,
        },
        build: configurations,
        run: RunConfiguration {
            environment: string(&run, "environment", Some("dosbox"))?,
            isolation: string(&run, "isolation", Some("required"))?,
            keep_open: boolean(&run, "keep-open", true)?,
            cycles: string(&run, "cycles", Some("auto"))?,
            memsize: u32::try_from(memsize).map_err(|_| invalid("Expected integer: memsize".into(), "memsize"))?,
            args: array(&run, "args")?,
        },
        debug: DebugConfiguration::new(string(&debug, "backend", Some(DebugConfiguration::EMULATOR))?),
        dist: DistConfiguration {
            launcher: boolean(&dist, "launcher", true)?,
            zip: boolean(&dist, "zip", false)?,
        },
    })
}

fn write(project_root: &Path, file: &Path, project: &Project) -> io::Result<()> {
    if !fs::symlink_metadata(project_root)?.is_dir() || !is_link_free(project_root)? {
        return Err(reason("project.root.unsafe"));
    }
    let content = toml::to_string(&serialize(project)).map_err(|error| reason(error.to_string()))?;
    // Written beside the file and moved over it; the temporary file is removed if anything fails.
    let mut temporary = tempfile::Builder::new()
        .prefix(".idearm-")
        .suffix(".toml.tmp")
        .tempfile_in(project_root)?;
    temporary.write_all(content.as_bytes())?;
    temporary.persist(file).map_err(|failure| failure.error)?;
    Ok(())
}

fn serialize(model: &Project) -> Table {
    let text = |value: &str| Value::String(value.to_string());
    let list = |values: &[String]| Value::Array(values.iter().map(|value| text(value)).collect());
    let section = |entries: Vec<(&str, Value)>| {
        Value::Table(
            entries
                .into_iter()
                .map(|(name, value)| (name.to_string(), value))
                .collect(),
        )
    };

    let mut build = Table::new();
    for (name, configuration) in &model.build {
        let defines = configuration
            .defines
            .iter()
            .map(|(name, value)| (name.clone(), text(value)))
            .collect();
        build.insert(
            name.clone(),
            section(vec![
                ("debug-info", Value::Boolean(configuration.debug_info)),
                ("listing", Value::Boolean(configuration.listing)),
                ("map", Value::Boolean(configuration.map)),
                ("extra-args", list(&configuration.extra_args)),
                ("defines", Value::Table(defines)),
            ]),
        );
    }

    let mut root = Table::new();
    root.insert("schema".into(), Value::Integer(i64::from(model.schema)));
    root.insert(
        "project".into(),
        section(vec![
            ("name", text(&model.info.name)),
            ("version", text(&model.info.version)),
        ]),
    );
    root.insert(
        "target".into(),
        section(vec![
            ("profile", text(&model.target.profile)),
            ("cpu", text(&model.target.cpu)),
        ]),
    );
    root.insert(
        "toolchain".into(),
        section(vec![
            ("id", text(&model.toolchain.id)),
            ("version", text(&model.toolchain.version)),
        ]),
    );
    root.insert(
        "sources".into(),
        section(vec![
            ("entry", text(&model.sources.entry)),
            ("modules", list(&model.sources.modules)),
            ("include", list(&model.sources.include)),
            ("exclude", list(&model.sources.exclude)),
        ]),
    );
    root.insert(
        "resources".into(),
        section(vec![("files", list(&model.resources.files))]),
    );
    root.insert("build".into(), Value::Table(build));
    root.insert(
        "run".into(),
        section(vec![
            ("environment", text(&model.run.environment)),
            ("isolation", text(&model.run.isolation)),
            ("keep-open", Value::Boolean(model.run.keep_open)),
            ("cycles", text(&model.run.cycles)),
            ("memsize", Value::Integer(i64::from(model.run.memsize))),
            ("args", list(&model.run.args)),
        ]),
    );
    root.insert("debug".into(), section(vec![("backend", text(&model.debug.backend))]));
    root.insert(
        "dist".into(),
        section(vec![
            ("launcher", Value::Boolean(model.dist.launcher)),
            ("zip", Value::Boolean(model.dist.zip)),
        ]),
    );
    root
}

fn unsupported_schema(schema: i64) -> CodedError {
    CodedError::new(
        "project.schema.unsupported",
        format!("Unsupported project schema: {schema}"),
    )
    .with_arguments([schema.to_string()])
}

fn invalid(message: String, argument: &str) -> CodedError {
    CodedError::new(INVALID, message).with_arguments([argument])
}

/// A sub-table; a missing optional one reads as empty.
fn table(parent: &Table, name: &str, required: bool) -> Result<Table, CodedError> {
    match parent.get(name) {
        None if !required => Ok(Table::new()),
        Some(Value::Table(table)) => Ok(table.clone()),
        _ => Err(invalid(format!("Expected table: {name}"), name)),
    }
}

fn fields(table: &Table, allowed: &[&str]) -> Result<(), CodedError> {
    match table.keys().find(|field| !allowed.contains(&field.as_str())) {
        Some(field) => Err(invalid(format!("Unknown project field: {field}"), field)),
        None => Ok(()),
    }
}

fn string(table: &Table, name: &str, fallback: Option<&str>) -> Result<String, CodedError> {
    match (table.get(name), fallback) {
        (None, Some(fallback)) => Ok(fallback.to_string()),
        (Some(Value::String(value)), _) => Ok(value.clone()),
        _ => Err(invalid(format!("Expected string: {name}"), name)),
    }
}

fn boolean(table: &Table, name: &str, fallback: bool) -> Result<bool, CodedError> {
    match table.get(name) {
        None => Ok(fallback),
        Some(Value::Boolean(value)) => Ok(*value),
        Some(_) => Err(invalid(format!("Expected boolean: {name}"), name)),
    }
}

fn integer(table: &Table, name: &str, fallback: i64) -> Result<i64, CodedError> {
    match table.get(name) {
        None => Ok(fallback),
        Some(Value::Integer(value)) if i32::try_from(*value).is_ok() => Ok(*value),
        Some(_) => Err(invalid(format!("Expected integer: {name}"), name)),
    }
}

fn array(table: &Table, name: &str) -> Result<Vec<String>, CodedError> {
    let unexpected = || invalid(format!("Expected string array: {name}"), name);
    match table.get(name) {
        None => Ok(Vec::new()),
        Some(Value::Array(values)) => values
            .iter()
            .map(|value| value.as_str().map(str::to_string).ok_or_else(unexpected))
            .collect(),
        Some(_) => Err(unexpected()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    const MINIMAL: &str = r#"
schema = 1
[project]
name = "TEST"
version = "1.0.0"
[target]
profile = "dos-exe-16"
cpu = "8086"
[toolchain]
id = "borland-tasm"
version = ">=3.2"
[sources]
entry = "src/MAIN.ASM"
"#;

    #[test]
    fn loads_a_valid_project() {
        let temp = TempDir::new();
        temp.write("idearm.toml", MINIMAL);

        let project = TomlProjectRepository::new().load(temp.path()).unwrap();
        assert_eq!(project.schema, 1);
        assert_eq!(
            (project.info.name.as_str(), project.info.version.as_str()),
            ("TEST", "1.0.0")
        );
        assert_eq!(
            (project.target.profile.as_str(), project.target.cpu.as_str()),
            ("dos-exe-16", "8086")
        );
        assert_eq!(project.toolchain.id, "borland-tasm");
        assert_eq!(project.sources.entry, "src/MAIN.ASM");
        assert_eq!(project.build, default_build_configurations());
        assert_eq!(project.run, RunConfiguration::default());
        assert_eq!(project.debug.backend, DebugConfiguration::EMULATOR);
    }

    #[test]
    fn round_trips_save_and_load() {
        let temp = TempDir::new();
        let repository = TomlProjectRepository::new();
        temp.write("idearm.toml", MINIMAL);

        let loaded = repository.load(temp.path()).unwrap();
        repository.save(temp.path(), &loaded).unwrap();
        assert_eq!(repository.load(temp.path()).unwrap(), loaded);

        let mut changed = Project::hello("ROUNDTRIP");
        changed.sources.modules = vec!["src/io.asm".into()];
        changed.run.args = vec!["one".into(), "two words".into()];
        let debug = changed.build.get_mut("debug").unwrap();
        debug.defines.insert("LEVEL".into(), "2".into());
        debug.extra_args = vec!["/zi".into()];
        repository.save(temp.path(), &changed).unwrap();
        assert_eq!(repository.load(temp.path()).unwrap(), changed);
        // Only the project file is left behind.
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
    }

    #[test]
    fn the_saved_file_reads_in_the_order_of_the_model() {
        let temp = TempDir::new();
        TomlProjectRepository::new()
            .save(temp.path(), &Project::hello("demo"))
            .unwrap();

        let saved = fs::read_to_string(temp.file("idearm.toml")).unwrap();
        let position = |text: &str| {
            saved
                .find(text)
                .unwrap_or_else(|| panic!("{text} is missing in:\n{saved}"))
        };
        assert!(saved.starts_with("schema = 1\n"), "{saved}");
        assert!(position("[project]") < position("[target]") && position("[target]") < position("[toolchain]"));
        assert!(position("[sources]") < position("[build.debug]") && position("[build.release]") < position("[run]"));
    }

    #[test]
    fn rejects_an_unsupported_schema() {
        let temp = TempDir::new();
        temp.write("idearm.toml", MINIMAL.replace("schema = 1", "schema = 999"));

        let failure = TomlProjectRepository::new().load(temp.path()).unwrap_err();
        assert_eq!(
            (failure.code.as_str(), failure.arguments),
            ("project.schema.unsupported", vec!["999".to_string()])
        );
    }

    #[test]
    fn rejects_unknown_fields() {
        let temp = TempDir::new();
        let repository = TomlProjectRepository::new();
        temp.write(
            "idearm.toml",
            MINIMAL.replace("schema = 1", "schema = 1\nunknown_root_key = \"bad\""),
        );

        let failure = repository.load(temp.path()).unwrap_err();
        assert_eq!(failure.code, "project.toml.invalid");
        let file = temp.file("idearm.toml").display().to_string();
        assert_eq!(failure.arguments, ["unknown_root_key", file.as_str(), "3"]);
        // A file with settings this version does not know is never overwritten.
        assert_eq!(
            repository.save(temp.path(), &Project::hello("demo")).unwrap_err().code,
            "project.toml.invalid"
        );
    }

    #[test]
    fn a_description_that_cannot_be_read_names_the_line() {
        let temp = TempDir::new();
        let repository = TomlProjectRepository::new();
        let file = temp.file("idearm.toml").display().to_string();
        let arguments = |content: String| {
            temp.write("idearm.toml", content);
            let failure = repository.load(temp.path()).unwrap_err();
            assert_eq!(failure.code, "project.toml.invalid");
            assert_eq!(failure.arguments[1], file);
            (failure.arguments[2].clone(), failure.message)
        };

        // A line that is not TOML: `profile = "dos-exe-16"` is the seventh line of the file.
        let (line, message) = arguments(MINIMAL.replace("profile = \"dos-exe-16\"", "profile = \"dos-exe-16"));
        assert_eq!(line, "7");
        assert!(message.contains("line 7"), "{message}");
        // A value of the wrong kind, and a section this version does not know.
        assert_eq!(
            arguments(MINIMAL.replace("entry = \"src/MAIN.ASM\"", "entry = 5")).0,
            "13"
        );
        assert_eq!(arguments(format!("{MINIMAL}[build.\"my build\"]\n")).0, "14");
        // `version` is a field of two sections, so its name alone does not say which line is wrong.
        assert_eq!(arguments(MINIMAL.replace("version = \">=3.2\"", "version = 3")).0, "");
        // A section that is missing is on no line.
        assert_eq!(
            arguments(MINIMAL.replace("[sources]\nentry = \"src/MAIN.ASM\"\n", "")).0,
            ""
        );
    }

    #[test]
    fn a_description_that_cannot_be_read_is_only_written_over_when_asked_to() {
        let temp = TempDir::new();
        let repository = TomlProjectRepository::new();
        temp.write("idearm.toml", "not toml at all [");

        assert_eq!(
            repository.save(temp.path(), &Project::hello("demo")).unwrap_err().code,
            "project.toml.invalid"
        );
        assert_eq!(
            fs::read_to_string(temp.file("idearm.toml")).unwrap(),
            "not toml at all ["
        );

        repository.replace(temp.path(), &Project::hello("demo")).unwrap();
        assert_eq!(repository.load(temp.path()).unwrap(), Project::hello("demo"));
        assert_eq!(
            fs::read_to_string(temp.file("idearm.toml.bak")).unwrap(),
            "not toml at all ["
        );

        // A description that can be read needs no copy, so the one kept before stays as it is.
        repository.replace(temp.path(), &Project::hello("other")).unwrap();
        repository.save(temp.path(), &Project::hello("demo")).unwrap();
        assert_eq!(
            fs::read_to_string(temp.file("idearm.toml.bak")).unwrap(),
            "not toml at all ["
        );
    }

    #[test]
    fn a_folder_is_a_project_once_its_description_exists() {
        let temp = TempDir::new();
        let repository = TomlProjectRepository::new();
        assert!(!repository.exists(temp.path()));
        assert_eq!(repository.load(temp.path()).unwrap_err().code, "project.toml.invalid");

        temp.write("idearm.toml", "not toml at all [");
        assert!(repository.exists(temp.path()), "a broken project is still a project");
        assert_eq!(repository.load(temp.path()).unwrap_err().code, "project.toml.invalid");
    }
}
