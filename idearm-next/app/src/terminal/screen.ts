// The screen of one terminal: an xterm.js instance that outlives the panel showing it, so a terminal keeps
// its text while another tab of the bottom panel is in front (ADR-018).
import { FitAddon } from "@xterm/addon-fit";
import { Terminal, type ITheme } from "@xterm/xterm";

/** What a terminal session needs from its screen. Tests replace it with one that has no DOM. */
export interface Screen {
  /** Draws what the shell wrote. */
  write(text: string): void;
  /** Calls the handler with the keys typed and with the answers of the terminal to what the shell asks. */
  onData(handler: (text: string) => void): void;
  /** Calls the handler when the number of cells that fit changes. */
  onResize(handler: (columns: number, rows: number) => void): void;
  size(): { columns: number; rows: number };
  /** Shows the screen inside the host, sized to it, until the returned function is called. */
  mount(host: HTMLElement): () => void;
  focus(): void;
  hasFocus(): boolean;
  dispose(): void;
}

const token = (style: CSSStyleDeclaration, name: string) => style.getPropertyValue(name).trim();

/** The terminal's colors, from the tokens of the theme in use. */
function themeFromTokens(): ITheme {
  const style = getComputedStyle(document.documentElement);
  return {
    background: token(style, "--editor"),
    foreground: token(style, "--fg"),
    cursor: token(style, "--fg"),
    cursorAccent: token(style, "--editor"),
    selectionBackground: token(style, "--selection"),
    selectionInactiveBackground: token(style, "--selection-muted"),
  };
}

export function createXtermScreen(): Screen {
  const element = document.createElement("div");
  element.className = "terminal-screen";
  const terminal = new Terminal({
    fontFamily: token(getComputedStyle(document.documentElement), "--font-code"),
    fontSize: 12.5,
    lineHeight: 1.2,
    cursorBlink: true,
    scrollback: 5000,
    theme: themeFromTokens(),
    // The shell's sixteen colors are chosen for a dark screen; this keeps them readable on the light theme.
    minimumContrastRatio: 4.5,
  });
  const fit = new FitAddon();
  terminal.loadAddon(fit);

  // Ctrl+C copies when text is selected and interrupts otherwise; Ctrl+V pastes. Both are left to the
  // WebView, whose copy and paste events xterm.js handles.
  terminal.attachCustomKeyEventHandler((event) => {
    if (event.type !== "keydown" || !event.ctrlKey || event.altKey || event.shiftKey) return true;
    if (event.code === "KeyV") return false;
    if (event.code !== "KeyC" || !terminal.hasSelection()) return true;
    // Once copied, the selection goes away, so the next Ctrl+C interrupts.
    window.setTimeout(() => terminal.clearSelection(), 0);
    return false;
  });

  // The theme is an attribute of the document; the terminal follows it.
  const themeObserver = new MutationObserver(() => {
    terminal.options.theme = themeFromTokens();
  });
  themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });

  let opened = false;
  const fitToHost = () => {
    // A host that is hidden has no size to fit to.
    if (element.clientWidth > 0 && element.clientHeight > 0) fit.fit();
  };

  return {
    write: (text) => terminal.write(text),
    onData: (handler) => void terminal.onData(handler),
    onResize: (handler) => void terminal.onResize(({ cols, rows }) => handler(cols, rows)),
    size: () => ({ columns: terminal.cols, rows: terminal.rows }),
    mount(host) {
      host.appendChild(element);
      if (!opened) {
        terminal.open(element);
        opened = true;
      }
      fitToHost();
      const sizeObserver = new ResizeObserver(fitToHost);
      sizeObserver.observe(element);
      return () => {
        sizeObserver.disconnect();
        element.remove();
      };
    },
    focus: () => terminal.focus(),
    hasFocus: () => element.contains(document.activeElement),
    dispose() {
      themeObserver.disconnect();
      terminal.dispose();
      element.remove();
    },
  };
}
