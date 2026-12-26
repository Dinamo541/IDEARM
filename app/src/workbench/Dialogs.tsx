import { Check, FileText, FolderOpen, Search, X } from "lucide-react";
import { useState, type KeyboardEvent, type ReactNode } from "react";

import logo from "../assets/logo/idearm-full.svg";
import { api } from "../contract/api";
import type { PackagedProject } from "../contract/generated/PackagedProject";
import { LANGUAGES, useT, type MessageKey } from "../i18n";
import * as actions from "../state/actions";
import { ENCODINGS, recentItemsShown, sameEncoding } from "../state/documents";
import { activeDocument, useWorkbench, type Dialog } from "../state/store";
import { focusInside, keepTabInside } from "./focusTrap";
import { BrokenDescription, FolderSetup, InsideProject, NewProject, ProjectPropertiesDialog } from "./ProjectDialogs";

export const close = () => useWorkbench.setState({ dialog: null });

interface ModalProps {
  title: string;
  wide?: boolean;
  /** What Escape and a click outside do, when that is more than closing the dialog. */
  onDismiss?: () => void;
  children: ReactNode;
}

export function Modal({ title, wide = false, onDismiss = close, children }: ModalProps) {
  return (
    <div className="overlay" onPointerDown={onDismiss} onKeyDown={(event) => event.key === "Escape" && onDismiss()}>
      <div
        ref={focusInside}
        className={wide ? "dialog wide" : "dialog"}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        tabIndex={-1}
        onKeyDown={keepTabInside}
        onPointerDown={(event) => event.stopPropagation()}
      >
        <h2>{title}</h2>
        {children}
      </div>
    </div>
  );
}

/**
 * The languages of the UI, each under its own name, in a small menu over the status bar. The one in use is
 * marked and has the focus, so the arrow keys start from it.
 */
export function LanguageMenu() {
  const t = useT();
  const locale = useWorkbench((state) => state.locale);
  const move = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape") return close();
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    const items = [...event.currentTarget.querySelectorAll("button")];
    items[(items.indexOf(document.activeElement as HTMLButtonElement) + step + items.length) % items.length]?.focus();
  };
  return (
    <div className="overlay clear" onPointerDown={close} onKeyDown={move}>
      <div className="menu-popup language-menu" role="menu" aria-label={t("language.menu.title")} onPointerDown={(event) => event.stopPropagation()}>
        {LANGUAGES.map((language) => (
          <button
            key={language.locale}
            role="menuitemradio"
            aria-checked={language.locale === locale}
            autoFocus={language.locale === locale}
            lang={language.locale}
            onClick={() => actions.setLocale(language.locale)}
          >
            {language.name}
            {language.locale === locale && <Check size={14} />}
          </button>
        ))}
      </div>
    </div>
  );
}

interface PathPromptProps {
  title: MessageKey;
  label: MessageKey;
  /** The label of the confirming button. */
  action: MessageKey;
  onOpen: (path: string) => void;
}

/** Asks for a path as text, where there is no native folder or file picker: the browser mock. */
function PathPrompt({ title, label, action, onOpen }: PathPromptProps) {
  const t = useT();
  const [path, setPath] = useState("");
  return (
    <Modal title={t(title)}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (!path.trim()) return;
          close();
          onOpen(path.trim());
        }}
      >
        <label>
          {t(label)}
          <input autoFocus className="mono" value={path} onChange={(event) => setPath(event.target.value)} />
        </label>
        <div className="dialog-actions">
          <button type="button" className="button" onClick={close}>
            {t("explorer.cancel")}
          </button>
          <button className="button accent" disabled={!path.trim()}>
            {t(action)}
          </button>
        </div>
      </form>
    </Modal>
  );
}

/** The projects and files opened last, most recent first, filtered by name or path. */
function OpenRecent() {
  const t = useT();
  const items = useWorkbench((state) => state.recentItems);
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState<"all" | "project" | "file">("all");
  const shown = recentItemsShown(items, kind, query);
  return (
    <Modal title={t("recent.title")}>
      <label className="search-field">
        <Search size={14} />
        <input autoFocus value={query} placeholder={t("recent.search")} aria-label={t("recent.search")} onChange={(event) => setQuery(event.target.value)} />
      </label>
      <div className="segmented" role="tablist">
        {(["all", "project", "file"] as const).map((each) => (
          <button key={each} role="tab" aria-selected={kind === each} className={kind === each ? "active" : ""} onClick={() => setKind(each)}>
            {t(`recent.filter.${each}`)}
          </button>
        ))}
      </div>
      {shown.length === 0 ? (
        <p className="hint">{t("recent.empty")}</p>
      ) : (
        <ul className="result-list recent-list">
          {shown.map((item) => (
            <li key={`${item.kind}|${item.path}`} className="row-with-action">
              <button
                className="result-row"
                onClick={() => {
                  close();
                  actions.openRecentItem(item);
                }}
              >
                <span className="result-title">
                  {item.kind === "project" ? <FolderOpen size={14} /> : <FileText size={14} />}
                  <span>{item.name}</span>
                  <span className="badge">{t(item.kind === "project" ? "recent.project" : "recent.file")}</span>
                </span>
                <span className="result-summary mono">{item.path}</span>
              </button>
              <button
                className="icon-button"
                title={t("recent.remove", item.name)}
                aria-label={t("recent.remove", item.name)}
                onClick={() => void actions.removeRecentItem(item)}
              >
                <X size={14} />
              </button>
            </li>
          ))}
        </ul>
      )}
      <div className="dialog-actions">
        <button className="button" title={t("recent.clearHelp")} disabled={items.length === 0} onClick={() => void actions.clearRecentItems()}>
          {t("recent.clear")}
        </button>
        <button className="button accent" onClick={close}>
          {t("dialog.close")}
        </button>
      </div>
    </Modal>
  );
}

/**
 * Reopen with Encoding and Save with Encoding in one dialog: the two tabs choose what a click on an encoding
 * does. Reopening reads the file again, so it is not offered while the document has unsaved changes or no file.
 */
function Encodings({ mode: initial }: { mode: "reopen" | "save" }) {
  const t = useT();
  const document = useWorkbench(activeDocument);
  const [mode, setMode] = useState(initial);
  if (!document) return null;
  const blocked = mode === "reopen" ? (document.untitled ? "encoding.reopen.noFile" : document.dirty ? "encoding.reopen.unsaved" : null) : null;
  const choose = (encoding: string) => {
    close();
    void (mode === "reopen" ? actions.reopenWithEncoding(encoding) : actions.saveWithEncoding(encoding));
  };
  return (
    <Modal title={t("encoding.title", document.name)}>
      <div className="segmented" role="tablist">
        {(["reopen", "save"] as const).map((each) => (
          <button key={each} role="tab" aria-selected={mode === each} className={mode === each ? "active" : ""} onClick={() => setMode(each)}>
            {t(each === "reopen" ? "menu.file.reopenWithEncoding" : "menu.file.saveWithEncoding")}
          </button>
        ))}
      </div>
      <p className="hint">{t(blocked ?? (mode === "reopen" ? "encoding.reopen.help" : "encoding.save.help"))}</p>
      <ul className="result-list">
        {ENCODINGS.map((encoding) => (
          <li key={encoding}>
            <button className="result-row" disabled={blocked !== null} onClick={() => choose(encoding)}>
              <span className="result-title">
                <span>{encoding}</span>
                {sameEncoding(encoding, document.encoding) && <span className="badge">{t("encoding.current")}</span>}
              </span>
            </button>
          </li>
        ))}
      </ul>
      <div className="dialog-actions">
        <button className="button" onClick={close}>
          {t("explorer.cancel")}
        </button>
      </div>
    </Modal>
  );
}

function ConfirmClose({ documentKey }: { documentKey: string }) {
  const t = useT();
  const document = useWorkbench((state) => state.documents.find((candidate) => candidate.key === documentKey));
  if (!document) return null;
  const save = async () => {
    close();
    await actions.saveDocument(document);
    const saved = useWorkbench.getState().documents.find((candidate) => candidate.key === documentKey);
    if (saved && !saved.dirty) actions.discardDocument(documentKey);
  };
  return (
    <Modal title={t("editor.saveChanges", document.name)}>
      <div className="dialog-actions">
        <button className="button" onClick={close}>
          {t("explorer.cancel")}
        </button>
        <button
          className="button"
          onClick={() => {
            close();
            actions.discardDocument(documentKey);
          }}
        >
          {t("editor.discard")}
        </button>
        <button autoFocus className="button accent" onClick={() => void save()}>
          {t("menu.file.save")}
        </button>
      </div>
    </Modal>
  );
}

/** Asked when the window is closing with unsaved changes; it names the documents that have them. */
function ConfirmQuit({ then }: Extract<Dialog, { kind: "confirmQuit" }>) {
  const t = useT();
  const documents = useWorkbench((state) => state.documents);
  // Without `then` the window closes; with it the documents are left for something else, such as another project.
  const leave = () => {
    close();
    then?.();
  };
  return (
    <Modal title={t(then ? "dialog.leave.title" : "dialog.quit.title")}>
      <ul className="hint">
        {documents
          .filter((document) => document.dirty)
          .map((document) => (
            <li key={document.key}>{document.name}</li>
          ))}
      </ul>
      <div className="dialog-actions">
        <button className="button" onClick={close}>
          {t("explorer.cancel")}
        </button>
        <button className="button" onClick={then ? leave : () => void api.windowDestroy()}>
          {t("editor.discard")}
        </button>
        <button
          autoFocus
          className="button accent"
          onClick={() => {
            close();
            void actions.saveAllAndQuit(then);
          }}
        >
          {t("menu.file.saveAll")}
        </button>
      </div>
    </Modal>
  );
}

/**
 * Asked before an entry of the explorer is deleted. It says where the entry goes: to the recycle bin, or
 * nowhere when there is none or it would not take the entry.
 */
export function ConfirmDelete({ entry, trash, trashFailed = false }: Extract<Dialog, { kind: "confirmDelete" }>) {
  const t = useT();
  const question: MessageKey = trashFailed
    ? "explorer.delete.trashFailed"
    : !trash
      ? "explorer.delete.permanentQuestion"
      : entry.directory
        ? "explorer.delete.folderTrashQuestion"
        : "explorer.delete.trashQuestion";
  return (
    <Modal title={t(question, entry.name)}>
      <p className="hint">{t(trash ? "explorer.delete.trashDetail" : "explorer.delete.permanentDetail")}</p>
      <div className="dialog-actions">
        <button className="button" onClick={close}>
          {t("explorer.cancel")}
        </button>
        <button
          autoFocus
          className="button accent"
          onClick={() => {
            close();
            void actions.deleteEntry(entry, !trash);
          }}
        >
          {t(trash ? "explorer.delete.moveToTrash" : "explorer.delete.permanently")}
        </button>
      </div>
    </Modal>
  );
}

/** Every tool the build would use, and the way to register a folder of the user's own tools. */
function ToolDoctor({ tools, feedback }: Extract<Dialog, { kind: "toolDoctor" }>) {
  const t = useT();
  const scanning = tools === null;
  return (
    <Modal title={t("dialog.doctor.title")} wide onDismiss={() => void actions.closeToolDoctor()}>
      <p className="hint">{t("dialog.doctor.hint")}</p>
      {scanning ? (
        <p>{t("dialog.doctor.scanning")}</p>
      ) : tools.length === 0 ? (
        <p>{t("dialog.doctor.empty")}</p>
      ) : (
        <div className="tool-list">
          <table className="data-table">
            <thead>
              <tr>
                <th>{t("dialog.doctor.tool")}</th>
                <th>{t("dialog.doctor.version")}</th>
                <th>{t("dialog.doctor.hostKind")}</th>
                <th>{t("dialog.doctor.status")}</th>
                <th>{t("dialog.doctor.path")}</th>
              </tr>
            </thead>
            <tbody>
              {tools.map((tool) => (
                <tr key={tool.role}>
                  <td>{tool.toolId === tool.role ? tool.role : `${tool.role} (${tool.toolId})`}</td>
                  <td>{tool.version === "unknown" ? t("dialog.doctor.unknownVersion") : tool.version}</td>
                  <td>{tool.hostKind}</td>
                  <td className={tool.ready ? "tool-ready" : "tool-unusable"}>
                    {t(tool.ready ? "dialog.doctor.ready" : "dialog.doctor.unusable")}
                  </td>
                  <td className="mono">{tool.path}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {feedback && <p role="status">{feedback}</p>}
      <div className="dialog-actions">
        <button className="button accent" disabled={scanning} onClick={() => void actions.chooseToolsFolder()}>
          {t("dialog.doctor.addFolder")}
        </button>
        <button className="button" disabled={scanning} onClick={() => void actions.rescanTools()}>
          {t("dialog.doctor.rescan")}
        </button>
        <button autoFocus className="button" onClick={() => void actions.closeToolDoctor()}>
          {t("dialog.close")}
        </button>
      </div>
    </Modal>
  );
}

function Packaged({ result }: { result: PackagedProject }) {
  const t = useT();
  return (
    <Modal title={t("package.title")}>
      <p>{t("package.folder", result.directory)}</p>
      <ul className="hint">
        <li>{t("package.program", result.executable)}</li>
        {result.launcher && <li>{t("package.launcher", result.launcher)}</li>}
        <li>{t("package.files", String(result.files))}</li>
      </ul>
      {result.warnings.length > 0 && (
        <>
          <p>{t("package.warnings")}</p>
          <ul className="hint">
            {result.warnings.map((warning) => (
              <li key={warning}>{warning}</li>
            ))}
          </ul>
        </>
      )}
      <div className="dialog-actions">
        <button className="button primary" autoFocus onClick={close}>
          {t("dialog.close")}
        </button>
      </div>
    </Modal>
  );
}

function About() {
  const t = useT();
  const appInfo = useWorkbench((state) => state.appInfo);
  return (
    <Modal title={appInfo?.name ?? "IDEARM"}>
      <div className="about">
        <img src={logo} alt="" width={56} height={56} />
        <div>
          <p>{t("dialog.about.content")}</p>
          {appInfo && <p className="hint">{t("dialog.about.version", appInfo.version)}</p>}
        </div>
      </div>
      <div className="dialog-actions">
        <button className="button" onClick={actions.showSources}>
          {t("dialog.about.sources")}
        </button>
        <button autoFocus className="button accent" onClick={close}>
          {t("dialog.close")}
        </button>
      </div>
    </Modal>
  );
}

export function DialogHost({ dialog }: { dialog: Dialog }) {
  switch (dialog.kind) {
    case "openProject":
      return (
        <PathPrompt
          title="dialog.openProject.title"
          label="dialog.openProject.label"
          action="explorer.open"
          onOpen={(path) => void actions.openProject(path, true)}
        />
      );
    case "openFile":
      return (
        <PathPrompt
          title="dialog.openFile.title"
          label="dialog.openFile.label"
          action="explorer.open"
          onOpen={(path) => void actions.openPath(path)}
        />
      );
    case "openRecent":
      return <OpenRecent />;
    case "saveAs":
      return (
        <PathPrompt
          title="menu.file.saveAs"
          label="dialog.openFile.label"
          action="menu.file.save"
          onOpen={(path) => void actions.saveDocumentAs(dialog.documentKey, path)}
        />
      );
    case "confirmClose":
      return <ConfirmClose documentKey={dialog.documentKey} />;
    case "encoding":
      return <Encodings mode={dialog.mode} />;
    case "confirmQuit":
      return <ConfirmQuit {...dialog} />;
    case "confirmDelete":
      return <ConfirmDelete {...dialog} />;
    case "toolDoctor":
      return <ToolDoctor {...dialog} />;
    case "addToolsFolder":
      return (
        <PathPrompt
          title="dialog.doctor.chooseFolder"
          label="dialog.doctor.folderLabel"
          action="dialog.doctor.addFolder"
          onOpen={(path) => void actions.addToolsFolder(path)}
        />
      );
    case "newProject":
      return <NewProject {...dialog} />;
    case "folderSetup":
      return <FolderSetup {...dialog} />;
    case "projectProperties":
      return <ProjectPropertiesDialog {...dialog} />;
    case "insideProject":
      return <InsideProject {...dialog} />;
    case "brokenDescription":
      return <BrokenDescription {...dialog} />;
    case "packaged":
      return <Packaged result={dialog.result} />;
    case "language":
      return <LanguageMenu />;
    case "about":
      return <About />;
  }
}
