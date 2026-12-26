//! Multi-module build planning for x86 Assembly targets without inspecting the file system.

use super::{AssembleRequest, BuildPlan, LinkRequest, compatibility, file_name_rules};
use crate::CodedError;
use crate::files::file_names;
use crate::model::Project;
use crate::port::ToolchainProvider;

/// Plans a build that searches only the include folders the project declares.
pub fn plan(project: &Project, configuration: &str, provider: &dyn ToolchainProvider) -> Result<BuildPlan, CodedError> {
    plan_with_includes(project, configuration, provider, &[], &[])
}

/// Plans a build whose INCLUDE graph has already been resolved against the file system.
///
/// `dependencies` are project-relative files the sources INCLUDE; they are staged
/// but never assembled. `search_path` lists the project-relative folders the
/// assembler must search, most specific first, with the project root spelled
/// `"."`. An empty list keeps the declared include folders, which is what callers
/// that do not resolve includes still expect.
pub fn plan_with_includes(
    project: &Project,
    configuration: &str,
    provider: &dyn ToolchainProvider,
    dependencies: &[String],
    search_path: &[String],
) -> Result<BuildPlan, CodedError> {
    if project.schema != 1 {
        return Err(fail(
            "project.schema.unsupported",
            format!("Unsupported project schema: {}", project.schema),
            [project.schema.to_string()],
        ));
    }
    if project.info.name.trim().is_empty() || project.info.version.trim().is_empty() {
        return Err(CodedError::new(
            "project.info.invalid",
            "Project name and version must not be blank.",
        ));
    }
    if !["debug", "release"].contains(&configuration) {
        return Err(fail(
            "build.configuration.unsupported",
            format!("Supported build configurations are debug and release: {configuration}"),
            [configuration.to_string()],
        ));
    }
    let Some(flags) = project.build.get(configuration) else {
        return Err(fail(
            "build.configuration.missing",
            format!("Missing build configuration: {configuration}"),
            [configuration.to_string()],
        ));
    };
    if project.toolchain.id != provider.id() {
        return Err(CodedError::new(
            "toolchain.provider.mismatch",
            "Selected toolchain does not match the supplied provider.",
        ));
    }
    let target = compatibility::resolve(&project.target, provider)?;
    let sources = &project.sources;
    if !flags.defines.is_empty() {
        return Err(CodedError::new(
            "build.defines.unsupported",
            "Build defines are not supported in this version.",
        ));
    }
    if !flags.extra_args.is_empty() {
        return Err(CodedError::new(
            "build.extra-args.unsupported",
            "Advanced tool arguments are not supported in this version.",
        ));
    }

    // DOS tools only see 8.3 names; native 32/64-bit tools accept any name.
    let dos_names = target.is_dos();
    let mut all_sources = vec![sources.entry.clone()];
    all_sources.extend(sources.modules.iter().cloned());
    // Included files share the staged tree with the sources, so they must not collide with one another either.
    let mut staged_inputs = all_sources.clone();
    staged_inputs.extend(dependencies.iter().cloned());
    file_name_rules::validate_distinct_paths(&staged_inputs, dos_names)?;
    for source in &all_sources {
        if file_names::extension(file_names::last_segment(source)) != "asm" {
            return Err(fail(
                "source.extension.unsupported",
                format!("Source file must have an .asm extension: {source}"),
                [source.clone()],
            ));
        }
    }
    if !sources.include.is_empty() {
        file_name_rules::validate_distinct_paths(&sources.include, dos_names)?;
    }
    // Search folders nest by design (src and src/mac are both legitimate), so each one is checked on its own
    // rather than as a set of distinct paths.
    for folder in search_path {
        if folder != "." {
            file_name_rules::validate_relative_path(folder, dos_names)?;
        }
    }
    let include_dirs = if search_path.is_empty() {
        sources.include.clone()
    } else {
        search_path.to_vec()
    };

    // Generated names keep the source's spelling, with lower-case folders and extensions (file_names).
    // DOS upper-cases them inside the emulator; runners publish them exactly as spelled here.
    let entry_stem = file_names::stem(file_names::last_segment(&sources.entry));
    let mut steps = Vec::new();
    let mut object_files = Vec::new();
    let mut outputs = Vec::new();
    let mut listings = Vec::new();

    for source in &all_sources {
        let stem = file_names::stem(file_names::last_segment(source));
        let object = format!("obj/{stem}.{}", target.object_extension());
        let listing = flags.listing.then(|| format!("lst/{stem}.lst"));
        steps.push(provider.assembler().assemble(&AssembleRequest {
            source: source.clone(),
            object_file: object.clone(),
            listing_file: listing.clone(),
            debug_info: flags.debug_info,
            cpu: target.cpu_baseline.clone(),
            include_dirs: include_dirs.clone(),
            target: target.clone(),
        }));
        object_files.push(object.clone());
        outputs.push(object);
        if let Some(listing) = listing {
            outputs.push(listing.clone());
            listings.push((source.clone(), listing));
        }
    }

    let extension = target.executable_extension();
    let executable = if extension.is_empty() {
        format!("bin/{entry_stem}")
    } else {
        format!("bin/{entry_stem}.{extension}")
    };
    let map = flags.map.then(|| format!("map/{entry_stem}.map"));
    steps.push(provider.linker().link(&LinkRequest {
        object_files,
        executable: executable.clone(),
        map_file: map.clone(),
        debug_info: flags.debug_info,
        target: target.clone(),
    }));
    outputs.push(executable.clone());
    outputs.extend(map);
    file_name_rules::validate_distinct_paths(&outputs, dos_names)?;

    Ok(BuildPlan {
        project: project.clone(),
        configuration: configuration.to_string(),
        target,
        steps,
        executable,
        outputs,
        listings,
        dependencies: dependencies.to_vec(),
    })
}

fn fail<const N: usize>(code: &str, message: String, arguments: [String; N]) -> CodedError {
    CodedError::new(code, message).with_arguments(arguments)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::model::{BuildConfiguration, DebugConfiguration, Sources};
    use crate::testing::FakeToolchain;

    fn listing_and_map(debug_info: bool) -> BuildConfiguration {
        BuildConfiguration {
            debug_info,
            listing: true,
            map: true,
            ..BuildConfiguration::release()
        }
    }

    fn sample_project() -> Project {
        Project {
            info: crate::model::ProjectInfo::new("HELLO", "0.1.0"),
            build: BTreeMap::from([
                ("release".to_string(), listing_and_map(false)),
                ("debug".to_string(), listing_and_map(true)),
            ]),
            debug: DebugConfiguration::new("external"),
            ..Project::hello("HELLO")
        }
    }

    fn with_sources(entry: &str, modules: &[&str]) -> Project {
        Project {
            sources: Sources {
                entry: entry.into(),
                modules: modules.iter().map(|module| module.to_string()).collect(),
                include: vec![],
                exclude: vec![],
            },
            ..sample_project()
        }
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn plans_release_build_successfully() {
        let plan = plan(&sample_project(), "release", &FakeToolchain::borland()).unwrap();
        assert_eq!(plan.configuration, "release");
        assert_eq!(plan.executable, "bin/main.exe");
        assert_eq!(plan.steps.len(), 2);
        for output in ["obj/main.obj", "bin/main.exe", "lst/main.lst", "map/main.map"] {
            assert!(plan.outputs.iter().any(|path| path == output), "{output}");
        }
    }

    #[test]
    fn generated_names_keep_the_source_spelling_with_lower_case_extensions() {
        let legacy = with_sources("src/Game.ASM", &["src/IO.ASM"]);
        let plan = plan(&legacy, "release", &FakeToolchain::borland()).unwrap();
        // An existing upper-case source still builds; nothing the IDE writes has an upper-case extension.
        assert_eq!(plan.executable, "bin/Game.exe");
        assert_eq!(
            plan.outputs,
            strings(&[
                "obj/Game.obj",
                "lst/Game.lst",
                "obj/IO.obj",
                "lst/IO.lst",
                "bin/Game.exe",
                "map/Game.map"
            ])
        );
    }

    #[test]
    fn records_which_listing_belongs_to_each_source() {
        let plan = plan(&sample_project(), "debug", &FakeToolchain::borland()).unwrap();
        assert_eq!(
            plan.listings,
            vec![("src/main.asm".to_string(), "lst/main.lst".to_string())]
        );
    }

    #[test]
    fn plans_debug_build_successfully() {
        let plan = plan(&sample_project(), "debug", &FakeToolchain::borland()).unwrap();
        assert_eq!(plan.configuration, "debug");
        assert_eq!(plan.steps.len(), 2);
    }

    #[test]
    fn rejects_non_asm_entry() {
        let failure = plan(&with_sources("src/MAIN.C", &[]), "release", &FakeToolchain::borland()).unwrap_err();
        assert_eq!(failure.code, "source.extension.unsupported");
    }

    /// ADR-025: an adapter formats whatever it is given, so a plan never asks a linker to link nothing.
    #[test]
    fn a_project_without_an_entry_source_is_refused_and_any_other_plan_links_an_object() {
        let failure = plan(&with_sources("", &[]), "release", &FakeToolchain::borland()).unwrap_err();
        assert_eq!(failure.code, "path.relative.required");

        let alone = plan(&with_sources("src/main.asm", &[]), "release", &FakeToolchain::borland()).unwrap();
        assert!(
            alone.outputs.iter().any(|output| output == "obj/main.obj"),
            "{:?}",
            alone.outputs
        );
    }

    #[test]
    fn rejects_unknown_configuration() {
        let failure = plan(&sample_project(), "staging", &FakeToolchain::borland()).unwrap_err();
        assert_eq!(failure.code, "build.configuration.unsupported");
    }

    #[test]
    fn plans_multi_module_build_successfully() {
        let project = with_sources("src/main.asm", &["src/extras.asm", "src/utils.asm"]);
        let plan = plan(&project, "release", &FakeToolchain::borland()).unwrap();
        assert_eq!(plan.steps.len(), 4, "three assemble steps and one link step");
        assert_eq!(plan.steps[0].arguments[0], "src/main.asm");
        assert_eq!(plan.steps[1].arguments[0], "src/extras.asm");
        assert_eq!(plan.steps[2].arguments[0], "src/utils.asm");
        assert_eq!(
            plan.steps[3].arguments,
            strings(&["obj/main.obj", "obj/extras.obj", "obj/utils.obj"])
        );
        for output in [
            "obj/main.obj",
            "obj/extras.obj",
            "obj/utils.obj",
            "bin/main.exe",
            "map/main.map",
        ] {
            assert!(plan.outputs.iter().any(|path| path == output), "{output}");
        }
    }

    #[test]
    fn rejects_non_asm_module() {
        let project = with_sources("src/MAIN.ASM", &["src/EXTRAS.INC"]);
        assert!(plan(&project, "release", &FakeToolchain::borland()).is_err());
    }

    #[test]
    fn rejects_colliding_module_output_stems() {
        // Two sources with the same stem would write the same object file.
        let project = with_sources("src/MAIN.ASM", &["lib/MAIN.ASM"]);
        let failure = plan(&project, "release", &FakeToolchain::borland()).unwrap_err();
        assert_eq!(failure.code, "path.collision");
    }

    #[test]
    fn the_resolved_search_path_reaches_every_assemble_step() {
        let provider = FakeToolchain::borland();
        let plan = plan_with_includes(
            &sample_project(),
            "release",
            &provider,
            &strings(&["src/manzana.inc"]),
            &strings(&["src", "sprite"]),
        )
        .unwrap();
        assert_eq!(provider.searched(), vec![strings(&["src", "sprite"])]);
        assert_eq!(plan.dependencies, strings(&["src/manzana.inc"]));
    }

    #[test]
    fn the_declared_include_folders_still_apply_when_nothing_was_resolved() {
        let mut project = sample_project();
        project.sources.include = strings(&["inc"]);
        let provider = FakeToolchain::borland();
        let plan = plan(&project, "release", &provider).unwrap();
        assert_eq!(provider.searched(), vec![strings(&["inc"])]);
        assert!(plan.dependencies.is_empty());
    }

    /// src and src/mac are both legitimate search folders, so nesting must not read as a path collision.
    #[test]
    fn nested_search_folders_are_accepted() {
        let search = strings(&["src", "src/mac", "."]);
        assert!(plan_with_includes(&sample_project(), "release", &FakeToolchain::borland(), &[], &search).is_ok());
    }

    #[test]
    fn rejects_a_search_folder_dos_tools_cannot_name() {
        let search = strings(&["sprites-grandes"]);
        let failure =
            plan_with_includes(&sample_project(), "release", &FakeToolchain::borland(), &[], &search).unwrap_err();
        assert_eq!(failure.code, "path.dos.invalid");
    }

    #[test]
    fn rejects_an_included_file_that_only_differs_from_a_source_in_case() {
        let failure = plan_with_includes(
            &sample_project(),
            "release",
            &FakeToolchain::borland(),
            &strings(&["SRC/MAIN.ASM"]),
            &strings(&["src"]),
        )
        .unwrap_err();
        assert_eq!(failure.code, "path.collision");
    }
}
