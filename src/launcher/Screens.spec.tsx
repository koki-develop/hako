import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { Screens } from "./Screens";

type Call = { command: string; args: Record<string, unknown> };
type Copied = { id: number; text: string; copiedAt: number; app: string | null };

const HOUR = 3_600_000;
const NOW = new Date(2026, 11, 23, 14, 5).getTime();
const HEIGHT = 395;

let calls: Call[];
// What Rust has of the history. A test can hold its answers back with `held`.
let history: Copied[];
let state: "read" | "reading" | "failed";
let held: Map<string, Promise<void>>;
let failing: Set<string>;
let apps: string[];

const texts = ["金曜の定例は 15 時から\n場所は前と同じ", "git fetch origin main", "見積の件です"];

function copied(id: number, text: string, before = 0): Copied {
  return { id, text, copiedAt: NOW - before, app: "Safari" };
}

function has(text: string, query: string): boolean {
  return query.split(/\s+/).every((word) => text.includes(word));
}

function answerClips(query: string) {
  if (state !== "read") return { state };
  const found = history.filter(({ text }) => has(text, query));
  const clips = found.map(({ id, text, copiedAt }) => ({
    id,
    line: text.split("\n")[0],
    copiedAt,
  }));
  return { state, clips, total: history.length };
}

function answerWhole(id: number, query: string) {
  const clip = history.find((kept) => kept.id === id);
  if (!clip) return null;
  const start = query === "" ? -1 : clip.text.indexOf(query);
  const marks = start < 0 ? [] : [{ start, end: start + query.length }];
  return { text: clip.text, marks, app: clip.app };
}

beforeEach(() => {
  calls = [];
  history = texts.map((text, index) => copied(3 - index, text, index * HOUR));
  state = "read";
  held = new Map();
  failing = new Set();
  apps = ["Numbers", "カレンダー"];
  vi.useFakeTimers({ toFake: ["Date"], now: NOW });
  mockIPC(
    async (command, args) => {
      const given = args as { query: string; id: number };
      calls.push({ command, args: args as Record<string, unknown> });
      // What Rust answers is how it was when it was asked.
      const answer = answerOf(command, given);
      await held.get(command);
      if (failing.has(command)) throw new Error(`${command} failed`);
      return answer;
    },
    { shouldMockEvents: true },
  );

  // jsdom lays nothing out: the history is as tall as it gets, and the items 60
  // and 40 more for each listed.
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const items = this.querySelectorAll(".hit-icon").length;
    const height = this.querySelector(".clipboard") ? HEIGHT : 60 + 40 * items;
    return DOMRect.fromRect({ width: 750, height });
  });
});

function answerOf(command: string, { query, id }: { query: string; id: number }) {
  switch (command) {
    case "search_items":
      return {
        hits: apps
          .filter((name) => name.includes(query))
          .map((name) => ({ id: `app:/${name}`, name, icon: `icon://localhost/${name}` })),
        complete: true,
      };
    case "first_clips":
      return answerClips("");
    case "search_clips":
      return answerClips(query);
    case "read_clip":
      return answerWhole(id, query);
    case "delete_clip":
      if (!failing.has(command)) history = history.filter((clip) => clip.id !== id);
      return null;
    case "delete_all_clips":
      history = [];
      return null;
  }
}

// Holds back the answers of a command until what it gives is called.
function hold(command: string): () => Promise<void> {
  let release = () => {};
  held.set(command, new Promise((resolve) => (release = resolve)));
  return async () => {
    held.delete(command);
    await act(async () => release());
    await settle();
  };
}

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function tell(event: string, payload?: unknown) {
  await act(async () => {
    await emit(event, payload);
  });
  await settle();
}

const turn = (to: "items" | "clipboard", round: number) => tell("launcher-turn", { to, round });

async function start() {
  render(<Screens />);
  await settle();
}

// Opens the history as its hotkey does: the page turns to it, then it shows.
async function openHistory() {
  await start();
  await turn("clipboard", 1);
  await tell("launcher-shown");
}

function input(): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("combobox");
}

async function type(text: string) {
  fireEvent.change(input(), { target: { value: text } });
  await settle();
}

type Key = KeyboardEventInit & { keyCode?: number };

// Presses a key where the keyboard is, and says whether the page let the browser
// act on it.
async function press(init: Key): Promise<boolean> {
  let left = true;
  await act(async () => {
    left = fireEvent.keyDown(document.activeElement ?? document.body, init);
  });
  await settle();
  return left;
}

const COMMAND_K = { key: "k", metaKey: true };
const COMMAND_X = { key: "x", metaKey: true };

function rows(): (string | null)[] {
  return screen.queryAllByRole("option").map((row) => row.textContent);
}

function selected(): string | null | undefined {
  return screen.queryByRole("option", { selected: true })?.textContent;
}

function whole(): string | null | undefined {
  return screen.queryByRole("region", { name: "内容" })?.textContent;
}

function actions(): (string | null)[] {
  return screen.queryAllByRole("menuitem").map((action) => action.textContent);
}

function chosen(): string | null | undefined {
  return screen.queryAllByRole("menuitem").find((action) => action === document.activeElement)
    ?.textContent;
}

function callsOf(command: string): Record<string, unknown>[] {
  return calls.filter((call) => call.command === command).map((call) => call.args);
}

const last = (command: string) => callsOf(command).slice(-1)[0];
const deleted = () => callsOf("delete_clip").map(({ id }) => id);

// ---- Turning

test("starts with the items, and says of no turn", async () => {
  await start();
  await tell("launcher-shown");

  expect(input().placeholder).toBe("検索");
  expect(callsOf("launcher_turned")).toEqual([]);
});

test("turns to the history once it has the list and the whole of the latest, and says so with its height", async () => {
  await start();
  const release = hold("read_clip");

  await turn("clipboard", 1);
  expect(callsOf("launcher_turned")).toEqual([]);
  expect(document.body.textContent).not.toContain("金曜");

  await release();
  expect(callsOf("launcher_turned")).toEqual([{ round: 1, height: HEIGHT }]);
  await tell("launcher-shown");
  expect(input().placeholder).toBe("クリップボード履歴");
  expect(rows()).toEqual(["金曜の定例は 15 時から", "git fetch origin main", "見積の件です"]);
  expect(selected()).toBe("金曜の定例は 15 時から");
  expect(whole()).toBe(texts[0]);
  expect(document.activeElement).toBe(input());
});

test("turns back to every item, with its height and nothing of the history in the page", async () => {
  await openHistory();
  await type("見積");

  await tell("launcher-hidden");
  await turn("items", 2);

  expect(last("launcher_turned")).toEqual({ round: 2, height: 140 });
  await tell("launcher-shown");
  expect(document.body.textContent).not.toContain("見積");
  expect(input().placeholder).toBe("検索");
  expect(rows()).toEqual(apps);
  expect(document.activeElement).toBe(input());
});

test("does not turn to the history once it was asked to turn back", async () => {
  await start();
  const release = hold("first_clips");
  await turn("clipboard", 1);
  await turn("items", 2);

  await release();

  expect(callsOf("launcher_turned")).toEqual([{ round: 2, height: 140 }]);
  expect(document.body.textContent).not.toContain("金曜");
});

test("turns to the history afresh each time", async () => {
  await openHistory();
  await type("見積");
  await press(COMMAND_K);
  await tell("launcher-hidden");
  await turn("items", 2);
  await turn("clipboard", 3);
  await tell("launcher-shown");

  expect(input().value).toBe("");
  expect(rows()).toHaveLength(3);
  expect(whole()).toBe(texts[0]);
  expect(actions()).toEqual([]);
});

test("turns in place without the text typed for the items, and back without the text typed for the history", async () => {
  await start();
  await tell("launcher-shown");
  await type("Num");
  const release = hold("first_clips");

  await turn("clipboard", 1);
  // Until then the items are there, and so is what they do.
  expect(rows()).toEqual(["Numbers"]);
  await press({ key: "Enter" });
  expect(callsOf("run_item")).toEqual([{ id: "app:/Numbers" }]);

  await release();
  expect(input().value).toBe("");
  expect(rows()).toHaveLength(3);
  await type("git");

  await turn("items", 2);
  expect(input().value).toBe("");
  expect(rows()).toEqual(apps);
  expect(document.activeElement).toBe(input());
});

test("turns back to the top of the items, however far they were scrolled", async () => {
  await start();
  await turn("clipboard", 1);
  // The browser scrolls a list as far as it was once it is laid out again.
  const list = document.querySelector(".hits");
  if (!list) throw new Error("no list");
  list.scrollTop = 600;

  await turn("items", 2);

  expect(list.scrollTop).toBe(0);
});

test("keeps the window as it is when the items change while the history shows", async () => {
  await openHistory();
  const before = document.body.textContent;
  apps = ["Numbers"];

  await tell("items-changed");

  expect(last("resize_launcher")).toEqual({ height: 140 });
  expect(callsOf("resize_launcher")).toHaveLength(1);
  expect(screen.queryAllByRole("option")).toHaveLength(3);
  expect(before).toContain("金曜");

  // The items are the new ones once the page turns back.
  await turn("items", 2);
  expect(last("launcher_turned")).toEqual({ round: 2, height: 100 });
  expect(rows()).toEqual(["Numbers"]);
});

test("tells assistive technology of the history only while it is on the screen", async () => {
  await start();
  await turn("clipboard", 1);
  expect(screen.queryAllByRole("option")).toEqual([]);
  expect(screen.queryByRole("region")).toBeNull();
  expect(input().hasAttribute("aria-activedescendant")).toBe(false);

  await tell("launcher-shown");
  expect(input().getAttribute("aria-activedescendant")).toBe(
    screen.getByRole("option", { selected: true }).id,
  );

  await tell("launcher-hidden");
  expect(screen.queryAllByRole("option")).toEqual([]);
  expect(input().hasAttribute("aria-activedescendant")).toBe(false);
});

test("shows without the history when it takes long to read, and lists it once it is read", async () => {
  state = "reading";
  await openHistory();
  expect(callsOf("launcher_turned")).toHaveLength(1);
  expect(rows()).toEqual([]);
  expect(screen.getByRole("status").textContent).toBe("");

  state = "read";
  await tell("clips-changed");

  expect(rows()).toHaveLength(3);
  expect(whole()).toBe(texts[0]);
});

test("lists a history that was read before the page could hear of it", async () => {
  state = "reading";
  await start();
  const release = hold("first_clips");
  await turn("clipboard", 1);
  state = "read";
  await release();

  await tell("launcher-shown");
  expect(rows()).toHaveLength(3);
});

// ---- The list and the whole

test("says so in few words when there is nothing to show", async () => {
  history = [];
  await openHistory();
  expect(screen.getByRole("status").textContent).toBe("履歴はありません");
  await press(COMMAND_K);
  await press(COMMAND_X);
  expect(actions()).toEqual([]);
  expect(deleted()).toEqual([]);
});

test("says so when nothing is found, or the history cannot be opened", async () => {
  await openHistory();
  await type("領収書");
  expect(screen.getByRole("status").textContent).toBe("見つかりません");

  state = "failed";
  await type("");
  expect(screen.getByRole("status").textContent).toBe("履歴を開けません");
});

test("says the app it was copied from and when, or when alone once the app is gone", async () => {
  history[1].app = null;
  await openHistory();
  expect(screen.getByText("Safari")).toBeDefined();
  expect(screen.getByText("14:05")).toBeDefined();

  await press({ key: "ArrowDown" });
  expect(screen.queryByText("Safari")).toBeNull();
  expect(screen.getByText("13:05")).toBeDefined();
});

test("moves the selection by the keys of the launcher, and shows the whole of each", async () => {
  await openHistory();

  await press({ key: "ArrowDown" });
  expect(whole()).toBe(texts[1]);
  await press({ key: "n", ctrlKey: true });
  await press({ key: "n", ctrlKey: true });
  expect(whole()).toBe(texts[2]);
  await press({ key: "p", ctrlKey: true });
  expect(whole()).toBe(texts[1]);
});

test("shows nothing of the clip before while the one selected is read", async () => {
  await openHistory();
  const release = hold("read_clip");

  await press({ key: "ArrowDown" });
  expect(whole()).toBe("");
  await press({ key: "ArrowDown" });

  await release();
  expect(whole()).toBe(texts[2]);
});

test("selects a row that is clicked, and does nothing else", async () => {
  await openHistory();

  fireEvent.click(screen.getByText("見積の件です"));
  await settle();

  expect(selected()).toBe("見積の件です");
  expect(callsOf("run_item")).toEqual([]);
  expect(callsOf("hide_launcher")).toEqual([]);
});

test("does nothing on Enter", async () => {
  await openHistory();
  await press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([]);
  expect(callsOf("hide_launcher")).toEqual([]);
  expect(rows()).toHaveLength(3);
});

test("starts over when more is typed, and marks what was found", async () => {
  await openHistory();
  await press({ key: "ArrowDown" });

  await type("件");

  expect(rows()).toEqual(["見積の件です"]);
  expect(selected()).toBe("見積の件です");
  expect(document.querySelector("mark")?.textContent).toBe("件");
  expect(whole()).toBe("見積の件です");
});

test("marks what was found after letters that take two places", async () => {
  history = [copied(1, "😀👍 見積です")];
  await openHistory();
  await type("見積");

  expect(document.querySelector("mark")?.textContent).toBe("見積");
  expect(whole()).toBe("😀👍 見積です");
});

test("keeps the whole in sight while what is found in it changes", async () => {
  await openHistory();
  await type("金");
  const release = hold("read_clip");

  await type("金曜");
  expect(whole()).toBe(texts[0]);

  await release();
  expect(document.querySelector("mark")?.textContent).toBe("金曜");
});

test("stays on the selected clip when something is copied", async () => {
  await openHistory();
  history = [copied(4, "いまコピーした"), ...history];

  await tell("clips-changed");

  expect(rows()).toHaveLength(4);
  expect(selected()).toBe("金曜の定例は 15 時から");
});

test("scrolls the whole by a page, with the selection where it is", async () => {
  await openHistory();
  const region = screen.getByRole("region");
  vi.spyOn(region, "clientHeight", "get").mockReturnValue(200);
  const scrolled: number[] = [];
  region.scrollBy = (_x?: unknown, y?: number) => void scrolled.push(y ?? 0);

  expect(await press({ key: "PageDown" })).toBe(false);
  expect(await press({ key: "PageUp" })).toBe(false);

  expect(scrolled).toEqual([180, -180]);
  expect(selected()).toBe("金曜の定例は 15 時から");
});

test("hides on Escape", async () => {
  await openHistory();
  await press({ key: "Escape" });

  expect(callsOf("hide_launcher")).toHaveLength(1);
});

test("leaves the keys to an input method while it composes", async () => {
  await openHistory();
  for (const key of [
    { key: "Enter" },
    { key: "Escape" },
    { key: "ArrowDown" },
    COMMAND_K,
    COMMAND_X,
  ]) {
    expect(await press({ ...key, isComposing: true })).toBe(true);
    expect(await press({ ...key, keyCode: 229 })).toBe(true);
  }

  expect(callsOf("hide_launcher")).toEqual([]);
  expect(deleted()).toEqual([]);
  expect(actions()).toEqual([]);
  expect(selected()).toBe("金曜の定例は 15 時から");
});

// ---- The actions

test("opens the actions on Command+K, with the first chosen", async () => {
  await openHistory();
  await press(COMMAND_K);

  expect(actions()).toEqual(["削除⌘X", "すべて削除…"]);
  expect(chosen()).toBe("削除⌘X");
});

test("deletes the selected clip with the actions, by Enter or a click", async () => {
  await openHistory();
  await press({ key: "ArrowDown" });
  await press(COMMAND_K);
  await press({ key: "Enter" });

  expect(deleted()).toEqual([2]);
  expect(rows()).toEqual(["金曜の定例は 15 時から", "見積の件です"]);
  expect(selected()).toBe("見積の件です");
  expect(actions()).toEqual([]);
  expect(document.activeElement).toBe(input());

  await press({ ...COMMAND_K, key: "K" });
  fireEvent.click(screen.getByText("削除"));
  await settle();
  expect(deleted()).toEqual([2, 1]);
});

test("chooses an action by the keys that move a selection, and stops at the ends", async () => {
  await openHistory();
  await press(COMMAND_K);

  await press({ key: "ArrowUp" });
  expect(chosen()).toBe("削除⌘X");
  await press({ key: "ArrowDown" });
  await press({ key: "n", ctrlKey: true });
  expect(chosen()).toBe("すべて削除…");
  await press({ key: "p", ctrlKey: true });
  expect(chosen()).toBe("削除⌘X");
  expect(selected()).toBe("金曜の定例は 15 時から");
});

test("closes the actions alone on Command+K, Escape or a press elsewhere", async () => {
  await openHistory();
  const ways = [
    () => press(COMMAND_K),
    () => press({ key: "Escape" }),
    async () => void fireEvent.mouseDown(screen.getByRole("region")),
  ];
  for (const close of ways) {
    await press(COMMAND_K);
    expect(actions()).toHaveLength(2);
    await close();
    await settle();
    expect(actions()).toEqual([]);
    expect(document.activeElement).toBe(input());
  }

  expect(callsOf("hide_launcher")).toEqual([]);
  expect(rows()).toHaveLength(3);
});

test("opens and closes the actions with their button", async () => {
  await openHistory();
  const button = screen.getByRole("button", { name: /アクション/ });
  for (const count of [2, 0]) {
    fireEvent.mouseDown(button);
    fireEvent.click(button);
    await settle();
    expect(actions()).toHaveLength(count);
  }
});

test("does a key held down once", async () => {
  await openHistory();
  await press(COMMAND_K);
  await press({ ...COMMAND_K, repeat: true });
  expect(actions()).toHaveLength(2);
  await press({ key: "Enter", repeat: true });
  expect(deleted()).toEqual([]);

  await press({ key: "Escape" });
  await press(COMMAND_X);
  await press({ ...COMMAND_X, repeat: true });
  expect(deleted()).toEqual([3]);
});

test("types nothing into the input while the actions are open", async () => {
  await openHistory();
  await press(COMMAND_K);

  expect(document.activeElement).not.toBe(input());
  expect(await press({ key: "Tab" })).toBe(false);
});

test("keeps the keyboard in the input of the history on Tab", async () => {
  await openHistory();

  expect(document.activeElement).toBe(input());
  expect(await press({ key: "Tab" })).toBe(false);
  expect(await press({ key: "Tab", shiftKey: true })).toBe(false);
});

test("deletes the clip the actions opened for, whatever the list becomes", async () => {
  await openHistory();
  const release = hold("search_clips");
  fireEvent.change(input(), { target: { value: "件" } });
  await press(COMMAND_K);
  await release();
  expect(selected()).toBe("見積の件です");

  await press(COMMAND_X);

  expect(deleted()).toEqual([3]);
  expect(actions()).toEqual([]);
});

// ---- Deleting

test("deletes on Command+X, and selects what takes its place", async () => {
  await openHistory();

  expect(await press(COMMAND_X)).toBe(false);
  expect(selected()).toBe("git fetch origin main");
  await press({ key: "ArrowDown" });
  await press({ ...COMMAND_X, key: "X" });
  expect(selected()).toBe("git fetch origin main");
  expect(deleted()).toEqual([3, 1]);
});

test("deletes one clip however often the key is pressed before it is gone", async () => {
  await openHistory();
  const release = hold("delete_clip");
  await press(COMMAND_X);
  await press(COMMAND_X);

  await release();

  expect(deleted()).toEqual([3]);
  await press(COMMAND_X);
  expect(deleted()).toEqual([3, 2]);
});

test("keeps what is typed while something is deleted, and lists what it finds", async () => {
  await openHistory();
  await type("git");
  const release = hold("delete_clip");
  await press(COMMAND_X);
  await type("件");

  await release();

  expect(input().value).toBe("件");
  expect(rows()).toEqual(["見積の件です"]);
});

test("leaves the row there when it could not be deleted, and can try again", async () => {
  await openHistory();
  failing.add("delete_clip");
  await press(COMMAND_X);
  expect(rows()).toHaveLength(3);
  expect(selected()).toBe("金曜の定例は 15 時から");

  failing.clear();
  await press(COMMAND_X);
  expect(rows()).toHaveLength(2);
});

test("cuts text selected in the input, and deletes nothing", async () => {
  await openHistory();
  await type("件");
  input().setSelectionRange(0, 1);

  expect(await press(COMMAND_X)).toBe(true);
  expect(deleted()).toEqual([]);
});

test("does not list again what was deleted when an earlier search answers late", async () => {
  await openHistory();
  const release = hold("search_clips");
  fireEvent.change(input(), { target: { value: " " } });
  await press(COMMAND_X);

  await release();

  expect(rows()).not.toContain("金曜の定例は 15 時から");
});

test("asks before it deletes everything, with how many there are in all", async () => {
  await openHistory();
  await type("件");
  await press(COMMAND_K);
  await press({ key: "ArrowDown" });
  await press({ key: "Enter" });

  expect(screen.getByRole("menu", { name: "3 件の履歴をすべて削除しますか？" })).toBeDefined();
  expect(actions()).toEqual(["すべて削除", "キャンセル"]);

  // Nothing is chosen yet, and the key that deletes one deletes nothing.
  await press({ key: "Enter" });
  await press(COMMAND_X);
  expect(callsOf("delete_all_clips")).toEqual([]);
  expect(deleted()).toEqual([]);

  await press({ key: "ArrowDown" });
  await press({ key: "Enter" });
  expect(callsOf("delete_all_clips")).toHaveLength(1);
  expect(input().value).toBe("");
  expect(screen.getByRole("status").textContent).toBe("履歴はありません");
});

test("goes back to the actions from the question on Escape or by its answer", async () => {
  await openHistory();
  const ways = [
    () => press({ key: "Escape" }),
    async () => {
      await press({ key: "ArrowUp" });
      expect(chosen()).toBe("キャンセル");
      await press({ key: "Enter" });
    },
  ];
  await press(COMMAND_K);
  for (const goBack of ways) {
    await press({ key: "ArrowDown" });
    await press({ key: "Enter" });
    await goBack();
    expect(actions()).toEqual(["削除⌘X", "すべて削除…"]);
    expect(chosen()).toBe("削除⌘X");
  }
  expect(callsOf("delete_all_clips")).toEqual([]);
});
