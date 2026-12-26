/**
 * The line that shows the ghost breakpoint: the one under the pointer while it is over the breakpoint margin,
 * unless that line already has a breakpoint, enabled or disabled, whose own mark is shown instead. A click on
 * the margin sets a breakpoint on any line of the document, so every other line gets the ghost.
 *
 * `pointerLine` is the 1-based line of the margin under the pointer, or null when the pointer is elsewhere.
 */
export function ghostBreakpointLine(
  pointerLine: number | null,
  lineCount: number,
  breakpoints: readonly number[],
  disabledBreakpoints: readonly number[],
): number | null {
  if (pointerLine === null || pointerLine < 1 || pointerLine > lineCount) return null;
  if (breakpoints.includes(pointerLine) || disabledBreakpoints.includes(pointerLine)) return null;
  return pointerLine;
}
