// What the dialogs that create, set up and change a project offer and send, as pure functions (ADR-023).
// Everything they offer comes from `ProjectOptions`; nothing here names a toolchain or a profile.
import type { DebuggerOption } from "../contract/generated/DebuggerOption";
import type { FolderSetup } from "../contract/generated/FolderSetup";
import type { FolderSurvey } from "../contract/generated/FolderSurvey";
import type { ProjectChoices } from "../contract/generated/ProjectChoices";
import type { ProjectOptions } from "../contract/generated/ProjectOptions";
import type { ProjectProperties } from "../contract/generated/ProjectProperties";
import type { TargetFamily } from "../contract/generated/TargetFamily";
import type { TargetOption } from "../contract/generated/TargetOption";
import type { ToolchainOption } from "../contract/generated/ToolchainOption";
import type { MessageKey } from "../i18n";
import { relativeTo } from "./documents";

/** The starter source a new project or a set-up folder gets, relative to its folder. */
export const STARTER = "src/main.asm";

/** The families in the order the dialogs show them. */
const FAMILIES: TargetFamily[] = ["dos", "native"];

/** What is chosen for a project. A null toolchain or debugger follows from the profile. */
export interface TargetChoice {
  profile: string;
  toolchain: string | null;
  debugger: string | null;
}

const targetOf = (options: ProjectOptions, profile: string) => options.targets.find((target) => target.profile === profile) ?? null;

const installedToolchains = (target: TargetOption | null) => target?.toolchains.filter((toolchain) => toolchain.installed) ?? [];

/** The toolchain a project gets: the chosen one, or the usual one of the profile when none was chosen. */
const toolchainOf = (target: TargetOption | null, id: string | null) =>
  target?.toolchains.find((toolchain) => toolchain.id === (id ?? target.defaultToolchain)) ?? null;

const installedDebuggers = (toolchain: ToolchainOption | null) => toolchain?.debuggers.filter((debug) => debug.installed) ?? [];

function firstDebugger(target: TargetOption | null, toolchain: string | null): string | null {
  const offered = installedDebuggers(toolchainOf(target, toolchain));
  return (offered.find((debug) => debug.id === target?.defaultDebugger) ?? offered[0])?.id ?? null;
}

/** The profile with the toolchain to select at first, `preferred` when it is installed, and its debugger. */
export function chooseProfile(options: ProjectOptions, profile: string, preferred: string | null = null): TargetChoice {
  const target = targetOf(options, profile);
  const installed = installedToolchains(target);
  const wanted = (id: string | null | undefined) => installed.find((toolchain) => toolchain.id === id);
  const toolchain = (wanted(preferred) ?? wanted(target?.defaultToolchain) ?? installed[0])?.id ?? null;
  return { profile, toolchain, debugger: firstDebugger(target, toolchain) };
}

/** The profile to select at first in a family: the default one when it is there, else its first one. */
export function chooseFamily(options: ProjectOptions, family: TargetFamily): TargetChoice {
  const profiles = options.targets.filter((target) => target.family === family);
  const first = profiles.find((target) => target.profile === options.defaultTarget) ?? profiles[0];
  return chooseProfile(options, first?.profile ?? options.defaultTarget);
}

export function chooseToolchain(options: ProjectOptions, choice: TargetChoice, toolchain: string): TargetChoice {
  return { ...choice, toolchain, debugger: firstDebugger(targetOf(options, choice.profile), toolchain) };
}

/** What a dialog selects at first: the proposed profile and toolchain when IDEARM knows them, else the defaults. */
export function initialChoice(options: ProjectOptions, profile: string | null = null, toolchain: string | null = null): TargetChoice {
  const known = profile !== null && targetOf(options, profile) !== null;
  return chooseProfile(options, known ? profile : options.defaultTarget, toolchain);
}

/**
 * A choice made before the tools of this machine were read again: kept while its toolchain is ready, else
 * what the profile now offers.
 */
export function resumedChoice(options: ProjectOptions, choice: TargetChoice): TargetChoice {
  const ready = installedToolchains(targetOf(options, choice.profile)).some((toolchain) => toolchain.id === choice.toolchain);
  return ready ? choice : chooseProfile(options, choice.profile);
}

export interface TargetView {
  /** The families that have a profile. */
  families: TargetFamily[];
  family: TargetFamily | null;
  /** The profiles of the chosen family. */
  profiles: TargetOption[];
  /** Only the toolchains whose tools are on this machine. */
  toolchains: ToolchainOption[];
  /** Whether a toolchain for the profile is ready on this machine; without one the project is not created. */
  ready: boolean;
  /** The debuggers of the chosen toolchain that can be used on this machine. */
  debuggers: DebuggerOption[];
}

export function targetView(options: ProjectOptions, choice: TargetChoice): TargetView {
  const target = targetOf(options, choice.profile);
  const toolchains = installedToolchains(target);
  return {
    families: FAMILIES.filter((family) => options.targets.some((candidate) => candidate.family === family)),
    family: target?.family ?? null,
    profiles: options.targets.filter((candidate) => candidate.family === target?.family),
    toolchains,
    ready: toolchains.length > 0,
    debuggers: installedDebuggers(toolchainOf(target, choice.toolchain)),
  };
}

export function projectChoices(choice: TargetChoice): ProjectChoices {
  return { targetProfile: choice.profile, cpu: null, toolchain: choice.toolchain, debugger: choice.debugger };
}

// ---- Set up this folder ----

export interface FolderSetupForm {
  description: boolean;
  gitignore: boolean;
  starter: boolean;
  /** The main file among the sources of the folder. */
  entry: string | null;
  choice: TargetChoice;
}

export function initialFolderSetup(options: ProjectOptions, survey: FolderSurvey): FolderSetupForm {
  return {
    description: true,
    gitignore: !survey.hasGitignore,
    starter: false,
    entry: survey.mainFile,
    choice: initialChoice(options, survey.targetProfile, survey.toolchain),
  };
}

export interface FolderSetupView {
  offersGitignore: boolean;
  /** A folder that has sources gets no starter. */
  offersStarter: boolean;
  /** The main file the project would have: one of the sources, or the starter; null when there is none yet. */
  mainFile: string | null;
  canConfirm: boolean;
  /** Why the files cannot be created yet. */
  hint: MessageKey | null;
}

export function folderSetupView(options: ProjectOptions, form: FolderSetupForm, survey: FolderSurvey): FolderSetupView {
  const offersStarter = survey.sources.length === 0;
  const { setup } = folderSetupRequest(form, survey);
  const mainFile = offersStarter ? (setup.starter ? STARTER : null) : setup.entry;
  const missing = setup.description && mainFile === null;
  // A description names a toolchain, so it waits for one that is ready; the note under the target says so.
  const ready = !setup.description || targetView(options, form.choice).ready;
  return {
    offersGitignore: !survey.hasGitignore,
    offersStarter,
    mainFile,
    canConfirm: !missing && ready && (setup.description || setup.gitignore || setup.starter),
    hint: missing ? (offersStarter ? "dialog.setup.needsStarter" : "dialog.setup.needsMainFile") : null,
  };
}

/** What `set_up_folder` is asked for: never a file the folder has, nor a starter beside its sources. */
export function folderSetupRequest(form: FolderSetupForm, survey: FolderSurvey): { setup: FolderSetup; choices: ProjectChoices } {
  const hasSources = survey.sources.length > 0;
  return {
    setup: {
      description: form.description,
      gitignore: form.gitignore && !survey.hasGitignore,
      starter: form.starter && !hasSources,
      entry: hasSources && survey.sources.includes(form.entry ?? "") ? form.entry : null,
    },
    choices: projectChoices(form.choice),
  };
}

// ---- Project Properties ----

/** The list with the value the project has, which stays selectable when this machine does not offer it. */
const withCurrent = <T>(offered: T[], current: T | null | undefined, same: (left: T, right: T) => boolean = Object.is): T[] =>
  current == null || offered.some((item) => same(item, current)) ? offered : [...offered, current];

export interface PropertiesView {
  profiles: string[];
  cpus: string[];
  /** The installed toolchains of the profile, and the one the project has. */
  toolchains: string[];
  environments: string[];
  debuggers: DebuggerOption[];
  /** The `.asm` files of the project, and its main file. */
  entries: string[];
}

/** What Project Properties offers; `saved` is the project as it was loaded. */
export function propertiesView(options: ProjectOptions, sources: string[], properties: ProjectProperties, saved: ProjectProperties): PropertiesView {
  const target = targetOf(options, properties.targetProfile);
  const kept = (toolchain: ToolchainOption) => toolchain.installed || toolchain.id === saved.toolchain;
  const toolchain = toolchainOf(target, properties.toolchain);
  const debug = toolchain?.debuggers.find((candidate) => candidate.id === properties.debugger);
  return {
    profiles: withCurrent(options.targets.map((candidate) => candidate.profile), properties.targetProfile),
    cpus: withCurrent(target?.cpus ?? [], properties.cpu || null),
    toolchains: withCurrent(target?.toolchains.filter(kept).map((candidate) => candidate.id) ?? [], properties.toolchain),
    environments: withCurrent(target?.runEnvironments ?? [], properties.runEnvironment || null),
    debuggers: withCurrent(
      installedDebuggers(toolchain),
      properties.debugger ? (debug ?? { id: properties.debugger, name: null, installed: false }) : null,
      (left, right) => left.id === right.id,
    ),
    entries: withCurrent(sources, properties.entry || null),
  };
}

/** The properties as the dialog starts with them: a blank CPU stands for the one of the profile. */
export function initialProperties(options: ProjectOptions, properties: ProjectProperties): ProjectProperties {
  return { ...properties, cpu: properties.cpu || (targetOf(options, properties.targetProfile)?.defaultCpu ?? "") };
}

/** Another profile: what the new one does not offer goes back to its defaults. */
export function withProfile(options: ProjectOptions, properties: ProjectProperties, saved: ProjectProperties, profile: string): ProjectProperties {
  const target = targetOf(options, profile);
  if (!target) return { ...properties, targetProfile: profile };
  const offered = target.toolchains.filter((toolchain) => toolchain.installed || toolchain.id === saved.toolchain);
  const keeps = offered.some((toolchain) => toolchain.id === properties.toolchain);
  const toolchain = keeps ? properties.toolchain : (chooseProfile(options, profile).toolchain ?? target.defaultToolchain);
  const moved = { ...properties, targetProfile: profile, cpu: target.defaultCpu, toolchain };
  const environment = target.runEnvironments.includes(properties.runEnvironment) ? properties.runEnvironment : (target.runEnvironments[0] ?? "");
  return { ...withToolchain(options, moved, toolchain), runEnvironment: environment };
}

/** Another toolchain: a debugger it does not have gives way to the usual one. */
export function withToolchain(options: ProjectOptions, properties: ProjectProperties, toolchain: string): ProjectProperties {
  const target = targetOf(options, properties.targetProfile);
  const offered = installedDebuggers(toolchainOf(target, toolchain));
  const keeps = offered.some((debug) => debug.id === properties.debugger);
  return { ...properties, toolchain, debugger: keeps ? properties.debugger : (firstDebugger(target, toolchain) ?? properties.debugger) };
}

/** An include folder as `idearm.toml` names it: relative to the project when it lies inside it. */
export function includeFolder(root: string, folder: string): string {
  const typed = folder.trim().replace(/\\/g, "/").replace(/\/+$/, "");
  return relativeTo(root, folder.trim().replace(/[\\/]+$/, "")) ?? typed;
}

/** The include folders with one more, unless it is blank or already there. */
export function addInclude(root: string, include: string[], folder: string): string[] {
  const added = includeFolder(root, folder);
  return added === "" || include.includes(added) ? include : [...include, added];
}
