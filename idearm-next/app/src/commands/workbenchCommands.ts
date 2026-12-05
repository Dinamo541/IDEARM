// The workbench's commands and their shortcuts (docs/user/workbench-shortcuts.md).
import { api } from "../contract/api";
import { debugActiveOrContinue, restartDebugging, runActive } from "../run/runActions";
import * as actions from "../state/actions";
import { useWorkbench } from "../state/store";
import { toggleTerminalPanel } from "../terminal/sessions";
import type { Command } from "./registry";

const get = useWorkbench.getState;
const set = useWorkbench.setState;

const editorAction = (actionId: string) => () => actions.editorHandle.current?.runAction(actionId);
type LayoutSwitch = "activityBarVisible" | "sideBarVisible" | "bottomVisible" | "debugBarVisible" | "statusBarVisible" | "editorAreaVisible" | "wordWrap" | "minimap";

const toggleLayout = (field: LayoutSwitch) => () =>
  get().setLayout({ [field]: !get().layout[field] });

/**
 * The F11 key steps into during a debug session and toggles full screen outside one, as in the Java product.
 * The command Step Into itself, in the Run menu and the palette, only steps.
 */
const stepIntoOrFullScreen = () => (get().task?.kind === "debug" ? actions.debugStepInto() : actions.toggleFullScreen());

export const commands: Command[] = [
  // File
  { id: "file.newFile", title: "menu.file.newFile", menu: "file", group: 1, keys: ["Ctrl+N"], run: actions.newFile },
  { id: "file.newProject", title: "menu.file.newProject", menu: "file", group: 1, keys: ["Ctrl+Shift+N"], run: () => void actions.showNewProject() },
  { id: "file.openProject", title: "menu.file.openProject", menu: "file", group: 1, keys: ["Ctrl+K Ctrl+O"], run: () => void actions.chooseProject() },
  { id: "file.openFile", title: "menu.file.openFile", menu: "file", group: 1, keys: ["Ctrl+O"], run: () => void actions.chooseFile() },
  { id: "file.openRecent", title: "recent.title", menu: "file", group: 1, keys: ["Ctrl+R"], run: () => void actions.showOpenRecent() },
  { id: "file.save", title: "menu.file.save", menu: "file", group: 2, keys: ["Ctrl+S"], run: () => void actions.saveDocument() },
  { id: "file.saveAs", title: "menu.file.saveAs", menu: "file", group: 2, keys: ["Ctrl+Shift+S"], run: () => void actions.requestSaveAs() },
  { id: "file.saveAll", title: "menu.file.saveAll", menu: "file", group: 2, keys: ["Ctrl+K S"], run: () => void actions.saveAll() },
  { id: "file.reopenWithEncoding", title: "menu.file.reopenWithEncoding", menu: "file", group: 2, run: () => actions.showEncodings("reopen") },
  { id: "file.saveWithEncoding", title: "menu.file.saveWithEncoding", menu: "file", group: 2, run: () => actions.showEncodings("save") },
  { id: "file.close", title: "menu.file.close", menu: "file", group: 3, keys: ["Ctrl+W", "Ctrl+F4"], run: () => actions.requestClose() },
  // The window asks about unsaved changes when it is told to close, whoever tells it.
  { id: "file.exit", title: "menu.file.exit", menu: "file", group: 4, run: () => void api.windowClose() },

  // Edit: the editor owns these keys; the menu and the palette run the same editor actions.
  { id: "edit.undo", title: "editor.command.undo", menu: "edit", group: 1, keys: ["Ctrl+Z"], editorOwned: true, run: editorAction("undo") },
  { id: "edit.redo", title: "editor.command.redo", menu: "edit", group: 1, keys: ["Ctrl+Y", "Ctrl+Shift+Z"], editorOwned: true, run: editorAction("redo") },
  { id: "edit.selectAll", title: "editor.command.selectAll", menu: "edit", group: 2, keys: ["Ctrl+A"], editorOwned: true, run: editorAction("editor.action.selectAll") },
  { id: "edit.find", title: "editor.command.find", menu: "edit", group: 3, keys: ["Ctrl+F"], editorOwned: true, run: editorAction("actions.find") },
  { id: "edit.replace", title: "editor.command.replace", menu: "edit", group: 3, keys: ["Ctrl+H"], editorOwned: true, run: editorAction("editor.action.startFindReplaceAction") },
  { id: "edit.goToLine", title: "editor.command.goToLine", menu: "edit", group: 3, keys: ["Ctrl+G"], editorOwned: true, run: editorAction("editor.action.gotoLine") },
  { id: "edit.goToDefinition", title: "editor.command.goToDefinition", menu: "edit", group: 3, keys: ["F12"], editorOwned: true, run: editorAction("editor.action.revealDefinition") },
  { id: "edit.findReferences", title: "editor.command.findReferences", menu: "edit", group: 3, keys: ["Shift+F12"], editorOwned: true, run: editorAction("editor.action.goToReferences") },
  { id: "edit.comment", title: "editor.command.comment", menu: "edit", group: 4, keys: ["Ctrl+/"], editorOwned: true, run: editorAction("editor.action.commentLine") },
  { id: "edit.wordWrap", title: "editor.command.wrap", menu: "edit", group: 4, keys: ["Alt+Z"], run: toggleLayout("wordWrap") },

  // View
  { id: "view.commandPalette", title: "menu.view.commandPalette", menu: "view", group: 1, keys: ["Ctrl+Shift+P", "F1"], run: () => set({ paletteOpen: true }) },
  { id: "view.explorer", title: "menu.view.explorer", menu: "view", group: 2, keys: ["Ctrl+Shift+E"], run: () => actions.showSideView("explorer") },
  { id: "view.outline", title: "menu.view.outline", menu: "view", group: 2, run: () => actions.showSideView("outline") },
  { id: "view.academic", title: "menu.view.academic", menu: "view", group: 2, keys: ["Shift+F1"], run: actions.showInAcademicCenter },
  { id: "view.problems", title: "menu.view.problems", menu: "view", group: 3, keys: ["Ctrl+Shift+M"], run: () => actions.showBottomTab("problems") },
  { id: "view.output", title: "menu.view.output", menu: "view", group: 3, keys: ["Ctrl+Shift+U"], run: () => actions.showBottomTab("output") },
  { id: "view.console", title: "menu.view.console", menu: "view", group: 3, run: () => actions.showBottomTab("console") },
  { id: "view.terminal", title: "menu.view.terminal", menu: "view", group: 3, keys: ["Ctrl+`", "Ctrl+Ñ"], run: () => toggleTerminalPanel(() => actions.editorHandle.current?.focus()) },
  { id: "view.debugger", title: "menu.view.debugger", menu: "view", group: 3, keys: ["Ctrl+Shift+D"], run: () => { actions.showBottomTab("debug"); get().setLayout({ debugBarVisible: true }); } },
  { id: "view.toggleActivityBar", title: "menu.view.toggleActivityBar", menu: "view", group: 4, run: toggleLayout("activityBarVisible") },
  { id: "view.toggleSideBar", title: "menu.view.toggleSideBar", menu: "view", group: 4, keys: ["Ctrl+B"], run: toggleLayout("sideBarVisible") },
  { id: "view.togglePanel", title: "menu.view.togglePanel", menu: "view", group: 4, keys: ["Ctrl+J"], run: toggleLayout("bottomVisible") },
  { id: "view.toggleDebugBar", title: "menu.view.toggleDebugBar", menu: "view", group: 4, run: toggleLayout("debugBarVisible") },
  { id: "view.toggleStatusBar", title: "menu.view.toggleStatusBar", menu: "view", group: 4, run: toggleLayout("statusBarVisible") },
  { id: "view.toggleEditorArea", title: "menu.view.toggleEditorArea", menu: "view", group: 4, run: toggleLayout("editorAreaVisible") },
  { id: "view.toggleMinimap", title: "menu.view.toggleMinimap", menu: "view", group: 4, run: toggleLayout("minimap") },
  { id: "view.nextEditor", title: "menu.view.nextEditor", menu: "view", group: 5, keys: ["Ctrl+Tab"], run: () => actions.switchDocument(1) },
  { id: "view.previousEditor", title: "menu.view.previousEditor", menu: "view", group: 5, keys: ["Ctrl+Shift+Tab"], run: () => actions.switchDocument(-1) },
  { id: "view.focusEditor", title: "menu.view.focusEditor", menu: "view", group: 5, keys: ["Ctrl+1"], run: () => actions.editorHandle.current?.focus() },
  { id: "view.toggleTheme", title: "action.toggleTheme", menu: "view", group: 6, run: actions.toggleTheme },
  { id: "view.switchLanguage", title: "action.switchLanguage", menu: "view", group: 6, run: actions.switchLanguage },
  { id: "view.fullScreen", title: "menu.view.fullScreen", menu: "view", group: 6, keys: ["Ctrl+Alt+F11"], run: actions.toggleFullScreen },

  // Project
  { id: "project.build", title: "menu.project.build", menu: "project", keys: ["F7", "Ctrl+Shift+B"], run: () => void runActive("build", true) },
  { id: "project.cleanAndBuild", title: "menu.project.cleanAndBuild", menu: "project", keys: ["Shift+F7"], run: () => void actions.cleanAndBuild() },
  { id: "project.clean", title: "menu.project.clean", menu: "project", run: () => void actions.cleanProject() },
  { id: "project.package", title: "menu.project.package", menu: "project", run: () => void actions.packageProject() },
  { id: "project.properties", title: "menu.project.properties", menu: "project", group: 2, run: () => void actions.showProjectProperties() },

  // Run and debug
  { id: "run.run", title: "menu.run.run", menu: "run", group: 1, keys: ["Ctrl+F5"], run: () => void runActive("run") },
  { id: "run.debug", title: "menu.run.debug", menu: "run", group: 1, keys: ["F5"], run: () => void debugActiveOrContinue() },
  { id: "run.stop", title: "menu.run.stop", menu: "run", group: 1, keys: ["Shift+F5"], run: actions.stopTask },
  { id: "run.restart", title: "menu.run.restart", menu: "run", group: 1, keys: ["Ctrl+Shift+F5"], run: () => void restartDebugging() },
  { id: "run.stepOver", title: "menu.run.stepOver", menu: "run", group: 2, keys: ["F10"], run: actions.debugStepOver },
  { id: "run.stepInto", title: "menu.run.stepInto", menu: "run", group: 2, keys: ["F11"], run: () => actions.debugStepInto(), runFromKeys: stepIntoOrFullScreen },
  { id: "run.stepOut", title: "menu.run.stepOut", menu: "run", group: 2, keys: ["Shift+F11"], run: actions.debugStepOut },
  { id: "run.pause", title: "menu.run.pause", menu: "run", group: 2, keys: ["F6"], run: actions.debugPause },
  { id: "run.toggleBreakpoint", title: "menu.run.toggleBreakpoint", menu: "run", group: 3, keys: ["F9"], run: actions.toggleBreakpointAtCursor },
  { id: "run.clearBreakpoints", title: "menu.run.clearBreakpoints", menu: "run", group: 3, run: actions.clearBreakpoints },

  // Help
  { id: "help.doctor", title: "menu.help.doctor", menu: "help", group: 1, run: () => void actions.showToolDoctor() },
  { id: "help.about", title: "menu.help.about", menu: "help", group: 2, run: () => set({ dialog: { kind: "about" } }) },
  { id: "help.sources", title: "menu.help.sources", menu: "help", group: 2, run: actions.showSources },
];

/** The first shortcut of a command, as its menu shows it. */
export const shortcutOf = (id: string) => commands.find((command) => command.id === id)?.keys?.[0];

/** A tooltip that also says how to do the same from the keyboard: `Step Over (F10)`. */
export function withShortcut(text: string, command: string): string {
  const shortcut = shortcutOf(command);
  return shortcut ? `${text} (${shortcut})` : text;
}

export function runCommand(id: string) {
  commands.find((command) => command.id === id)?.run();
}
