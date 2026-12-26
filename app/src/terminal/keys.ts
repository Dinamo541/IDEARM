// Which key presses a focused terminal keeps for its shell instead of the workbench's commands.

/** Workbench shortcuts that stay reachable from a terminal: the side bar and the panel toggles. */
const WORKBENCH_LETTERS = new Set(["B", "J"]);

/**
 * True when the stroke (in the notation of `commands/registry.ts`) belongs to the shell while a terminal has
 * the focus. A shell uses Ctrl with a letter for editing and signals: Ctrl+C interrupts, Ctrl+R searches the
 * history, Ctrl+W deletes a word. Every other binding, such as F5 or Ctrl+`, still runs its command.
 */
export function shellOwnsStroke(stroke: string): boolean {
  const letter = stroke.match(/^Ctrl\+([A-Z])$/)?.[1];
  return letter !== undefined && !WORKBENCH_LETTERS.has(letter);
}

/** True when the key press happens inside a terminal and its shell keeps it. */
export function terminalKeepsKey(target: EventTarget | null, stroke: string): boolean {
  return target instanceof Element && target.closest(".terminal-screen") !== null && shellOwnsStroke(stroke);
}
