import type { PointerEvent } from "react";

interface SplitterProps {
  /** `vertical` is a vertical bar that resizes a width; `horizontal` resizes a height. */
  orientation: "vertical" | "horizontal";
  size: number;
  min: number;
  max: number;
  /** `1` when dragging right or down grows the pane, `-1` when it shrinks it. */
  direction: 1 | -1;
  onResize: (size: number) => void;
}

/** A draggable edge between two panes. The pane's size lives in the store, so it persists. */
export function Splitter({ orientation, size, min, max, direction, onResize }: SplitterProps) {
  const start = (event: PointerEvent<HTMLDivElement>) => {
    const handle = event.currentTarget;
    const origin = orientation === "vertical" ? event.clientX : event.clientY;
    handle.setPointerCapture(event.pointerId);
    const move = (moved: globalThis.PointerEvent) => {
      const delta = (orientation === "vertical" ? moved.clientX : moved.clientY) - origin;
      onResize(Math.min(max, Math.max(min, size + delta * direction)));
    };
    const stop = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", stop);
      handle.removeEventListener("pointercancel", stop);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", stop);
    handle.addEventListener("pointercancel", stop);
  };
  return <div className={`splitter ${orientation}`} role="separator" aria-orientation={orientation} onPointerDown={start} />;
}
