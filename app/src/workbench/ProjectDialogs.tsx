// The dialogs that create a project, set up a folder and change a project (ADR-023). What they offer and
// send is worked out in state/projectSetup.ts; here it is only laid out.
import { X } from "lucide-react";
import { useEffect, useId, useState, type FormEvent, type ReactNode } from "react";

import type { DebuggerOption } from "../contract/generated/DebuggerOption";
import type { ProjectOptions } from "../contract/generated/ProjectOptions";
import { useT, type Locale, type MessageKey } from "../i18n";
import { named } from "../run/runState";
import * as actions from "../state/actions";
import {
  addInclude,
  chooseFamily,
  chooseProfile,
  chooseToolchain,
  folderSetupView,
  initialChoice,
  initialFolderSetup,
  initialProperties,
  propertiesView,
  STARTER,
  targetView,
  withProfile,
  withToolchain,
  type TargetChoice,
} from "../state/projectSetup";
import { useWorkbench, type Dialog } from "../state/store";
import { close, Modal } from "./Dialogs";
import { Select } from "./Select";

/** Where the description that could not be read is kept when Properties writes a valid one over it. */
const BACKUP = "idearm.toml.bak";

const profileName = (locale: Locale, id: string) => named(locale, "run.profile", id);
const toolchainName = (locale: Locale, id: string) => named(locale, "run.toolchain", id);
const debuggerName = (locale: Locale, debug: DebuggerOption) => debug.name ?? named(locale, "project.debugger", debug.id);

interface ChoiceProps {
  label: MessageKey;
  value: string;
  /** Each option as its value and the text it shows. */
  options: Array<[value: string, text: string]>;
  /** The text of an option without a value, shown first, for a choice the user still has to make. */
  placeholder?: string;
  onChange: (value: string) => void;
}

function Choice({ label, value, options, placeholder, onChange }: ChoiceProps) {
  const t = useT();
  const id = useId();
  return (
    <div className="form-group">
      <span id={id} className="form-legend">
        {t(label)}
      </span>
      <Select value={value} options={placeholder === undefined ? options : [["", placeholder], ...options]} onChange={onChange} labelledBy={id} />
    </div>
  );
}

interface TargetFieldsProps {
  options: ProjectOptions;
  choice: TargetChoice;
  onChange: (choice: TargetChoice) => void;
  /** Opens the Tool Doctor in a way that returns to this dialog as it is. */
  onDoctor: () => void;
  /** More fields of the same grid. */
  children?: ReactNode;
}

/**
 * The target in two steps, one of the families and then a profile of it, with the toolchains this machine
 * has for it and their debuggers.
 */
function TargetFields({ options, choice, onChange, onDoctor, children }: TargetFieldsProps) {
  const t = useT();
  const locale = useWorkbench((state) => state.locale);
  const view = targetView(options, choice);
  return (
    <>
      <div className="form-group" role="radiogroup" aria-label={t("project.target")}>
        <span className="form-legend">{t("project.target")}</span>
        {view.families.map((family) => (
          <label key={family} className="check-row">
            <input type="radio" name="target-family" checked={family === view.family} onChange={() => onChange(chooseFamily(options, family))} />
            {t(`project.family.${family}`)}
          </label>
        ))}
      </div>
      <div className="form-fields">
        {view.profiles.length > 1 && (
          <Choice
            label="project.profile"
            value={choice.profile}
            options={view.profiles.map((target) => [target.profile, profileName(locale, target.profile)])}
            onChange={(profile) => onChange(chooseProfile(options, profile))}
          />
        )}
        {view.toolchains.length > 0 && (
          <Choice
            label="project.toolchain"
            value={choice.toolchain ?? ""}
            options={view.toolchains.map((toolchain) => [toolchain.id, toolchainName(locale, toolchain.id)])}
            onChange={(toolchain) => onChange(chooseToolchain(options, choice, toolchain))}
          />
        )}
        {view.debuggers.length > 0 && (
          <Choice
            label="project.debugger"
            value={choice.debugger ?? ""}
            options={view.debuggers.map((debug) => [debug.id, debuggerName(locale, debug)])}
            onChange={(debug) => onChange({ ...choice, debugger: debug })}
          />
        )}
        {children}
      </div>
      {/* Always offered: a toolchain that is not listed is registered there, also when another one is ready. */}
      <p className="form-note">
        <span className="hint">{t(view.ready ? "project.toolchain.more" : "project.toolchain.none")}</span>
        <button type="button" className="button" onClick={onDoctor}>
          {t("project.toolchain.doctor")}
        </button>
      </p>
    </>
  );
}

const Failure = ({ error }: { error?: string }) => (error ? <p className="form-error" role="alert">{error}</p> : null);

/** The reason of the last failure leaves as soon as the user changes what the dialog holds. */
function useClearedError(...edited: unknown[]) {
  useEffect(() => actions.clearDialogError(), edited);
}

/** Runs a submit that waits for the backend, with the form held meanwhile. */
function useSubmit(run: () => Promise<void>): [busy: boolean, submit: (event: FormEvent) => void] {
  const [busy, setBusy] = useState(false);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (busy) return;
    setBusy(true);
    void run().finally(() => setBusy(false));
  };
  return [busy, submit];
}

export function NewProject({ options, error, draft }: Extract<Dialog, { kind: "newProject" }>) {
  const t = useT();
  const [name, setName] = useState(draft?.name ?? "");
  const [parent, setParent] = useState(draft?.parent ?? "");
  const [choice, setChoice] = useState(() => draft?.choice ?? initialChoice(options));
  useClearedError(name, parent, choice);
  const doctor = () => void actions.showToolDoctor({ kind: "newProject", options, draft: { name, parent, choice } });
  const [busy, submit] = useSubmit(() => actions.createProject(parent, name, choice));
  const browse = async () => {
    const folder = await actions.browseFolder("dialog.newProject.parent.choose");
    if (folder) setParent(folder);
  };
  return (
    <Modal title={t("dialog.newProject.title")}>
      <form className="form" onSubmit={submit}>
        {/* Only the fields scroll: the error and the buttons stay under them, in view. */}
        <div className="form-body">
        <label>
          {t("dialog.newProject.name")}
          <input autoFocus spellCheck={false} value={name} onChange={(event) => setName(event.target.value)} />
        </label>
        <label>
          {t("dialog.newProject.parent")}
          <span className="form-inline">
            <input className="mono" spellCheck={false} value={parent} onChange={(event) => setParent(event.target.value)} />
            <button type="button" className="button" onClick={() => void browse()}>
              {t("dialog.newProject.browse")}
            </button>
          </span>
          <span className="hint">{t("dialog.newProject.parent.hint")}</span>
        </label>
        <TargetFields options={options} choice={choice} onChange={setChoice} onDoctor={doctor} />
        </div>
        <Failure error={error} />
        <div className="dialog-actions">
          <button type="button" className="button" onClick={close}>
            {t("explorer.cancel")}
          </button>
          <button className="button accent" disabled={busy || !name.trim() || !parent.trim() || !targetView(options, choice).ready}>
            {t("dialog.newProject.create")}
          </button>
        </div>
      </form>
    </Modal>
  );
}

interface FileCheckProps {
  file: string;
  detail: MessageKey;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

/** A file the set-up may create: its check box, its name and what it is for. */
function FileCheck({ file, detail, checked, onChange }: FileCheckProps) {
  const t = useT();
  return (
    <label className="check-row">
      <input type="checkbox" checked={checked} onChange={(event) => onChange(event.target.checked)} />
      <span>
        <span className="mono">{file}</span>
        <span className="hint"> {t(detail)}</span>
      </span>
    </label>
  );
}

/** Asked when a folder without `idearm.toml` is opened: which files to create in it, if any. */
export function FolderSetup({ folder, survey, options, error, draft }: Extract<Dialog, { kind: "folderSetup" }>) {
  const t = useT();
  const [form, setForm] = useState(() => draft ?? initialFolderSetup(options, survey));
  useClearedError(form);
  const doctor = () => void actions.showToolDoctor({ kind: "folderSetup", folder, survey, options, draft: form });
  const [busy, submit] = useSubmit(() => actions.setUpFolder(form));
  const view = folderSetupView(options, form, survey);
  const notNow = () => void actions.openFolderAsIs();
  return (
    <Modal title={t("dialog.setup.title")} onDismiss={notNow}>
      <form className="form" onSubmit={submit}>
        {/* Only the fields scroll: the error and the buttons stay under them, in view. */}
        <div className="form-body">
        <p>{t("dialog.setup.intro")}</p>
        <p className="hint mono">{folder}</p>
        <div className="form-group">
          <FileCheck file="idearm.toml" detail="dialog.setup.description.detail" checked={form.description} onChange={(description) => setForm({ ...form, description })} />
          {view.offersGitignore && (
            <FileCheck file=".gitignore" detail="dialog.setup.gitignore.detail" checked={form.gitignore} onChange={(gitignore) => setForm({ ...form, gitignore })} />
          )}
          {view.offersStarter && (
            <FileCheck file={STARTER} detail="dialog.setup.starter.detail" checked={form.starter} onChange={(starter) => setForm({ ...form, starter })} />
          )}
        </div>
        {!form.description && <p className="form-warning">{t("dialog.setup.description.warning")}</p>}
        <fieldset className="form-section" disabled={!form.description}>
          <TargetFields options={options} choice={form.choice} onChange={(choice) => setForm({ ...form, choice })} onDoctor={doctor}>
            {view.offersStarter ? (
              <label>
                {t("dialog.setup.mainFile")}
                <input className="mono" readOnly value={view.mainFile ?? ""} placeholder={t("dialog.setup.mainFile.none")} />
              </label>
            ) : (
              <Choice
                label="dialog.setup.mainFile"
                value={form.entry ?? ""}
                options={survey.sources.map((source) => [source, source])}
                placeholder={form.entry === null ? t("dialog.setup.mainFile.choose") : undefined}
                onChange={(entry) => setForm({ ...form, entry: entry || null })}
              />
            )}
          </TargetFields>
        </fieldset>
        {view.hint && <p className="hint">{t(view.hint)}</p>}
        </div>
        <Failure error={error} />
        <div className="dialog-actions">
          <button type="button" className="button" onClick={notNow}>
            {t("dialog.setup.notNow")}
          </button>
          <button autoFocus className="button accent" disabled={busy || !view.canConfirm}>
            {t("dialog.setup.create")}
          </button>
        </div>
      </form>
    </Modal>
  );
}

export function ProjectPropertiesDialog({ root, options, sources, loaded, error }: Extract<Dialog, { kind: "projectProperties" }>) {
  const t = useT();
  const locale = useWorkbench((state) => state.locale);
  const [properties, setProperties] = useState(() => initialProperties(options, loaded.properties));
  const [folder, setFolder] = useState("");
  useClearedError(properties);
  const [busy, submit] = useSubmit(() => actions.saveProjectProperties(properties));
  const view = propertiesView(options, sources, properties, loaded.properties);
  const change = (changed: Partial<typeof properties>) => setProperties({ ...properties, ...changed });
  const offered = (id: string) => options.targets.some((target) => target.toolchains.some((toolchain) => toolchain.id === id && toolchain.installed));
  const include = (added: string) => {
    change({ include: addInclude(root, properties.include, added) });
    setFolder("");
  };
  const browse = async () => {
    const picked = await actions.browseFolder("dialog.properties.include.choose");
    if (picked) include(picked);
  };
  return (
    <Modal title={t("dialog.properties.title")}>
      <form className="form" onSubmit={submit}>
        {/* Only the fields scroll: the error and the buttons stay under them, in view. */}
        <div className="form-body">
        {loaded.recovered && <p className="form-warning">{t("dialog.properties.recovered", BACKUP)}</p>}
        <div className="form-fields">
          <Choice
            label="project.profile"
            value={properties.targetProfile}
            options={view.profiles.map((profile) => [profile, profileName(locale, profile)])}
            onChange={(profile) => setProperties(withProfile(options, properties, loaded.properties, profile))}
          />
          <Choice label="dialog.properties.cpu" value={properties.cpu} options={view.cpus.map((cpu) => [cpu, cpu])} onChange={(cpu) => change({ cpu })} />
          <Choice
            label="project.toolchain"
            value={properties.toolchain}
            options={view.toolchains.map((id) => [id, offered(id) ? toolchainName(locale, id) : t("project.notInstalled", toolchainName(locale, id))])}
            onChange={(toolchain) => setProperties(withToolchain(options, properties, toolchain))}
          />
          <Choice
            label="dialog.properties.environment"
            value={properties.runEnvironment}
            options={view.environments.map((environment) => [environment, named(locale, "project.environment", environment)])}
            onChange={(runEnvironment) => change({ runEnvironment })}
          />
          <Choice
            label="project.debugger"
            value={properties.debugger}
            options={view.debuggers.map((debug) => [debug.id, debug.installed ? debuggerName(locale, debug) : t("project.notInstalled", debuggerName(locale, debug))])}
            onChange={(debug) => change({ debugger: debug })}
          />
          <Choice label="dialog.setup.mainFile" value={properties.entry} options={view.entries.map((entry) => [entry, entry])} onChange={(entry) => change({ entry })} />
        </div>
        <div className="form-group">
          <span className="form-legend">{t("dialog.properties.include")}</span>
          {properties.include.length === 0 && <span className="hint">{t("dialog.properties.include.empty")}</span>}
          <ul className="include-list">
            {properties.include.map((included) => (
              <li key={included}>
                <span className="mono">{included}</span>
                <button
                  type="button"
                  className="icon-button"
                  title={t("dialog.properties.include.remove", included)}
                  aria-label={t("dialog.properties.include.remove", included)}
                  onClick={() => change({ include: properties.include.filter((kept) => kept !== included) })}
                >
                  <X size={14} />
                </button>
              </li>
            ))}
          </ul>
          <span className="form-inline">
            <input
              className="mono"
              spellCheck={false}
              value={folder}
              placeholder={t("dialog.properties.include.placeholder")}
              aria-label={t("dialog.properties.include.placeholder")}
              onChange={(event) => setFolder(event.target.value)}
              onKeyDown={(event) => {
                if (event.key !== "Enter") return;
                // Enter adds the folder; it does not save the dialog.
                event.preventDefault();
                include(folder);
              }}
            />
            <button type="button" className="button" disabled={!folder.trim()} onClick={() => include(folder)}>
              {t("dialog.properties.include.add")}
            </button>
            <button type="button" className="button" onClick={() => void browse()}>
              {t("dialog.newProject.browse")}
            </button>
          </span>
        </div>
        </div>
        <Failure error={error} />
        <div className="dialog-actions">
          <button type="button" className="button" onClick={close}>
            {t("explorer.cancel")}
          </button>
          <button className="button accent" disabled={busy}>
            {t("menu.file.save")}
          </button>
        </div>
      </form>
    </Modal>
  );
}

/** Asked when the folder chosen to open has no `idearm.toml` and lies inside a project: Enter opens the project. */
export function InsideProject({ folder, project }: Extract<Dialog, { kind: "insideProject" }>) {
  const t = useT();
  return (
    <Modal title={t("dialog.inside.title")}>
      <p>{t("dialog.inside.text")}</p>
      <p className="hint mono">{folder}</p>
      <p className="hint">{t("dialog.inside.project")}</p>
      <p className="hint mono">{project}</p>
      <div className="dialog-actions">
        <button className="button" onClick={close}>
          {t("explorer.cancel")}
        </button>
        <button className="button" onClick={() => void actions.openChosenFolder()}>
          {t("dialog.inside.openFolder")}
        </button>
        <button autoFocus className="button accent" onClick={() => void actions.openEnclosingProject()}>
          {t("dialog.inside.openProject")}
        </button>
      </div>
    </Modal>
  );
}

/** Shown for an `idearm.toml` that cannot be read: what is wrong, where, and what can be done about it. */
export function BrokenDescription({ root, reason, file, line, recoverable }: Extract<Dialog, { kind: "brokenDescription" }>) {
  const t = useT();
  return (
    <Modal title={t("dialog.broken.title")}>
      <p>{line === null ? t("dialog.broken.somewhere") : t("dialog.broken.atLine", line)}</p>
      <p className="hint mono">{file}</p>
      {/* What the reader of the file said, which comes in English whatever the language of the UI. */}
      <p className="hint">{t("dialog.broken.detail", reason)}</p>
      <p className="hint">{t(recoverable ? "dialog.broken.recoverable" : "dialog.broken.hint")}</p>
      <div className="dialog-actions">
        <button className="button" onClick={close}>
          {t("dialog.close")}
        </button>
        {recoverable && (
          <button className="button" onClick={() => void actions.showProjectProperties(root)}>
            {t("dialog.broken.properties")}
          </button>
        )}
        <button autoFocus className="button accent" onClick={actions.openBrokenDescription}>
          {t("dialog.broken.open")}
        </button>
      </div>
    </Modal>
  );
}
