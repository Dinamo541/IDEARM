// The report of when the page reached the screen, against a browser whose paint entries the test hands out.
import { afterEach, describe, expect, it, vi } from "vitest";

const presented: Array<[number, number]> = [];
vi.mock("../contract/api", () => ({
  api: {
    startupPresented: (firstFrameMs: number, firstTextMs: number) => {
      presented.push([firstFrameMs, firstTextMs]);
      return Promise.resolve();
    },
  },
}));

const { reportPresented } = await import("./startupPaint");

type Entry = { name: string; startTime: number };
let deliver: (entries: Entry[]) => void = () => undefined;
let disconnected = 0;

function browserWith(supported: string[]) {
  class Observer {
    static supportedEntryTypes = supported;
    constructor(callback: (list: { getEntries: () => Entry[] }) => void) {
      deliver = (entries) => callback({ getEntries: () => entries });
    }
    observe() {}
    disconnect() {
      disconnected += 1;
    }
  }
  vi.stubGlobal("PerformanceObserver", Observer);
}

afterEach(() => {
  vi.unstubAllGlobals();
  presented.length = 0;
  disconnected = 0;
});

describe("the report of the first frame on screen", () => {
  it("waits for the first text and is sent once, with the first frame before it", () => {
    browserWith(["paint"]);
    reportPresented();
    deliver([{ name: "first-paint", startTime: 310.4 }]);
    expect(presented).toEqual([]);
    deliver([{ name: "first-contentful-paint", startTime: 1420.6 }]);
    expect(presented).toEqual([[310.4, 1420.6]]);
    expect(disconnected).toBe(1);
  });

  it("takes the first text as the first frame where the webview reports only that one", () => {
    browserWith(["paint"]);
    reportPresented();
    deliver([{ name: "first-contentful-paint", startTime: 800 }]);
    expect(presented).toEqual([[800, 800]]);
  });

  it("says nothing in a webview without paint entries", () => {
    browserWith(["resource"]);
    reportPresented();
    vi.stubGlobal("PerformanceObserver", undefined);
    reportPresented();
    expect(presented).toEqual([]);
  });
});
