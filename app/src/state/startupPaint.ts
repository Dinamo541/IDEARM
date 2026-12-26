// When the page reached the screen. The script's own moments ("shown", "ready") say when the page had
// something to draw; the paint entries of the browser say when the frame was on the screen.
import { api } from "../contract/api";

/**
 * Tells the shell, once, when the first frame and the first text were on the screen. The skeleton of
 * index.html has no text, so the first text is the workbench's. A webview without paint entries says nothing.
 */
export function reportPresented(): void {
  if (typeof PerformanceObserver !== "function" || !PerformanceObserver.supportedEntryTypes?.includes("paint")) return;
  const seen: Record<string, number> = {};
  const observer = new PerformanceObserver((list) => {
    for (const entry of list.getEntries()) seen[entry.name] = entry.startTime;
    const firstText = seen["first-contentful-paint"];
    if (firstText === undefined) return;
    observer.disconnect();
    void api.startupPresented(seen["first-paint"] ?? firstText, firstText).catch(() => undefined);
  });
  observer.observe({ type: "paint", buffered: true });
}
