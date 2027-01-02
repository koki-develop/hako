import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { seen } from "../../shared/page/testing";
import type { Emoji, EmojiHeading, EmojiSection } from "../backend";
import { Screens } from "../Screens";
import { menu, menuRows, typeInActions } from "../testing";

const one = (text: string, name: string, symbol = false): Emoji => ({ text, name, symbol });
const many = (count: number) =>
  Array.from({ length: count }, (_, at) => one(`e${at}`, `絵文字 ${at}`));
const section = (heading: EmojiHeading | null, ...emoji: Emoji[]): EmojiSection => ({
  heading,
  emoji,
});

const PRAY = one("🙏", "祈り");
const ALL = [
  section("used", PRAY, one("★", "黒い星", true)),
  section("people", ...many(30), PRAY),
  section("symbols", one("★", "黒い星", true)),
];

const NO_ITEMS = { hits: [], complete: true, calculation: { state: "other" } };

// What Rust was asked, and what each text finds.
let calls: { command: string; args: unknown }[];
let finds: Record<string, EmojiSection[]>;
// Holds what it answers to a search back, until the test lets it go.
let held: Record<string, Promise<void>>;

beforeEach(() => {
  calls = [];
  finds = { "": ALL };
  held = {};
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  mockIPC(
    async (command, args) => {
      calls.push({ command, args });
      if (command === "search_items") return NO_ITEMS;
      if (command !== "search_emoji") return;
      const { query } = args as { query: string };
      await held[query];
      return finds[query] ?? [];
    },
    { shouldMockEvents: true },
  );
});

afterEach(() => vi.useRealTimers());

async function settle() {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(0);
  });
}

async function tell(event: string, payload?: unknown) {
  await act(async () => {
    await emit(event, payload);
  });
  await settle();
}

// The launcher with its emoji, as its hotkey or an item opens them.
async function open(back = false) {
  render(<Screens />);
  await settle();
  await tell("launcher-turn", { to: "emoji", round: 1, back });
  await tell("launcher-shown");
  calls = [];
}

const input = () => document.querySelector<HTMLInputElement>(".emoji .search")!;
const callsOf = (command: string) =>
  calls.filter((call) => call.command === command).map(({ args }) => args);
// The one the input points assistive technology at, which has to be the one that shows as selected.
function selected(): string | null {
  const cells = screen.queryAllByRole("gridcell", { selected: true });
  expect(cells.length).toBeLessThanOrEqual(1);
  expect(input().getAttribute("aria-activedescendant")).toBe(cells[0]?.id ?? null);
  return cells[0]?.getAttribute("aria-label") ?? null;
}
const headings = () =>
  [...document.querySelectorAll(".emoji-heading")].map((heading) => heading.textContent);

async function press(key: string, held: object = {}) {
  const goesOn = fireEvent.keyDown(document.activeElement!, { key, ...held });
  await settle();
  return goesOn;
}

async function type(text: string) {
  fireEvent.change(input(), { target: { value: text } });
  await settle();
}

test("shows every emoji under its heading, with the first of those used most selected", async () => {
  await open();
  expect(headings()).toEqual(["よく使う", "スマイリーと人々", "記号"]);
  expect(selected()).toBe("祈り");
  expect(input().placeholder).toBe("絵文字と記号");
  expect(document.activeElement).toBe(input());
  expect(screen.getByRole("grid").getAttribute("aria-rowcount")).toBe("5");
  expect(screen.getByRole("rowgroup", { name: "よく使う" })).toBeTruthy();
  expect(document.querySelector(".emoji-name")!.textContent).toBe("祈り");
});

test("the page has turned once it has them", async () => {
  let release!: () => void;
  held[""] = new Promise((resolve) => (release = resolve));
  render(<Screens />);
  await settle();
  await tell("launcher-turn", { to: "emoji", round: 1, back: false });
  expect(callsOf("launcher_turned")).toEqual([]);
  release();
  await settle();
  expect(callsOf("launcher_turned")).toHaveLength(1);
});

test("a symbol is drawn as a letter, and taken as it is", async () => {
  await open();
  await press("ArrowRight");
  expect(selected()).toBe("黒い星");
  const cell = screen.getByRole("gridcell", { selected: true });
  expect(cell.textContent).toBe("★\u{fe0e}");
  await press("Enter");
  expect(callsOf("take_emoji")).toEqual([{ text: "★", how: "paste" }]);
});

test("the arrows, and ctrl with n and p, go to the next one and the next row", async () => {
  await open();
  await press("ArrowDown");
  expect(selected()).toBe("絵文字 0");
  await press("ArrowRight");
  await press("n", { ctrlKey: true });
  expect(selected()).toBe("絵文字 13");
  await press("p", { ctrlKey: true });
  await press("ArrowLeft");
  await press("ArrowUp");
  // The same emoji is in two groups, and only one of them is selected.
  expect(selected()).toBe("祈り");
  await press("PageDown");
  expect(selected()).toBe("黒い星");
  await press("PageUp");
  expect(selected()).toBe("祈り");
});

test("the keys that move the caret in the text are left to it", async () => {
  await open();
  for (const held of [{ altKey: true }, { metaKey: true }, { shiftKey: true }]) {
    expect(await press("ArrowRight", held)).toBe(true);
    expect(selected()).toBe("祈り");
  }
});

test("Return pastes, with command it copies, and a click pastes", async () => {
  await open();
  await press("Enter");
  await press("Enter", { metaKey: true });
  fireEvent.click(screen.getByRole("gridcell", { name: "絵文字 3" }));
  await settle();
  expect(callsOf("take_emoji")).toEqual([
    { text: "🙏", how: "paste" },
    { text: "🙏", how: "copy" },
    { text: "e3", how: "paste" },
  ]);
});

test("Return that is still held down from the row of the items takes nothing", async () => {
  await open(true);
  await press("Enter", { repeat: true });
  expect(callsOf("take_emoji")).toEqual([]);
});

test("the actions are both, and the one that opened them stays the one that is taken", async () => {
  await open();
  await press("k", { metaKey: true });
  const actions = menuRows();
  expect(actions.map(seen)).toEqual(["貼り付け ↵", "コピー ⌘↵"]);
  await press("ArrowDown");
  await press("Enter");
  expect(callsOf("take_emoji")).toEqual([{ text: "🙏", how: "copy" }]);
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(input());

  await press("k", { metaKey: true });
  await typeInActions("コピー");
  await press("Enter");
  expect(callsOf("take_emoji")).toEqual([
    { text: "🙏", how: "copy" },
    { text: "🙏", how: "copy" },
  ]);
  expect(input().value).toBe("");
});

test("lists what the text finds from its start, without a heading when it is all of one sort", async () => {
  await open();
  await press("ArrowDown");
  finds["お祝い"] = [section(null, one("🎉", "クラッカー"), one("🎂", "バースデーケーキ"))];
  await type("お祝い");
  expect(headings()).toEqual([]);
  expect(selected()).toBe("クラッカー");
  finds["星"] = [section("symbols", one("★", "黒い星", true)), section("emoji", one("⭐", "星"))];
  await type("星");
  expect(headings()).toEqual(["記号", "絵文字"]);
  expect(selected()).toBe("黒い星");
});

test("says that nothing is found, with nothing to take", async () => {
  await open();
  await type("ない");
  expect(document.querySelector(".nothing")!.textContent).toBe("見つかりません");
  expect(selected()).toBeNull();
  expect(input().getAttribute("aria-expanded")).toBe("false");
  expect(document.querySelector(".footer")).toBeNull();
  await press("Enter");
  await press("k", { metaKey: true });
  await press("ArrowDown");
  expect(callsOf("take_emoji")).toEqual([]);
  expect(menu()).toBeNull();
});

test("what was found stays while Japanese is composed that finds nothing yet", async () => {
  await open();
  finds["おい"] = [section(null, one("🎉", "クラッカー"))];
  fireEvent.compositionStart(input());
  await type("おい");
  expect(selected()).toBe("クラッカー");
  await type("おいw");
  expect(selected()).toBe("クラッカー");
  // The keys are those of the input method.
  await press("Enter", { isComposing: true });
  await press("ArrowDown", { isComposing: true });
  await press("Escape", { keyCode: 229 });
  expect(callsOf("take_emoji")).toEqual([]);
  expect(callsOf("hide_launcher")).toEqual([]);
  fireEvent.compositionEnd(input());
  await settle();
  expect(selected()).toBeNull();
});

test("an answer that comes after that to a later search is dropped", async () => {
  await open();
  let release!: () => void;
  held["ね"] = new Promise((resolve) => (release = resolve));
  finds["ね"] = [section(null, one("🐭", "ネズミの顔"))];
  finds["ねこ"] = [section(null, one("🐱", "猫の顔"))];
  await type("ね");
  await type("ねこ");
  release();
  await settle();
  expect(selected()).toBe("猫の顔");
});

test("Escape hides the launcher, or goes back to the items the user came from", async () => {
  await open();
  await press("Escape", { repeat: true });
  expect(callsOf("hide_launcher")).toEqual([]);
  await press("Escape");
  expect(callsOf("hide_launcher")).toHaveLength(1);
  expect(callsOf("leave_emoji")).toHaveLength(0);
  expect(screen.queryByRole("button", { name: "戻る" })).toBeNull();
});

test("from the items Escape and the button go back to them, where the text typed stays", async () => {
  render(<Screens />);
  await settle();
  await tell("launcher-shown");
  const items = document.querySelector<HTMLInputElement>(".search")!;
  fireEvent.change(items, { target: { value: "えも" } });
  await settle();
  await tell("launcher-turn", { to: "emoji", round: 1, back: true });
  await press("Escape");
  fireEvent.click(screen.getByRole("button", { name: "戻る" }));
  expect(callsOf("leave_emoji")).toHaveLength(2);
  await tell("launcher-turn", { to: "items", round: 2, back: false });
  expect(items.value).toBe("えも");
  expect(document.querySelector(".emoji")).toBeNull();
});

test("nothing that was typed is there when they are opened again", async () => {
  await open();
  await type("ない");
  await tell("launcher-hidden");
  await tell("launcher-turn", { to: "items", round: 2, back: false });
  await tell("launcher-turn", { to: "emoji", round: 3, back: false });
  await tell("launcher-shown");
  expect(input().value).toBe("");
  expect(selected()).toBe("祈り");
});

test("another key while one is being taken stops that", async () => {
  await open();
  mockIPC(
    (command, args) => {
      calls.push({ command, args });
      if (command === "take_emoji") return new Promise(() => {});
      return [];
    },
    { shouldMockEvents: true },
  );
  await press("Enter");
  await press("Enter");
  expect(callsOf("take_emoji")).toHaveLength(1);
  await press("ArrowRight");
  expect(callsOf("stop_taking")).toHaveLength(1);
});
