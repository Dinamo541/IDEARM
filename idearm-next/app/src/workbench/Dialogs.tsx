import { FileText, FolderOpen, Search } from "lucide-react";
import { useState, type ReactNode } from "react";

import logo from "../assets/logo/idearm-full.svg";
import { useT, type MessageKey } from "../i18n";
import * as actions from "../state/actions";
import { useWorkbench, type Dialog } from "../state/store";

const close = () => useWorkbench.setState({ dialog: null });

function Modal({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="overlay" onPointerDown={close} onKeyDown={(event) => event.key === "Escape" && close()}>
      <div className="dialog" role="dialog" aria-label={title} onPointerDown={(event) => event.stopPropagation()}>
        <h2>{title}</h2>
        {children}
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
  const wanted = query.trim().toLowerCase();
  const shown = items.filter((item) => `${item.name} ${item.path}`.toLowerCase().includes(wanted));
  return (
    <Modal title={t("recent.title")}>
      <label className="search-field">
        <Search size={14} />
        <input autoFocus value={query} placeholder={t("recent.search")} aria-label={t("recent.search")} onChange={(event) => setQuery(event.target.value)} />
      </label>
      {shown.length === 0 ? (
        <p className="hint">{t("recent.empty")}</p>
      ) : (
        <ul className="result-list recent-list">
          {shown.map((item) => (
            <li key={`${item.kind}|${item.path}`}>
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
          onOpen={(path) => void actions.openProject(path)}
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
    case "about":
      return <About />;
  }
}
