// The window's own title bar (ADR-020): logo, menus, the Command Center and the window buttons. The system
// draws no title bar above it; the bar is a drag region, so Windows moves, maximizes and snaps the window
// from it as from a native one. The rules it follows are the pure functions of chrome.ts.
import { Menu, PanelBottom, PanelLeft, PanelRight, Search } from "lucide-react";
import { Fragment, useEffect, useState, type ReactNode } from "react";

import mark16 from "../assets/logo/idearm-16.svg";
import mark24 from "../assets/logo/idearm-24.svg";
import type { Command, MenuId } from "../commands/registry";
import { commands, runCommand } from "../commands/workbenchCommands";
import { api, events } from "../contract/api";
import { useT, type MessageKey } from "../i18n";
import { useWorkbench } from "../state/store";
import { dragRegionProps, maximizeButtonBounds, maximizeButtonShown } from "./chrome";
import { useMediaQuery, useWindowFullScreen, useWindowMaximized } from "./windowState";

const MENUS: Array<[MenuId, MessageKey]> = [
  ["file", "menu.file"],
  ["edit", "menu.edit"],
  ["view", "menu.view"],
  ["project", "menu.project"],
  ["run", "menu.run"],
  ["help", "menu.help"],
];

/** Below this width the six menus fold into one, so a window snapped to a narrow zone keeps its controls. */
const COMPACT_MENU_QUERY = "(max-width: 760px)";

const shortcutOf = (id: string) => commands.find((command) => command.id === id)?.keys?.[0];

function MenuItems({ menu, onRun }: { menu: MenuId; onRun: (command: Command) => void }) {
  const t = useT();
  const items = commands.filter((command) => command.menu === menu);
  return items.map((command, index) => (
    <Fragment key={command.id}>
      {index > 0 && items[index - 1].group !== command.group && <hr />}
      <button role="menuitem" onClick={() => onRun(command)}>
        <span>{t(command.title)}</span>
        <kbd>{command.keys?.[0]}</kbd>
      </button>
    </Fragment>
  ));
}

/**
 * Covers the window under an open menu, as the backdrop of a dialog does: the click that closes the menu
 * reaches nothing else, so one on the maximize button's place does not also resize the window.
 */
export function MenuBackdrop({ onClose }: { onClose: () => void }) {
  return <div className="menu-backdrop" onClick={onClose} onContextMenu={onClose} />;
}

/** The menus; `compact` folds them into a single one that lists every menu under its name. */
export function MenuBar({ compact, onOpenChange }: { compact: boolean; onOpenChange?: (open: boolean) => void }) {
  const t = useT();
  const [open, setOpen] = useState<MenuId | "all" | null>(null);
  const isOpen = open !== null;

  useEffect(() => onOpenChange?.(isOpen), [isOpen, onOpenChange]);

  useEffect(() => {
    if (!open) return;
    const close = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(null);
    };
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, [open]);

  const run = (command: Command) => {
    setOpen(null);
    command.run();
  };

  if (compact) {
    return (
      <nav className="menu-bar">
        {isOpen && <MenuBackdrop onClose={() => setOpen(null)} />}
        <div className="menu">
          <button
            className={`menu-title${open === "all" ? " open" : ""}`}
            title={t("menu.compact")}
            aria-label={t("menu.compact")}
            aria-haspopup="menu"
            aria-expanded={open === "all"}
            onClick={() => setOpen(open === "all" ? null : "all")}
          >
            <Menu size={16} />
          </button>
          {open === "all" && (
            <div className="menu-popup" role="menu">
              {MENUS.map(([menu, title]) => (
                <Fragment key={menu}>
                  <h3>{t(title)}</h3>
                  <MenuItems menu={menu} onRun={run} />
                </Fragment>
              ))}
            </div>
          )}
        </div>
      </nav>
    );
  }

  return (
    <nav className="menu-bar">
      {isOpen && <MenuBackdrop onClose={() => setOpen(null)} />}
      {MENUS.map(([menu, title]) => (
        <div key={menu} className="menu">
          <button
            className={`menu-title${open === menu ? " open" : ""}`}
            aria-haspopup="menu"
            aria-expanded={open === menu}
            onClick={() => setOpen(open === menu ? null : menu)}
            onPointerEnter={() => open && setOpen(menu)}
          >
            {t(title)}
          </button>
          {open === menu && (
            <div className="menu-popup" role="menu">
              <MenuItems menu={menu} onRun={run} />
            </div>
          )}
        </div>
      ))}
    </nav>
  );
}

/** The search box in the middle of the bar. It opens the command palette, as VS Code's Command Center. */
export function CommandCenter({ label }: { label: string }) {
  const t = useT();
  const shortcut = shortcutOf("view.commandPalette");
  const title = t("workbench.commandCenter");
  return (
    <button
      className="command-center"
      title={shortcut ? `${title} (${shortcut})` : title}
      aria-label={title}
      onClick={() => runCommand("view.commandPalette")}
    >
      <Search size={14} />
      <span>{label}</span>
    </button>
  );
}

/** A button of the bar that runs a command; its tooltip names the command and its shortcut. */
function LayoutToggle({ command, active, children }: { command: string; active: boolean; children: ReactNode }) {
  const t = useT();
  const title = t(commands.find((candidate) => candidate.id === command)!.title);
  const shortcut = shortcutOf(command);
  return (
    <button
      className="icon-button"
      title={shortcut ? `${title} (${shortcut})` : title}
      aria-label={title}
      aria-pressed={active}
      onClick={() => runCommand(command)}
    >
      {children}
    </button>
  );
}

export type WindowControlId = "minimize" | "maximize" | "close";

/** What each window button asks of the window. */
export const WINDOW_CONTROLS: Record<WindowControlId, () => Promise<void>> = {
  minimize: () => api.windowMinimize(),
  maximize: () => api.windowToggleMaximize(),
  close: () => api.windowClose(),
};

// The glyphs are drawn here, ten pixels wide with one-pixel strokes, as the caption buttons of Windows.
const GLYPHS: Record<WindowControlId | "restore", ReactNode> = {
  minimize: <path d="M0 5.5h10" />,
  maximize: <path d="M0.5 0.5h9v9h-9z" />,
  restore: <path d="M0.5 2.5h7v7h-7z M2.5 2.5v-2h7v7h-2" />,
  close: <path d="M0.5 0.5l9 9 M9.5 0.5l-9 9" />,
};

const Glyph = ({ id }: { id: keyof typeof GLYPHS }) => (
  <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" strokeWidth="1" aria-hidden="true">
    {GLYPHS[id]}
  </svg>
);

export interface WindowControlsProps {
  maximized: boolean;
  /** The pointer is over the maximize button, as the shell reports it. */
  maximizeHovered?: boolean;
  /** Receives the maximize button, so its place can be told to the shell. */
  maximizeRef?: (button: HTMLButtonElement | null) => void;
}

/** Minimize, maximize or restore, and close. */
export function WindowControls({ maximized, maximizeHovered = false, maximizeRef }: WindowControlsProps) {
  const t = useT();
  const control = (id: WindowControlId, label: MessageKey, glyph: keyof typeof GLYPHS, className = "") => (
    <button
      ref={id === "maximize" ? maximizeRef : undefined}
      className={`window-control ${id}${className}`}
      title={t(label)}
      aria-label={t(label)}
      onClick={() => void WINDOW_CONTROLS[id]()}
    >
      <Glyph id={glyph} />
    </button>
  );
  return (
    <div className="window-controls">
      {control("minimize", "window.minimize", "minimize")}
      {control("maximize", maximized ? "window.restore" : "window.maximize", maximized ? "restore" : "maximize", maximizeHovered ? " hover" : "")}
      {control("close", "window.close", "close")}
    </div>
  );
}

/**
 * Tells the shell where the maximize button is, in physical pixels, each time it may have moved or the
 * scale may have changed: the window was resized or moved (to another monitor, perhaps), the scale of the
 * window or of the page changed, or the button's own box did. On Windows 11 the shell answers the system
 * there, which is what shows the Snap Layouts on hover; the shell also takes the pointer in that rectangle,
 * so it reports the hover and performs the click. `shown` false takes the shell's window away.
 */
function useMaximizeButton(shown: boolean) {
  const [button, setButton] = useState<HTMLButtonElement | null>(null);
  const [hovered, setHovered] = useState(false);

  useEffect(() => {
    if (!button) return;
    const report = () => {
      const { x, y, width, height } = maximizeButtonBounds(button.getBoundingClientRect(), window.devicePixelRatio, shown);
      void api.setMaximizeButtonBounds(x, y, width, height).catch(() => undefined);
    };
    report();
    const observer = new ResizeObserver(report);
    observer.observe(button);
    observer.observe(document.documentElement);
    window.addEventListener("resize", report);
    // A change of devicePixelRatio fires no resize; a resolution query that stops matching tells of it.
    let density: MediaQueryList | null = null;
    const watchDensity = () => {
      density?.removeEventListener("change", densityChanged);
      density = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
      density.addEventListener("change", densityChanged);
    };
    const densityChanged = () => {
      watchDensity();
      report();
    };
    watchDensity();
    const subscriptions = [events.onWindowMoved(report), events.onWindowScaleChanged(report)];
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", report);
      density?.removeEventListener("change", densityChanged);
      subscriptions.forEach((subscription) => void subscription.then((unlisten) => unlisten(), () => undefined));
      void api.setMaximizeButtonBounds(0, 0, 0, 0).catch(() => undefined);
    };
  }, [button, shown]);

  useEffect(() => {
    const subscription = events.onMaximizeButtonHover(setHovered);
    return () => void subscription.then((unlisten) => unlisten(), () => undefined);
  }, []);

  return { setButton, hovered: hovered && shown };
}
/** Left to right: logo, menus, the Command Center in the middle, the layout toggles and the window buttons. */
export function TitleBar() {
  const layout = useWorkbench((state) => state.layout);
  const workspace = useWorkbench((state) => state.project ?? state.folder);
  const appName = useWorkbench((state) => state.appInfo?.name ?? "IDEARM");
  const compact = useMediaQuery(COMPACT_MENU_QUERY);
  const maximized = useWindowMaximized();
  const fullScreen = useWindowFullScreen();
  const paletteOpen = useWorkbench((state) => state.paletteOpen);
  const dialogOpen = useWorkbench((state) => state.dialog !== null);
  const [menuOpen, setMenuOpen] = useState(false);
  const maximize = useMaximizeButton(maximizeButtonShown({ fullScreen, paletteOpen, dialogOpen, menuOpen }));
  const drag = dragRegionProps(navigator.userAgent);

  return (
    <header className="title-bar" {...drag}>
      <div className="title-left" {...drag}>
        {/* Drawn on the pixel grid for each scale: 16 px at 100 % and 200 %, 24 px at 125 % and 150 %. */}
        <img className="brand-mark" src={mark16} srcSet={`${mark16} 1x, ${mark24} 1.5x, ${mark16} 2x`} alt={appName} />
        <MenuBar compact={compact} onOpenChange={setMenuOpen} />
      </div>
      <CommandCenter label={workspace?.name ?? appName} />
      <div className="title-right" {...drag}>
        {!compact && (
          <div className="title-layout">
            <LayoutToggle command="view.toggleSideBar" active={layout.sideBarVisible}>
              <PanelLeft size={16} />
            </LayoutToggle>
            <LayoutToggle command="view.togglePanel" active={layout.bottomVisible}>
              <PanelBottom size={16} />
            </LayoutToggle>
            <LayoutToggle command="view.toggleDebugBar" active={layout.debugBarVisible}>
              <PanelRight size={16} />
            </LayoutToggle>
          </div>
        )}
        {/* A full-screen window has nothing to minimize or maximize: F11 or Ctrl+Alt+F11 leaves it. */}
        {!fullScreen && <WindowControls maximized={maximized} maximizeHovered={maximize.hovered} maximizeRef={maximize.setButton} />}
      </div>
    </header>
  );
}
