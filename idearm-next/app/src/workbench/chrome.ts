// The pure rules of the title bar and of the layout, kept apart from the components so they can be tested.
import type { Layout, SideView } from "../state/store";

export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface PhysicalBounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

/**
 * Where a tooltip of this size goes for the control at `anchor`: under it and centred on it, or over it when
 * there is no room below, and always inside the window with a small margin.
 */
export function tooltipPlace(
  anchor: { left: number; top: number; width: number; height: number },
  size: { width: number; height: number },
  viewport: { width: number; height: number },
): { left: number; top: number } {
  const [gap, margin] = [6, 4];
  const centred = anchor.left + anchor.width / 2 - size.width / 2;
  const left = Math.max(margin, Math.min(centred, viewport.width - size.width - margin));
  const below = anchor.top + anchor.height + gap;
  const top = below + size.height + margin <= viewport.height ? below : Math.max(margin, anchor.top - gap - size.height);
  return { left: Math.round(left), top: Math.round(top) };
}

const NOWHERE: PhysicalBounds = { x: 0, y: 0, width: 0, height: 0 };

/**
 * The rectangle of the maximize button in physical pixels, which is what the shell places its native child
 * window by. Both edges are rounded, not the size, so the rectangle never drifts off the button at 125 % or
 * 150 %. While the button is covered or not shown the answer has no area, which takes the child away.
 */
export function maximizeButtonBounds(box: Box, scale: number, shown: boolean): PhysicalBounds {
  if (!shown) return NOWHERE;
  const edge = (value: number) => Math.round(value * scale);
  return {
    x: edge(box.left),
    y: edge(box.top),
    width: edge(box.left + box.width) - edge(box.left),
    height: edge(box.top + box.height) - edge(box.top),
  };
}

/**
 * Whether the native child may sit over the maximize button. It is above everything the page draws, so it
 * leaves while a dialog, the palette or a menu of any part of the window is open, and in full screen, where
 * there is nothing to maximize.
 */
export function maximizeButtonShown(state: { fullScreen: boolean; paletteOpen: boolean; dialogOpen: boolean; menuOpen: boolean }): boolean {
  return !state.fullScreen && !state.paletteOpen && !state.dialogOpen && !state.menuOpen;
}

/** Where a right click keeps the menu of the system: text boxes, the editor and the terminal, which use it to copy and paste. */
const NATIVE_MENU = "input, textarea, [contenteditable='true'], .monaco-editor, .xterm";

/**
 * Whether a right click there shows the WebView's own menu. Anywhere else it would offer Back, Reload and
 * Inspect over the app, so only the app's own menus open.
 */
export function keepsNativeMenu(target: { closest(selector: string): unknown } | null): boolean {
  return target !== null && target.closest(NATIVE_MENU) !== null;
}

/** Where Esc belongs to what has the keyboard: a text box cancels its edit and a terminal sends it to the shell. */
const ESCAPE_OWNERS = "input, textarea, select, [contenteditable='true'], .xterm";

/**
 * Whether an Esc pressed there may leave full screen, as far as can be told before the key travels: not
 * while a dialog, the palette or a menu is open, which it closes, and not in a text box or a terminal. The
 * editor is no exception to ask for here: it says by itself when it used the key.
 */
export function escapeIsFree(target: { closest(selector: string): unknown } | null, covered: boolean): boolean {
  return !covered && (target === null || target.closest(".monaco-editor") !== null || target.closest(ESCAPE_OWNERS) === null);
}

/**
 * True when the key press belongs to the Academic Center: inside it `Ctrl+K` goes to its search box, as in
 * the Java product, instead of starting a chord of the workbench.
 */
export function centerKeepsKey(target: { closest(selector: string): unknown } | null, stroke: string): boolean {
  return stroke === "Ctrl+K" && target !== null && target.closest(".academic-center") !== null;
}

/**
 * One way of dragging the window per system. On Windows the bar is a CSS drag region that WebView2 hands to
 * the system; elsewhere Tauri's `data-tauri-drag-region` moves the window. Both together could maximize
 * twice on one double click.
 */
export function dragRegionProps(userAgent: string): { "data-tauri-drag-region"?: true } {
  return /Windows/i.test(userAgent) ? {} : { "data-tauri-drag-region": true };
}

/** The view a click on an activity icon toggles: the one of its group that is showing, or its own. */
export function activityTarget(shows: readonly SideView[], current: SideView, own: SideView): SideView {
  return shows.includes(current) ? current : own;
}

// ---- Fitting the panes into the window ----

/** What the editor keeps whatever the panes ask for. */
export const EDITOR_MIN_WIDTH = 240;
export const EDITOR_MIN_HEIGHT = 120;
export const SIDE_BAR_MIN = 170;
export const DEBUG_BAR_MIN = 240;
export const BOTTOM_MIN = 100;

const TITLE_BAR = 35;
const STATUS_BAR = 32;
/** The activity bar with its border. */
const ACTIVITY_BAR = 43;
/** `--size-edge` of tokens.css: the space between the cards and the edge of the window or the status bar. */
export const EDGE = 6;
/** The two side edges and the borders of the side and editor cards. */
const FRAME_WIDTH = 2 * EDGE + 4;
const SASH = 4;
/** The borders of a card. */
const CARD = 2;

export interface FittedLayout {
  /** Null when the pane is hidden or does not fit. */
  sideBarWidth: number | null;
  debugBarWidth: number | null;
  bottomHeight: number | null;
}

/**
 * The sizes the panes really get in a window. A pane shrinks down to its minimum to leave the editor its
 * own; when even that is not enough it is left out, the side bar before the debug side bar. Nothing is
 * written back to the layout, so the panes return when the window grows.
 */
export function fitLayout(layout: Pick<Layout, "activityBarVisible" | "statusBarVisible" | "sideBarVisible" | "sideBarWidth" | "debugBarVisible" | "debugBarWidth" | "bottomVisible" | "bottomHeight">, viewport: { width: number; height: number }): FittedLayout {
  const width = viewport.width - FRAME_WIDTH - (layout.activityBarVisible ? ACTIVITY_BAR : 0) - EDITOR_MIN_WIDTH;
  let side = layout.sideBarVisible ? layout.sideBarWidth : null;
  let debug = layout.debugBarVisible ? layout.debugBarWidth : null;
  const debugFrame = SASH + CARD;
  // Both do not fit even at their minimums: the side bar goes first.
  if (side !== null && debug !== null && SIDE_BAR_MIN + DEBUG_BAR_MIN + debugFrame > width) side = null;
  if (debug !== null) {
    debug = Math.min(debug, width - debugFrame - (side === null ? 0 : SIDE_BAR_MIN));
    if (debug < DEBUG_BAR_MIN) debug = null;
  }
  if (side !== null) {
    side = Math.min(side, width - (debug === null ? 0 : debug + debugFrame));
    if (side < SIDE_BAR_MIN) side = null;
  }

  const height = viewport.height - TITLE_BAR - (layout.statusBarVisible ? STATUS_BAR : 0) - EDITOR_MIN_HEIGHT - SASH - CARD - EDGE;
  let bottom = layout.bottomVisible ? Math.min(layout.bottomHeight, height) : null;
  if (bottom !== null && bottom < BOTTOM_MIN) bottom = null;

  return { sideBarWidth: side, debugBarWidth: debug, bottomHeight: bottom };
}

/**
 * The widths to keep when the edge of the side bar is dragged to `wanted`. The debug side bar comes first
 * when the two are fitted, so in a window that cannot hold both it gives the room back here, down to its
 * minimum: otherwise the edge of a squeezed side bar could not be dragged wider.
 */
export function dragSideBar(layout: Pick<Layout, "activityBarVisible" | "debugBarVisible" | "debugBarWidth">, viewportWidth: number, wanted: number): Pick<Layout, "sideBarWidth" | "debugBarWidth"> {
  if (!layout.debugBarVisible) return { sideBarWidth: wanted, debugBarWidth: layout.debugBarWidth };
  const room = viewportWidth - FRAME_WIDTH - (layout.activityBarVisible ? ACTIVITY_BAR : 0) - EDITOR_MIN_WIDTH - SASH - CARD;
  const side = Math.max(SIDE_BAR_MIN, Math.min(wanted, room - DEBUG_BAR_MIN));
  return { sideBarWidth: side, debugBarWidth: Math.max(DEBUG_BAR_MIN, Math.min(layout.debugBarWidth, room - side)) };
}

/**
 * Folding or unfolding the Outline section. Folding it while "Show Outline" is what brought the side bar up
 * returns the view to the Explorer, so the next "Show Outline" is a change again and unfolds it.
 */
export function toggleOutlineSection(open: boolean, view: SideView): { open: boolean; sideView: SideView } {
  return { open: !open, sideView: open && view === "outline" ? "explorer" : view };
}
