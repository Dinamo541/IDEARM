// Maps contract diagnostics to Monaco marker data. Kept free of Monaco imports so it runs in plain unit tests.
import type { Diagnostic } from "../contract/generated/Diagnostic";
import type { Severity } from "../contract/generated/Severity";

/** The numeric values of `monaco.MarkerSeverity`. */
export const MARKER_SEVERITY: Record<Severity, number> = {
  info: 2,
  warning: 4,
  error: 8,
  fatal: 8,
};

export interface MarkerData {
  severity: number;
  message: string;
  code: string;
  source: string;
  startLineNumber: number;
  startColumn: number;
  endLineNumber: number;
  endColumn: number;
}

/**
 * Contract positions are 1-based, like Monaco's. A diagnostic without a line goes on the first one; without a
 * column or a length it covers the whole line, whose end the caller supplies.
 */
export function diagnosticToMarker(
  diagnostic: Diagnostic,
  lineCount: number,
  lineEndColumn: (line: number) => number,
): MarkerData {
  const line = Math.min(Math.max(diagnostic.location?.line ?? 1, 1), Math.max(lineCount, 1));
  const column = diagnostic.location?.column ?? null;
  const length = diagnostic.location?.length ?? null;
  const startColumn = column ?? 1;
  const endColumn = column !== null && length !== null ? column + length : lineEndColumn(line);
  return {
    severity: MARKER_SEVERITY[diagnostic.severity],
    message: diagnostic.message,
    code: diagnostic.code,
    source: diagnostic.tool,
    startLineNumber: line,
    startColumn,
    endLineNumber: line,
    endColumn: Math.max(endColumn, startColumn),
  };
}
