// What the workbench needs to know about its window: whether it is maximized, whether it has the focus,
// and whether it is narrower than a width.
import { useEffect, useState } from "react";

import { api, events } from "../contract/api";

/** Follows the window as it is maximized and restored, from the bar, the keyboard or a snap. */
export function useWindowMaximized(): boolean {
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    const read = () => void api.windowIsMaximized().then(setMaximized, () => undefined);
    read();
    const subscription = events.onWindowResized(read);
    return () => void subscription.then((unlisten) => unlisten(), () => undefined);
  }, []);
  return maximized;
}

/** Follows the window in and out of full screen. */
export function useWindowFullScreen(): boolean {
  const [fullScreen, setFullScreen] = useState(false);
  useEffect(() => {
    const read = () => void api.windowIsFullScreen().then(setFullScreen, () => undefined);
    read();
    const subscription = events.onWindowResized(read);
    return () => void subscription.then((unlisten) => unlisten(), () => undefined);
  }, []);
  return fullScreen;
}

/** The size of the page, which is the inside of the window. */
export function useViewportSize(): { width: number; height: number } {
  const [size, setSize] = useState(() => ({ width: window.innerWidth, height: window.innerHeight }));
  useEffect(() => {
    const update = () => setSize({ width: window.innerWidth, height: window.innerHeight });
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, []);
  return size;
}

/** False while another window has the focus. */
export function useWindowFocused(): boolean {
  const [focused, setFocused] = useState(true);
  useEffect(() => {
    const subscription = events.onWindowFocusChanged(setFocused);
    return () => void subscription.then((unlisten) => unlisten(), () => undefined);
  }, []);
  return focused;
}

export function useMediaQuery(query: string): boolean {
  const [matches, setMatches] = useState(() => window.matchMedia(query).matches);
  useEffect(() => {
    const list = window.matchMedia(query);
    const update = () => setMatches(list.matches);
    update();
    list.addEventListener("change", update);
    return () => list.removeEventListener("change", update);
  }, [query]);
  return matches;
}
