import { BookOpen, FileText, FolderOpen, FolderPlus, History, Search } from "lucide-react";
import type { ReactNode } from "react";

import logo from "../assets/logo/idearm-full.svg";
import compactLogo from "../assets/logo/idearm-32.svg";
import { commands, runCommand, withShortcut } from "../commands/workbenchCommands";
import { useT, type MessageKey } from "../i18n";

/** What the editor area shows with nothing open. It scrolls when the window is too short for it. */
export function Welcome() {
  const t = useT();
  const card = (command: string, title: MessageKey, description: MessageKey, icon: ReactNode) => (
    <button className="welcome-card" title={withShortcut(t(description), command)} onClick={() => runCommand(command)}>
      <span className="welcome-icon">{icon}</span>
      <span className="welcome-text">
        <strong>{t(title)}</strong>
        <span>{t(description)}</span>
      </span>
      <kbd>{commands.find((candidate) => candidate.id === command)?.keys?.[0]}</kbd>
    </button>
  );
  return (
    <div className="welcome">
      <div className="welcome-content">
        <img className="welcome-logo" src={logo} alt="" />
        {/* The drawing for 32 to 48 px, which a short window shows instead. */}
        <img className="welcome-logo compact" src={compactLogo} alt="" />
        <h1>IDEARM</h1>
        <p className="welcome-subtitle">{t("welcome.subtitle")}</p>
        <div className="welcome-groups">
          <section>
            <h2>{t("welcome.start")}</h2>
            {card("file.newProject", "welcome.newProject", "welcome.newProject.description", <FolderPlus size={16} />)}
            {card("file.openProject", "welcome.openProject", "welcome.openProject.description", <FolderOpen size={16} />)}
            {card("file.openFile", "welcome.openFile", "welcome.openFile.description", <FileText size={16} />)}
            {card("file.openRecent", "welcome.recent", "welcome.recent.description", <History size={16} />)}
          </section>
          <section>
            <h2>{t("welcome.discover")}</h2>
            {card("view.commandPalette", "welcome.commands", "welcome.commands.description", <Search size={16} />)}
            {card("view.academic", "welcome.dictionary", "welcome.dictionary.description", <BookOpen size={16} />)}
          </section>
        </div>
        <p className="welcome-footer">{t("welcome.footer")}</p>
      </div>
    </div>
  );
}
