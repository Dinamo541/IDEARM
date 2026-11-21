import { useState, type ReactNode } from "react";

import logo from "../assets/idearm.svg";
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

/**
 * Asks for a path as text. The native folder and file pickers need the Tauri dialog plugin, which the shell
 * does not register yet.
 */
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
        <button autoFocus className="button accent" onClick={close}>
          {t("dialog.close")}
        </button>
      </div>
    </Modal>
  );
}

export function DialogHost({ dialog }: { dialog: Dialog }) {
  const projectRoot = useWorkbench((state) => state.project?.root ?? null);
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
      // A relative path is read from the open project; an absolute one stands alone.
      return (
        <PathPrompt
          title="dialog.openFile.title"
          label="dialog.openFile.label"
          action="explorer.open"
          onOpen={(path) => void actions.openFile(actions.isAbsolutePath(path) ? null : projectRoot, path)}
        />
      );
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
