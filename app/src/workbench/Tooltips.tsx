import { useEffect, useLayoutEffect, useRef, useState } from "react";

import { tooltipPlace } from "./chrome";

/** How long the pointer rests on a control before its tooltip shows. */
const DELAY_MS = 450;

/**
 * Draws the tooltips of the whole window. Whatever has a `title` gets it shown here, in the colours of the
 * theme, when the pointer rests on it or the keyboard reaches it. The attribute is put aside meanwhile, so
 * the WebView does not show its own tooltip as well.
 */
export function Tooltips() {
  const [shown, setShown] = useState<{ text: string; anchor: DOMRect } | null>(null);
  const [place, setPlace] = useState<{ left: number; top: number } | null>(null);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let owner: HTMLElement | null = null;
    let timer = 0;
    const hide = () => {
      window.clearTimeout(timer);
      // The title goes back, unless a newer one was written meanwhile.
      if (owner?.dataset.tip !== undefined && !owner.hasAttribute("title")) owner.setAttribute("title", owner.dataset.tip);
      delete owner?.dataset.tip;
      owner = null;
      setShown(null);
    };
    const show = (target: EventTarget | null) => {
      const element = target instanceof Element ? target.closest<HTMLElement>("[title], [data-tip]") : null;
      if (element === owner) return;
      hide();
      const text = element?.getAttribute("title");
      if (!element || !text) return;
      owner = element;
      element.dataset.tip = text;
      element.removeAttribute("title");
      timer = window.setTimeout(() => setShown({ text, anchor: element.getBoundingClientRect() }), DELAY_MS);
    };
    const over = (event: PointerEvent) => show(event.target);
    // Only the keyboard's focus asks for a tooltip: a click already said what the user wanted.
    const focused = (event: FocusEvent) => event.target instanceof Element && event.target.matches(":focus-visible") && show(event.target);
    const listeners: Array<[keyof DocumentEventMap, EventListener]> = [
      ["pointerover", over as EventListener],
      ["focusin", focused as EventListener],
      ["focusout", hide],
      ["pointerdown", hide],
      ["keydown", hide],
      ["wheel", hide],
    ];
    for (const [type, listener] of listeners) document.addEventListener(type, listener, true);
    document.documentElement.addEventListener("pointerleave", hide);
    window.addEventListener("blur", hide);
    return () => {
      hide();
      for (const [type, listener] of listeners) document.removeEventListener(type, listener, true);
      document.documentElement.removeEventListener("pointerleave", hide);
      window.removeEventListener("blur", hide);
    };
  }, []);

  // Its size is known once it is drawn; until it is placed it is drawn out of sight.
  useLayoutEffect(() => {
    const size = box.current?.getBoundingClientRect();
    setPlace(shown && size ? tooltipPlace(shown.anchor, size, { width: window.innerWidth, height: window.innerHeight }) : null);
  }, [shown]);

  if (!shown) return null;
  return (
    <div ref={box} className="tooltip" role="tooltip" style={place ? place : { left: 0, top: 0, visibility: "hidden" }}>
      {shown.text}
    </div>
  );
}
