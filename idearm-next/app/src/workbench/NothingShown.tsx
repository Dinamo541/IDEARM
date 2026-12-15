import { commands } from "../commands/workbenchCommands";
import { useT } from "../i18n";

const firstKeys = (id: string) => commands.find((command) => command.id === id)?.keys?.[0] ?? "";

/** What the centre shows with the editor area and the bottom panel both hidden: how to bring an area back. */
export function NothingShown() {
  const t = useT();
  return <p className="workbench-hint">{t("workbench.nothingShown", firstKeys("view.toggleSideBar"), firstKeys("view.togglePanel"), t("menu.view"))}</p>;
}
