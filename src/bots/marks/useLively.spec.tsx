import type { Channel } from "@tauri-apps/api/core";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { moves } from "../../shared/motion/testing";
import type { News, Row } from "../backend";
import { Bots } from "../Bots";

const SECOND = 1000;

const row = (id: string, name: string, more: Partial<Row> = {}): Row => ({
  id,
  name,
  mark: 0,
  says: "",
  asks: false,
  unread: false,
  atWork: false,
  awaits: false,
  workers: [],
  expanded: false,
  ...more,
});
const HAKO = row("a", "Hako");
const REVIEW = row("b", "レビュー", { mark: 1 });
const NIGHT = row("c", "夜の作業", { mark: 11 });

let news: Channel<News>;
// What macOS says of Reduce Motion, and the page is told when it changes.
let isReduced: boolean;
const onReduced = new Set<() => void>();
let isHidden: boolean;
let blinks: number;

beforeEach(async () => {
  vi.useFakeTimers();
  moves();
  isReduced = false;
  isHidden = false;
  blinks = 0;
  const blinked = new MutationObserver((all) => {
    for (const { target } of all) {
      if ((target as SVGElement).style?.transform === "scaleY(0.5)") blinks++;
    }
  });
  blinked.observe(document.body, { subtree: true, attributeFilter: ["style"] });
  vi.stubGlobal("matchMedia", (query: string) => {
    expect(query).toBe("(prefers-reduced-motion: reduce)");
    return {
      get matches() {
        return isReduced;
      },
      addEventListener: (_: string, listener: () => void) => onReduced.add(listener),
      removeEventListener: (_: string, listener: () => void) => onReduced.delete(listener),
    };
  });
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
  vi.spyOn(document, "hidden", "get").mockImplementation(() => isHidden);
  Object.defineProperty(document, "fonts", {
    value: { ready: Promise.resolve() },
    configurable: true,
  });
  Element.prototype.scrollIntoView = () => {};
  Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
  Range.prototype.getBoundingClientRect = () => new DOMRect();
  // Each box moves for a second and a half.
  Element.prototype.getAnimations = () => {
    const finished = new Promise((resolve) => setTimeout(resolve, 1.5 * SECOND));
    return [{ finished } as unknown as Animation];
  };
  mockIPC((command, args) => {
    if (command === "follow_bots") {
      news = (args as { news: Channel<News> }).news;
      const rows = [HAKO, REVIEW, NIGHT];
      return { rows, open: "a", drafts: {}, choosings: {}, returned: {} };
    }
    if (command === "setup_of_bot") return { task: "", schedules: [], notes: [] };
  });
  return () => {
    blinked.disconnect();
    vi.useRealTimers();
  };
});

const passes = (seconds: number) => act(() => vi.advanceTimersByTimeAsync(seconds * SECOND));
const inList = () => screen.getByRole("list", { name: "Bot" });
/** The kinds of the marks in the whole window that move as a whole. */
const moving = () =>
  [...document.querySelectorAll<SVGElement>("[data-play]")].map(({ dataset }) => dataset.kind);
/** How many eyes look elsewhere, or are not wide open. */
const looking = () => document.querySelectorAll(LOOKING).length;
const LOOKING = '.look[style*="--"], .blink[style*="scale"]';

async function start() {
  render(<Bots />);
  await passes(0.1);
}

function answers(...rows: Row[]) {
  act(() => {
    for (const value of rows) {
      news.onmessage({ bot: value.id, type: "row", value: { ...value, unread: true } });
      news.onmessage({ bot: value.id, type: "answered" });
    }
  });
}

test("moves only the Bot that is done with an answer, and only in the list", async () => {
  await start();
  await passes(60);
  expect(blinks).toBeGreaterThan(30);
  expect(moving()).toEqual([]);

  answers(NIGHT);
  await passes(0.5);
  expect(moving()).toEqual(["milk"]);
  expect(inList().querySelectorAll("[data-play]")).toHaveLength(1);
  await passes(1.5);
  expect(moving()).toEqual([]);
});

test("keeps still the marks to choose one from", async () => {
  await start();
  fireEvent.contextMenu(screen.getByRole("button", { name: "Hako" }), { button: 2 });
  fireEvent.click(screen.getByRole("menuitem", { name: "設定" }));
  await passes(0.1);
  fireEvent.click(screen.getByRole("button", { name: /^アイコン/ }));
  // The one that is on, and all of them in the menu.
  expect(others()).toHaveLength(13);
  await onlyListMoves();
});

test("keeps still the small mark over the conversation with a worker", async () => {
  await start();
  const worker = { id: "a/w1", title: "ログインを直す", runs: false, atWork: false, asks: false };
  const value = { ...HAKO, workers: [worker], expanded: true };
  act(() => news.onmessage({ bot: "a", type: "row", value }));
  fireEvent.click(screen.getByRole("button", { name: /ログインを直す/ }));
  const talk = {
    title: worker.title,
    items: [],
    writing: "",
    compacting: null,
    state: { type: "idle" } as const,
    queue: [],
    held: null,
    runs: { chosen: { model: null, effort: null }, now: null, models: [] },
    asking: [],
    known: [],
    awaits: [],
  };
  act(() => news.onmessage({ bot: worker.id, type: "opened", value: talk }));
  await passes(0.1);
  expect(others().map(({ dataset }) => dataset.small)).toEqual(["true"]);
  await onlyListMoves();
});

/** The marks that are not in the list. */
const others = () =>
  [...document.querySelectorAll<SVGElement>(".bot-mark")].filter((svg) => !inList().contains(svg));

/** The list goes on beside what is open, and nothing else moves. */
async function onlyListMoves() {
  const there = others().length;
  let looked = 0;
  for (let at = 0; at < 60; at++) {
    await passes(1);
    looked += looking();
    for (const svg of others()) expect(svg.querySelector(LOOKING)).toBeNull();
  }
  expect(looked).toBeGreaterThan(5);
  answers(REVIEW);
  await passes(0.5);
  expect(moving()).toEqual(["post"]);
  expect(others()).toHaveLength(there);
  for (const { dataset } of others()) expect(dataset).not.toHaveProperty("play");
}

test("goes on when the user renames a Bot, or comes from a notice", async () => {
  await start();
  answers(REVIEW, NIGHT);
  await passes(0.5);
  expect(moving()).toEqual(["post"]);
  fireEvent.doubleClick(screen.getByText("夜の作業"));
  await passes(3);
  expect(moving()).toEqual(["milk"]);

  await passes(3);
  answers(REVIEW, NIGHT);
  await passes(0.5);
  expect(moving()).toEqual(["post"]);
  // All of the list is drawn anew, and what moved is over.
  const before = inList();
  act(() => news.onmessage({ bot: "a", type: "goTo" }));
  expect(inList()).not.toBe(before);
  expect(moving()).toEqual([]);
  await passes(1.5);
  expect(moving()).toEqual(["milk"]);
});

test("does not end what moves when something else in the window changes", async () => {
  await start();
  answers(NIGHT);
  await passes(0.5);
  act(() => news.onmessage({ bot: "b", type: "row", value: { ...REVIEW, atWork: true } }));
  act(() => news.onmessage({ bot: "c", type: "row", value: { ...NIGHT, says: "済みました" } }));
  expect(moving()).toEqual(["milk"]);
  await passes(1.3);
  expect(moving()).toEqual(["milk"]);
});

test.each([
  ["a key", () => fireEvent.keyDown(document.body, { key: "a" })],
  ["an arrow", () => fireEvent.keyDown(document.body, { key: "ArrowDown" })],
  ["a key of the Japanese input", () => fireEvent.keyDown(document.body, { key: "Process" })],
  ["the wheel", () => fireEvent.wheel(document.body)],
])("does not begin to move after %s", async (_, happens) => {
  await start();
  answers(NIGHT);
  await passes(0.2);
  happens();
  await passes(2);
  expect(moving()).toEqual([]);
  answers(REVIEW);
  await passes(0.5);
  expect(moving()).toEqual([]);
  await passes(0.6);
  answers(REVIEW);
  await passes(0.5);
  expect(moving()).toEqual(["post"]);
});

test.each([
  ["⌘ alone", () => fireEvent.keyDown(document.body, { key: "Meta" })],
  ["⇧ alone", () => fireEvent.keyDown(document.body, { key: "Shift" })],
  ["scrolling by itself", () => fireEvent.scroll(document.body)],
])("moves in spite of %s", async (_, happens) => {
  await start();
  happens();
  answers(NIGHT);
  happens();
  await passes(0.5);
  expect(moving()).toEqual(["milk"]);
});

const COMES_AND_GOES = [
  ["the window is behind", () => fireEvent.blur(window), () => fireEvent.focus(window)],
  [
    "the window is hidden",
    () => {
      isHidden = true;
      fireEvent(document, new Event("visibilitychange"));
    },
    () => {
      isHidden = false;
      fireEvent(document, new Event("visibilitychange"));
    },
  ],
  [
    "less is to move",
    () => {
      isReduced = true;
      act(() => onReduced.forEach((listener) => listener()));
    },
    () => {
      isReduced = false;
      act(() => onReduced.forEach((listener) => listener()));
    },
  ],
] as const;

test.each(COMES_AND_GOES)("is still at once and stays so while %s", async (_, goes, comes) => {
  await start();
  await passes(20);
  answers(REVIEW, NIGHT);
  await passes(0.5);
  expect(moving()).toEqual(["post"]);
  goes();
  expect([moving(), looking()]).toEqual([[], 0]);
  blinks = 0;
  answers(HAKO);
  await passes(60);
  expect([moving(), looking(), blinks]).toEqual([[], 0, 0]);

  // What came meanwhile is not made up for.
  comes();
  await passes(30);
  expect(moving()).toEqual([]);
  expect(blinks).toBeGreaterThan(10);
});

test("does not begin in a window that is behind", async () => {
  vi.spyOn(document, "hasFocus").mockReturnValue(false);
  await start();
  await passes(30);
  expect(blinks).toBe(0);
  fireEvent.focus(window);
  await passes(30);
  expect(blinks).toBeGreaterThan(10);
});

test("leaves the marks unnamed for VoiceOver while they move", async () => {
  await start();
  answers(NIGHT);
  await passes(0.5);
  expect(document.querySelector("[data-play]")!.getAttribute("aria-hidden")).toBe("true");
  expect(screen.getByRole("button", { name: /^夜の作業\s*未読$/ })).toBeTruthy();
});
