// Keeps the keyboard inside a dialog: focus goes into it when it opens, Tab goes round its controls, and
// focus goes back to where it was when the dialog closes.
import type { KeyboardEvent } from "react";

const FOCUSABLE = 'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])';

function controls(box: HTMLElement): HTMLElement[] {
  return [...box.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((control) => !control.hasAttribute("disabled"));
}

/**
 * Where Tab goes among `count` controls when the one at `index` has the focus (-1: none of them, such as
 * the page behind the dialog). Null when the browser's own step is right; -1 for the dialog itself, which
 * has nothing to focus.
 */
export function tabTarget(count: number, index: number, backwards: boolean): number | null {
  if (count === 0) return -1;
  if (index < 0) return backwards ? count - 1 : 0;
  if (backwards) return index === 0 ? count - 1 : null;
  return index === count - 1 ? 0 : null;
}

/** The dialog's `onKeyDown`: Tab never leaves the box. */
export function keepTabInside(event: KeyboardEvent<HTMLElement>) {
  if (event.key !== "Tab") return;
  const box = event.currentTarget;
  const inside = controls(box);
  const target = tabTarget(inside.length, inside.indexOf(document.activeElement as HTMLElement), event.shiftKey);
  if (target === null) return;
  event.preventDefault();
  (inside[target] ?? box).focus();
}

/**
 * The dialog's `ref`: moves the focus into the box when it appears, unless one of its controls took it
 * (`autoFocus` runs first), and when it moved the focus gives it back as the box goes. It is a function of the module, not a hook,
 * so React calls it once per dialog and the dialogs stay components without hooks.
 */
export function focusInside(box: HTMLElement | null) {
  if (!box) return;
  const before = document.activeElement as HTMLElement | null;
  if (box.contains(before)) return;
  (controls(box)[0] ?? box).focus();
  return () => before?.focus?.();
}
