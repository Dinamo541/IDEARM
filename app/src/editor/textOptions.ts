// How the editor writes and draws white space. Kept apart from Monaco so a test can read it.
import { isAssemblyPath } from "./asmLanguage";

/** What every document starts from. Monaco still reads a file that is not Assembly to follow the indentation it has. */
export const TEXT_OPTIONS = {
  tabSize: 4,
  insertSpaces: true,
  detectIndentation: true,
  // Inside the selection a tab is drawn as an arrow and a space as a dot.
  renderWhitespace: "selection",
} as const;

/**
 * The indentation of one document, or null to keep `TEXT_OPTIONS`. In an Assembly source the Tab key writes
 * a tab character, whatever the file has: columns of mnemonics and operands are tab stops (owner's decision
 * of 2026-12-05).
 */
export function indentationFor(path: string): { insertSpaces: boolean; tabSize: number } | null {
  return isAssemblyPath(path) ? { insertSpaces: false, tabSize: TEXT_OPTIONS.tabSize } : null;
}
