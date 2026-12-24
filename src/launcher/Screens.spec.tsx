import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { heard, seen } from "../testing";
import { Screens } from "./Screens";

type Call = { command: string; args: Record<string, unknown> };
// Images and files say themselves what a row and the whole show of them.
type Copied = {
  id: number;
  text: string;
  copiedAt: number;
  app: string | null;
  row?: object;
  whole?: object;
  styled?: boolean;
};

const HOUR = 3_600_000;
const NOW = new Date(2026, 11, 23, 14, 5).getTime();
const HEIGHT = 385;

let calls: Call[];
// What Rust has of the history. A test can hold its answers back with `held`.
let history: Copied[];
let state: "read" | "reading" | "failed";
let held: Map<string, Promise<void>>;
let failing: Set<string>;
let apps: string[];
// Where the files of a clip are now.
let places: Map<number, ({ name: string; folder: string } | null)[]>;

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
  const clips = found.map(({ id, text, copiedAt, row }) => ({
    id,
    copiedAt,
    ...(row ?? { kind: "text", line: text.split("\n")[0] }),
  }));
  return { state, clips, total: history.length };
}

function answerWhole(id: number, query: string) {
  const clip = history.find((kept) => kept.id === id);
  if (!clip) return null;
  const start = query === "" ? -1 : clip.text.indexOf(query);
  const marks = start < 0 ? [] : [{ start, end: start + query.length }];
  const { app, styled = false } = clip;
  return { app, styled, ...(clip.whole ?? { kind: "text", text: clip.text, marks }) };
}

type Picture = { address: string | null; width: number; height: number };

function picture(id: number | null, width = 1512, height = 982): Picture {
  return { address: id === null ? null : `clipboard://localhost/image/${id}`, width, height };
}

function images(id: number, ...pictures: Picture[]): Copied {
  return {
    ...copied(id, ""),
    row: { kind: "images", picture: pictures[0], others: pictures.length - 1 },
    whole: { kind: "images", pictures },
  };
}

function files(id: number, ...names: string[]): Copied {
  const icon = "clipboard://localhost/file/light/56/pdf";
  const each = names.map((name) => ({ name, marks: [], icon, folder: "~/Desktop" }));
  return {
    ...copied(id, names.join("\n")),
    row: { kind: "files", name: names[0], icon, others: names.length - 1 },
    whole: { kind: "files", files: each },
  };
}

beforeEach(() => {
  calls = [];
  history = texts.map((text, index) => copied(3 - index, text, index * HOUR));
  state = "read";
  held = new Map();
  failing = new Set();
  apps = ["Numbers", "カレンダー"];
  places = new Map();
  vi.useFakeTimers({ toFake: ["Date", "setTimeout", "clearTimeout"], now: NOW });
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
          .map((name) => ({
            id: `app:/${name}`,
            name,
            icon: `icon://localhost/${name}`,
            place: null,
            inside: false,
            lacksPermission: false,
            opens: true,
            hasActions: true,
            hotkey: null,
          })),
        complete: true,
        calculation: { state: "other" },
      };
    case "first_clips":
      return answerClips("");
    case "search_clips":
      return answerClips(query);
    case "read_clip":
      return answerWhole(id, query);
    case "find_files":
      return places.get(id);
    case "delete_clip":
      if (!failing.has(command)) history = history.filter((clip) => clip.id !== id);
      return null;
    case "delete_all_clips":
      history = [];
      return null;
    case "take_clip":
      return null;
    case "item_actions":
      return [];
    case "hotkey_of_item":
      return null;
    case "read_uninstall":
      return { name: "Numbers", icon: "", stage: "asking", runs: false, measured: true, files: [] };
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
  await pass(0);
}

async function pass(milliseconds: number) {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(milliseconds);
  });
}

async function tell(event: string, payload?: unknown) {
  await act(async () => {
    await emit(event, payload);
  });
  await settle();
}

const turn = (to: "items" | "clipboard" | "uninstall", round: number, back = false) =>
  tell("launcher-turn", { to, round, back });

// Turns to the history as choosing it in the items does, with `text` typed there.
async function chooseHistory(text: string) {
  await start();
  await tell("launcher-shown");
  await type(text);
  await turn("clipboard", 1, true);
}

const backButton = () => screen.queryByRole("button", { name: "戻る" });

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

function actions(): (string | undefined)[] {
  return screen.queryAllByRole("menuitem").map(seen);
}

function chosen(): string | undefined {
  const items = screen.queryAllByRole("menuitem");
  return seen(items.find((action) => action === document.activeElement));
}

// The actions that are drawn in a way.
function drawn(as: string): (string | null)[] {
  const names = document.querySelectorAll(`.action[data-${as}] .action-name`);
  return Array.from(names, (name) => name.textContent);
}

// Opens the actions and goes down to one.
async function openActionsAt(name: string) {
  await press(COMMAND_K);
  const at = actions().findIndex((action) => action?.startsWith(name));
  for (let step = 0; step < at; step++) await press({ key: "ArrowDown" });
}

function callsOf(command: string): Record<string, unknown>[] {
  return calls.filter((call) => call.command === command).map((call) => call.args);
}

// What is shown in the place of the list.
const said = () => document.querySelector(".nothing")?.textContent ?? "";
const announced = () => callsOf("announce").map(({ text }) => text);
const last = (command: string) => callsOf(command).slice(-1)[0];
const deleted = () => callsOf("delete_clip").map(({ id }) => id);
const taken = () => callsOf("take_clip");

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
  expect(callsOf("launcher_turned")).toEqual([{ round: 1, height: HEIGHT, below: 0 }]);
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

  expect(last("launcher_turned")).toEqual({ round: 2, height: 140, below: 0 });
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

  expect(callsOf("launcher_turned")).toEqual([{ round: 2, height: 140, below: 0 }]);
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

test("goes back from a history chosen in the items on Escape, to the text typed there", async () => {
  await chooseHistory("Num");
  expect(input().placeholder).toBe("クリップボード履歴");
  expect(input().value).toBe("");
  await type("git");

  expect(await press({ key: "Escape" })).toBe(false);
  expect(callsOf("leave_clipboard")).toHaveLength(1);
  expect(callsOf("hide_launcher")).toEqual([]);

  await turn("items", 2);
  expect(input().placeholder).toBe("検索");
  expect(input().value).toBe("Num");
  expect(rows()).toEqual(["Numbers"]);
  expect(document.activeElement).toBe(input());
  expect(document.body.textContent).not.toContain("git");
});

test("goes back by the button beside the input, which leaves the keyboard where it is", async () => {
  await chooseHistory("Num");
  const button = backButton();
  if (!button) throw new Error("no button to go back");

  // The page lets no press take the keyboard from the input.
  expect(fireEvent.mouseDown(button)).toBe(false);
  fireEvent.click(button);
  await settle();

  expect(callsOf("leave_clipboard")).toHaveLength(1);
  expect(document.activeElement).toBe(input());
});

test("tells assistive technology of the button only while the launcher is on the screen", async () => {
  await start();
  await turn("clipboard", 1, true);
  expect(backButton()).toBeNull();

  await tell("launcher-shown");
  expect(backButton()).not.toBeNull();
});

test("has no way back from a history that its hotkey opened", async () => {
  await openHistory();

  expect(backButton()).toBeNull();
  await press({ key: "Escape" });
  expect(callsOf("leave_clipboard")).toEqual([]);
});

test("leaves no text in the items once the launcher hides with a history chosen in them", async () => {
  await chooseHistory("Num");

  await tell("launcher-hidden");
  await turn("items", 2);
  await tell("launcher-shown");

  expect(input().value).toBe("");
  expect(rows()).toEqual(apps);
});

test("does nothing on Escape held down, so that the screen it goes back to stays", async () => {
  await chooseHistory("Num");
  await press({ key: "Escape", repeat: true });
  expect(callsOf("leave_clipboard")).toEqual([]);

  await press({ key: "Escape" });
  await turn("items", 2);
  // The key is still down, and repeats in the input of the items.
  expect(await press({ key: "Escape", repeat: true })).toBe(false);
  expect(callsOf("hide_launcher")).toEqual([]);
  await press({ key: "Escape" });
  expect(callsOf("hide_launcher")).toHaveLength(1);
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

  expect(last("resize_launcher")).toEqual({ height: 140, below: 0 });
  expect(callsOf("resize_launcher")).toHaveLength(1);
  expect(screen.queryAllByRole("option")).toHaveLength(3);
  expect(before).toContain("金曜");

  // The items are the new ones once the page turns back.
  await turn("items", 2);
  expect(last("launcher_turned")).toEqual({ round: 2, height: 100, below: 0 });
  expect(rows()).toEqual(["Numbers"]);
});

// Has the actions of the items below the launcher, 100 high and 8 under it.
async function openItemActions() {
  await start();
  await tell("launcher-shown");
  vi.mocked(Element.prototype.getBoundingClientRect).mockImplementation(function (this: Element) {
    if (this.classList.contains("actions")) return DOMRect.fromRect({ y: 148, height: 100 });
    return DOMRect.fromRect({ height: this.querySelector(".clipboard") ? HEIGHT : 140 });
  });
  await press(COMMAND_K);
  expect(last("resize_launcher")).toEqual({ height: 140, below: 109 });
}

test.each(["clipboard", "uninstall"] as const)(
  "has no room left below the launcher before it draws another screen: %s",
  async (to) => {
    await openItemActions();
    const release = hold("resize_launcher");

    // Its hotkey opens the history over the actions, and an action asks to uninstall.
    await turn(to, 1, to === "uninstall");
    expect(last("resize_launcher")).toEqual({ height: 140, below: 0 });
    expect(actions()).toEqual([]);
    expect(input().placeholder).toBe("検索");
    expect(callsOf("launcher_turned")).toEqual([]);

    await release();
    expect(last("launcher_turned")).toMatchObject({ round: 1, below: 0 });
  },
);

test("runs nothing with a key pressed while the window gives up the room for the actions", async () => {
  await openItemActions();
  const release = hold("resize_launcher");
  await turn("uninstall", 1, true);

  await press({ key: "Enter" });
  await press(COMMAND_K);
  await release();
  await turn("items", 2);

  expect(callsOf("run_item")).toEqual([]);
  expect(actions()).toEqual([]);
  // The keys do what they are for again.
  await press({ key: "Enter" });
  expect(callsOf("run_item")).toHaveLength(1);
});

test("keeps the room for the actions when a turn is called off before it", async () => {
  await openItemActions();
  hold("first_clips");
  await turn("clipboard", 1);
  await turn("items", 2);

  expect(actions()).not.toEqual([]);
  expect(last("launcher_turned")).toEqual({ round: 2, height: 140, below: 109 });
});

test.each([
  ["clipboard", "first_clips"],
  ["uninstall", "read_uninstall"],
] as const)(
  "leaves the items as they are when a turn that was called off has what it waited for: %s",
  async (to, command) => {
    await openItemActions();
    const release = hold(command);
    await turn(to, 1);
    await turn("items", 2);

    await release();

    expect(actions()).not.toEqual([]);
    expect(callsOf("launcher_turned")).toEqual([{ round: 2, height: 140, below: 109 }]);
  },
);

test.each(["clipboard", "uninstall"] as const)(
  "does not turn once it was called off while the window gave up the room for the actions: %s",
  async (to) => {
    await openItemActions();
    const release = hold("resize_launcher");
    await turn(to, 1);
    await turn("items", 2);

    await release();

    expect(input().placeholder).toBe("検索");
    expect(screen.queryByRole("group")).toBeNull();
    expect(callsOf("launcher_turned").map(({ round }) => round)).toEqual([2]);
  },
);

test("leaves the size of the items to the turn back to them, and sizes the window from then on", async () => {
  await openHistory();
  apps = ["Numbers"];
  await tell("items-changed");
  expect(callsOf("resize_launcher")).toHaveLength(1);

  await turn("items", 2);
  expect(last("launcher_turned")).toEqual({ round: 2, height: 100, below: 0 });
  expect(callsOf("resize_launcher")).toHaveLength(1);

  apps = ["Numbers", "カレンダー", "メモ"];
  await tell("items-changed");
  expect(callsOf("resize_launcher").slice(1)).toEqual([{ height: 180, below: 0 }]);
});

test("shows what Enter does with a clip, and does it on a click", async () => {
  await openHistory();
  const paste = () => screen.queryByRole("button", { name: /貼り付け/ });
  await press(COMMAND_K);
  expect(paste()).toBeNull();
  await press({ key: "Escape" });

  fireEvent.click(paste()!);
  await settle();

  expect(taken()).toEqual([{ id: 3, how: "paste" }]);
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

test("tells assistive technology which list the input has, and of none where nothing is listed", async () => {
  await start();
  await turn("clipboard", 1);
  expect(input().getAttribute("aria-expanded")).toBe("false");

  await tell("launcher-shown");
  expect(input().getAttribute("aria-expanded")).toBe("true");
  expect(input().getAttribute("aria-controls")).toBe(screen.getByRole("listbox").id);

  await type("ない");
  expect(input().getAttribute("aria-expanded")).toBe("false");
  expect(input().hasAttribute("aria-controls")).toBe(false);
});

test("has the keyboard in the input of the history each time the launcher shows with it", async () => {
  await openHistory();
  input().blur();

  await tell("launcher-shown");

  expect(document.activeElement).toBe(input());
});

test("shows without the history when it takes long to read, and lists it once it is read", async () => {
  state = "reading";
  await openHistory();
  expect(callsOf("launcher_turned")).toHaveLength(1);
  expect(rows()).toEqual([]);
  expect(said()).toBe("");

  state = "read";
  await tell("clips-changed");

  expect(rows()).toHaveLength(3);
  expect(whole()).toBe(texts[0]);
});

test("lists a history that was read while the page turned", async () => {
  state = "reading";
  await start();
  const release = hold("first_clips");
  await turn("clipboard", 1);
  state = "read";
  await tell("clips-changed");
  await release();

  await tell("launcher-shown");
  expect(rows()).toHaveLength(3);
});

// ---- The list and the whole

test("says so in few words when there is nothing to show", async () => {
  history = [];
  await openHistory();
  expect(said()).toBe("履歴はありません");
  await press(COMMAND_K);
  await press(COMMAND_X);
  expect(actions()).toEqual([]);
  expect(deleted()).toEqual([]);
});

test("says so when nothing is found, or the history cannot be opened", async () => {
  await openHistory();
  await type("領収書");
  expect(said()).toBe("見つかりません");

  state = "failed";
  await type("");
  expect(said()).toBe("履歴を開けません");
});

test("has macOS announce it a moment after the last letter, unless a clip is found meanwhile", async () => {
  await openHistory();
  await type("領収");
  await pass(1000);
  await type("領収書");
  await pass(1399);
  expect(announced()).toEqual([]);
  await pass(1);
  expect(announced()).toEqual(["見つかりません"]);

  await type("領収");
  await pass(1000);
  await type("");
  await pass(10_000);
  expect(announced()).toHaveLength(1);
});

test("has macOS announce an empty history once it is on the screen, and not once it is hidden", async () => {
  history = [];
  await start();
  await turn("clipboard", 1);
  await pass(10_000);
  expect(announced()).toEqual([]);

  await tell("launcher-shown");
  await pass(1000);
  await tell("launcher-hidden");
  await pass(10_000);
  expect(announced()).toEqual([]);

  await turn("clipboard", 2);
  await tell("launcher-shown");
  await pass(1400);
  expect(announced()).toEqual(["履歴はありません"]);
});

test("has macOS announce that the history cannot be opened", async () => {
  state = "failed";
  await openHistory();
  await pass(1400);
  expect(announced()).toEqual(["履歴を開けません"]);
});

test("has macOS announce nothing while an input method composes, until it is done", async () => {
  await openHistory();
  fireEvent.compositionStart(input());
  await type("領収書");
  await pass(10_000);
  expect(announced()).toEqual([]);

  await act(async () => void fireEvent.compositionEnd(input()));
  await pass(1400);
  expect(announced()).toEqual(["見つかりません"]);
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

test("keeps the whole of the selected clip when that of the one before is read late", async () => {
  await openHistory();
  const release = hold("read_clip");
  await press({ key: "ArrowDown" });
  held.clear();
  await press({ key: "ArrowDown" });
  expect(whole()).toBe(texts[2]);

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

test("selects a row above the selected one that is clicked", async () => {
  await openHistory();
  await press({ key: "ArrowDown" });
  await press({ key: "ArrowDown" });

  fireEvent.click(screen.getAllByRole("option")[1]);

  expect(selected()).toBe("git fetch origin main");
});

test("keeps the keys it does something with from the input", async () => {
  await openHistory();
  for (const key of [{ key: "ArrowDown" }, { key: "ArrowUp" }, PASTE, COPY, { key: "Escape" }]) {
    expect(await press(key)).toBe(false);
  }
  expect(await press({ ...COMMAND_K, repeat: true })).toBe(false);
  expect(actions()).toEqual([]);
  expect(await press(COMMAND_K)).toBe(false);
  expect(actions()).not.toEqual([]);
});

test("lights the row under the pointer until a key is pressed, and has the actions over the list", async () => {
  await openHistory();
  const lit = () => document.querySelector(".clipboard")?.hasAttribute("data-pointer");
  const place = () => document.querySelector(".clipboard")?.getAttribute("data-actions");
  fireEvent.mouseMove(document.body, { movementX: 1 });
  expect(lit()).toBe(true);

  await press({ key: "ArrowDown" });
  expect(lit()).toBe(false);

  expect(place()).toBeNull();
  await press(COMMAND_K);
  expect(place()).toBe("over");
});

// ---- Taking a clip out of it

const PASTE = { key: "Enter" };
const PASTE_TEXT_ALONE = { key: "Enter", shiftKey: true };
const COPY = { key: "Enter", metaKey: true };

test("takes the selected clip by Enter, with what is held saying how", async () => {
  await openHistory();
  await press({ key: "ArrowDown" });

  await press(PASTE);
  await press(PASTE_TEXT_ALONE);
  await press(COPY);

  expect(taken()).toEqual([
    { id: 2, how: "paste" },
    { id: 2, how: "pasteTextAlone" },
    { id: 2, how: "copy" },
  ]);
  // Rust hides the launcher once it has read the clip.
  expect(callsOf("run_item")).toEqual([]);
  expect(callsOf("hide_launcher")).toEqual([]);
  expect(rows()).toHaveLength(3);
});

test("takes a clip once however long a key is held", async () => {
  await openHistory();
  for (const key of [PASTE, PASTE_TEXT_ALONE, COPY]) {
    await press(key);
    await press({ ...key, repeat: true });
  }

  expect(taken()).toHaveLength(3);
});

test("takes nothing where nothing is selected", async () => {
  await openHistory();
  await type("領収書");
  await press(PASTE);

  expect(taken()).toEqual([]);
});

test("does nothing on Enter again while a clip is read, and can take one after", async () => {
  await openHistory();
  const release = hold("take_clip");
  await press(PASTE);
  await press(PASTE);
  await press({ key: "Shift", shiftKey: true });
  await press(PASTE_TEXT_ALONE);
  expect(taken()).toHaveLength(1);
  expect(callsOf("stop_taking")).toEqual([]);

  await release();
  await press(PASTE);
  expect(taken()).toHaveLength(2);
});

test("takes a clip no more once the user does something else while it is read", async () => {
  await openHistory();
  const ways = [
    () => press({ key: "ArrowDown" }),
    () => type("件"),
    async () => void fireEvent.click(screen.getAllByRole("option")[0]),
    async () => void fireEvent.click(screen.getByRole("button", { name: /アクション/ })),
  ];
  const release = hold("take_clip");
  for (const [index, leave] of ways.entries()) {
    await press(PASTE);
    expect(taken()).toHaveLength(index + 1);
    await leave();
    expect(callsOf("stop_taking")).toHaveLength(index + 1);
  }

  // What was left does not hold up the next, nor end it.
  await press({ key: "Escape" });
  await press(PASTE);
  await release();
  expect(taken()).toHaveLength(ways.length + 1);
  expect(callsOf("stop_taking")).toHaveLength(ways.length);
});

test("stays as it is when nothing comes of taking a clip", async () => {
  await openHistory();
  failing.add("take_clip");
  await press(PASTE);

  failing.clear();
  await press(PASTE);
  expect(taken()).toHaveLength(2);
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

test("ignores what an earlier text finds when that comes after what the latest does", async () => {
  await openHistory();
  const release = hold("search_clips");
  await type("git");
  held.clear();
  await type("件");
  expect(rows()).toEqual(["見積の件です"]);

  await release();

  expect(rows()).toEqual(["見積の件です"]);
});

test("marks what was found in the parts of a long text that WebKit lays out", async () => {
  history = [copied(1, `見積\n${"行\n".repeat(200)}見積`)];
  await openHistory();
  await type("見積");
  history[0].whole = {
    kind: "text",
    text: history[0].text,
    marks: [0, history[0].text.length - 2].map((start) => ({ start, end: start + 2 })),
  };
  await tell("clips-changed");
  const parts = document.querySelectorAll(".part");
  const marks = () => Array.from(parts, (part) => part.querySelectorAll("mark").length);
  const lay = (part: Element, skipped: boolean) =>
    act(async () => {
      const event = new Event("contentvisibilityautostatechange");
      part.dispatchEvent(Object.assign(event, { skipped }));
    });
  expect(parts.length).toBeGreaterThan(2);
  expect(marks().slice(0, 1)).toEqual([1]);
  expect(marks().slice(-1)).toEqual([0]);

  await lay(parts[parts.length - 1], false);
  expect(marks().slice(-1)).toEqual([1]);

  await lay(parts[parts.length - 1], true);
  expect(marks().slice(-1)).toEqual([0]);
  expect(whole()).toBe(history[0].text);
});

test("stays on the selected clip when something is copied", async () => {
  await openHistory();
  await pass(500);
  history = [copied(4, "いまコピーした", -500), ...history];

  await tell("clips-changed");

  expect(rows()).toHaveLength(4);
  expect(selected()).toBe("金曜の定例は 15 時から");
});

test("selects what was copied just before it was opened, once that is kept", async () => {
  await openHistory();
  await pass(500);
  history = [copied(4, "直前にコピーした", 10), ...history];

  await tell("clips-changed");

  expect(selected()).toBe("直前にコピーした");
  expect(whole()).toBe("直前にコピーした");
});

test.each<[string, () => unknown]>([
  ["a key is pressed", () => press({ key: "Shift" })],
  ["the list is scrolled", () => fireEvent.scroll(screen.getByRole("listbox").parentElement!)],
  ["a clip is clicked", () => fireEvent.click(screen.getAllByRole("option")[0])],
  ["the whole is scrolled", () => fireEvent.wheel(screen.getByRole("region"))],
  ["the whole is pressed", () => fireEvent.pointerDown(screen.getByRole("region"))],
  [
    "the actions are opened",
    () => fireEvent.click(screen.getByRole("button", { name: /アクション/ })),
  ],
])("leaves the selection to the user once %s", async (_what, act) => {
  await openHistory();
  await act();
  history = [copied(4, "直前にコピーした", 10), ...history];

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

test("scrolls what is only wider than its window to the side", async () => {
  await openHistory();
  const region = screen.getByRole("region");
  const sizes = { clientHeight: 200, scrollHeight: 200, clientWidth: 400, scrollWidth: 1200 };
  for (const [name, size] of Object.entries(sizes)) {
    vi.spyOn(region, name as keyof typeof sizes, "get").mockReturnValue(size);
  }
  const scrolled: unknown[] = [];
  region.scrollBy = (...by: unknown[]) => void scrolled.push(by);

  await press({ key: "PageDown" });
  await press({ key: "PageUp" });

  expect(scrolled).toEqual([
    [360, 0],
    [-360, 0],
  ]);
});

test("hides on Escape", async () => {
  await openHistory();
  await press({ key: "Escape" });

  expect(callsOf("hide_launcher")).toHaveLength(1);
});

test("leaves the keys to an input method while it composes", async () => {
  await openHistory();
  for (const key of [
    PASTE,
    PASTE_TEXT_ALONE,
    COPY,
    { key: "Escape" },
    { key: "ArrowDown" },
    COMMAND_K,
    COMMAND_X,
  ]) {
    expect(await press({ ...key, isComposing: true })).toBe(true);
    expect(await press({ ...key, keyCode: 229 })).toBe(true);
  }

  expect(callsOf("hide_launcher")).toEqual([]);
  expect(taken()).toEqual([]);
  expect(deleted()).toEqual([]);
  expect(actions()).toEqual([]);
  expect(selected()).toBe("金曜の定例は 15 時から");
});

// ---- Images and files

// Until a clip was selected this long nobody looks for its files.
const REST = 150;

const inRow = () => document.querySelector<HTMLImageElement>(".hit-picture img")?.src;
const inWhole = () =>
  Array.from(document.querySelectorAll<HTMLImageElement>(".whole img")).map((image) => image.src);

// The page has asked for its pictures, and they come.
async function load() {
  await act(async () => {
    document.querySelectorAll("img").forEach((image) => fireEvent.load(image));
  });
  await settle();
}

test("shows an image small in its row with its size, and larger beside the list", async () => {
  history = [images(5, picture(7)), copied(4, "text")];
  await openHistory();

  expect(rows()).toEqual(["1512 × 982", "text"]);
  expect(inRow()).toBe("clipboard://localhost/image/7");
  expect(inWhole()).toEqual(["clipboard://localhost/image/7"]);

  await press({ key: "ArrowDown" });
  expect(whole()).toBe("text");
  expect(inWhole()).toEqual([]);
});

test("shows one of the images copied at once in the row, and all of them beside the list", async () => {
  history = [images(5, picture(7), picture(8), picture(9))];
  await openHistory();

  expect(rows()).toEqual(["1512 × 982 ほか 2 件"]);
  expect(inWhole()).toHaveLength(3);
});

test("shows an image as large as it fits, and smaller where another follows it", async () => {
  history = [images(5, picture(7)), images(4, picture(8), picture(9))];
  await openHistory();
  const sizes = () =>
    Array.from(document.querySelectorAll<HTMLElement>(".picture"), ({ style }) => [
      style.width,
      style.aspectRatio,
    ]);
  expect(sizes()).toEqual([["388px", "388 / 252"]]);

  await press({ key: "ArrowDown" });
  expect(sizes()).toEqual([
    ["326px", "326 / 212"],
    ["326px", "326 / 212"],
  ]);
});

test("begins at the start of images when one of them is wider than its window", async () => {
  history = [images(5, picture(7), picture(8, 4000, 100)), images(4, picture(9))];
  await openHistory();
  const isWide = () => document.querySelector(".pictures")?.classList.contains("wide");
  expect(isWide()).toBe(true);

  await press({ key: "ArrowDown" });
  expect(isWide()).toBe(false);
});

test("has a frame in the place of an image until its picture is made", async () => {
  history = [images(5, picture(null))];
  await openHistory();
  const frame = () => document.querySelector<HTMLElement>(".picture");
  const size = frame()?.style.cssText;

  expect(rows()).toEqual(["1512 × 982"]);
  expect(document.querySelectorAll(".without-picture")).toHaveLength(2);

  history = [images(5, picture(7))];
  await tell("clips-changed");

  expect(inRow()).toBe("clipboard://localhost/image/7");
  expect(inWhole()).toHaveLength(1);
  expect(document.querySelectorAll(".without-picture")).toHaveLength(0);
  expect(frame()?.style.cssText).toBe(size);
});

test("has the picture of an image that was made while the page turned", async () => {
  history = [images(5, picture(null))];
  await start();
  const release = hold("read_clip");
  await turn("clipboard", 1);

  history = [images(5, picture(7))];
  await tell("clips-changed");
  await release();

  expect(inRow()).toBe("clipboard://localhost/image/7");
  expect(inWhole()).toEqual(["clipboard://localhost/image/7"]);
});

test("has the frame again when the picture cannot be shown", async () => {
  history = [images(5, picture(7))];
  await openHistory();

  await act(async () => {
    document.querySelectorAll("img").forEach((image) => fireEvent.error(image));
  });

  expect(document.querySelectorAll(".without-picture")).toHaveLength(2);
});

test("shows no image of a clip that the selection has left", async () => {
  history = [images(5, picture(7)), images(4, picture(8)), images(3, picture(9))];
  await openHistory();
  const release = hold("read_clip");

  await press({ key: "ArrowDown" });
  expect(inWhole()).toEqual([]);
  await press({ key: "ArrowDown" });
  expect(inWhole()).toEqual([]);

  await release();
  expect(inWhole()).toEqual(["clipboard://localhost/image/9"]);
});

test("says that it has turned once the pictures are there, and does not wait long for them", async () => {
  history = [images(5, picture(7))];
  await start();
  await turn("clipboard", 1);
  expect(callsOf("launcher_turned")).toEqual([]);

  await load();
  expect(callsOf("launcher_turned")).toEqual([{ round: 1, height: HEIGHT, below: 0 }]);

  await turn("items", 2);
  await turn("clipboard", 3);
  expect(callsOf("launcher_turned")).toHaveLength(2);
  await pass(100);
  expect(last("launcher_turned")).toEqual({ round: 3, height: HEIGHT, below: 0 });
});

test("shows a file with its icon and the folder it was in", async () => {
  history = [files(5, "見積書.pdf")];
  places.set(5, [{ name: "見積書.pdf", folder: "~/Desktop" }]);
  await openHistory();

  expect(rows()).toEqual(["見積書.pdf"]);
  expect(whole()).toBe("見積書.pdf~/Desktop");
  await pass(REST);
  expect(callsOf("find_files")).toEqual([{ id: 5 }]);
  expect(whole()).toBe("見積書.pdf~/Desktop");
});

test("shows where a file is now, by the name it has now", async () => {
  history = [files(5, "見積書.pdf")];
  places.set(5, [{ name: "見積書 2.pdf", folder: "~/Documents/見積" }]);
  await openHistory();

  await pass(REST);
  expect(whole()).toBe("見積書 2.pdf~/Documents/見積");
});

test("says that a file is gone, and makes its row faint", async () => {
  history = [files(5, "議事録.pdf"), copied(4, "text")];
  places.set(5, [null]);
  await openHistory();
  expect(rows()).toEqual(["議事録.pdf", "text"]);
  expect(document.querySelectorAll(".hit .gone, .hit-others")).toHaveLength(0);

  await pass(REST);
  expect(whole()).toBe("ファイルがありません~/Desktop");
  expect(rows()).toEqual(["議事録.pdfファイルがありません", "text"]);

  // It stays so once another is selected.
  await press({ key: "ArrowDown" });
  expect(document.querySelectorAll(".hit .gone")).toHaveLength(1);
});

test("lists the files copied at once, and makes the ones that are gone faint", async () => {
  history = [files(5, "a.pdf", "b.pdf", "c.pdf")];
  places.set(5, [{ name: "a.pdf", folder: "~/Desktop" }, null, { name: "d.pdf", folder: "~" }]);
  await openHistory();

  expect(rows()).toEqual(["a.pdf ほか 2 件"]);
  expect(whole()).toBe("a.pdfb.pdfc.pdf");
  await pass(REST);
  expect(whole()).toBe("a.pdfb.pdfファイルがありませんd.pdf");
  expect(rows()).toEqual(["a.pdf ほか 2 件ないファイルがあります"]);
  expect(document.querySelectorAll(".file.gone")).toHaveLength(1);
});

test("looks for the files of a clip the selection rests on, and of no other", async () => {
  history = [files(5, "a"), files(4, "b"), files(3, "c"), copied(2, "text")];
  places.set(3, [null]);
  await openHistory();
  await pass(REST - 1);
  await press({ key: "ArrowDown" });
  await pass(REST - 1);
  await press({ key: "ArrowDown" });

  await pass(REST);
  expect(whole()).toContain("ファイルがありません");

  expect(callsOf("find_files")).toEqual([{ id: 3 }]);
});

test("leaves a file where it was when nobody can tell where it is", async () => {
  history = [files(5, "a.pdf")];
  failing.add("find_files");
  await openHistory();

  await pass(REST);
  expect(callsOf("find_files")).toHaveLength(1);
  expect(whole()).toBe("a.pdf~/Desktop");
});

// ---- The actions

test("opens the actions on Command+K, with the first chosen", async () => {
  await openHistory();
  await press(COMMAND_K);

  expect(actions()).toEqual(["貼り付け ↵", "コピー ⌘↵", "削除 ⌘X", "すべて削除…"]);
  expect(chosen()).toBe("貼り付け ↵");
});

test("draws the actions that delete as such, and the first of them apart from the others", async () => {
  await openHistory();
  await openActionsAt("すべて削除…");
  expect(drawn("danger")).toEqual(["削除", "すべて削除…"]);
  expect(drawn("apart")).toEqual(["削除"]);

  await press({ key: "Enter" });
  expect(drawn("danger")).toEqual(["すべて削除"]);
});

test("offers to paste the text alone only of a text with styles", async () => {
  history[1].styled = true;
  await openHistory();
  await press({ key: "ArrowDown" });
  await press(COMMAND_K);

  expect(actions()).toEqual([
    "貼り付け ↵",
    "文字だけ貼り付け ⇧↵",
    "コピー ⌘↵",
    "削除 ⌘X",
    "すべて削除…",
  ]);
  expect(screen.queryAllByRole("menuitem").map(heard)).toEqual([
    "貼り付け リターン",
    "文字だけ貼り付け シフト リターン",
    "コピー コマンド リターン",
    "削除 コマンド X",
    "すべて削除…",
  ]);
});

test("takes the clip with the actions, by Enter on one, by its key or by a click", async () => {
  history[0].styled = true;
  await openHistory();
  const ways: [() => Promise<unknown>, string][] = [
    [() => press(PASTE), "paste"],
    [() => press(PASTE_TEXT_ALONE), "pasteTextAlone"],
    [() => press(COPY), "copy"],
    [
      async () => {
        await press({ key: "ArrowDown" });
        await press(PASTE);
      },
      "pasteTextAlone",
    ],
    [async () => void fireEvent.click(screen.getByText("コピー")), "copy"],
  ];
  for (const [take, how] of ways) {
    await press(COMMAND_K);
    await take();
    await settle();
    expect(last("take_clip")).toEqual({ id: 3, how });
    expect(actions()).toEqual([]);
    expect(document.activeElement).toBe(input());
  }
  expect(callsOf("stop_taking")).toEqual([]);
});

test("deletes nothing by the keys that take a clip while deleting is chosen", async () => {
  await openHistory();
  for (const key of [PASTE_TEXT_ALONE, COPY]) {
    await openActionsAt("削除");
    await press(key);
    await press({ key: "Escape" });
  }

  expect(deleted()).toEqual([]);
  expect(taken()).toEqual([{ id: 3, how: "copy" }]);
});

test("deletes the selected clip with the actions, by Enter or a click", async () => {
  await openHistory();
  await press({ key: "ArrowDown" });
  await openActionsAt("削除");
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
  expect(chosen()).toBe("貼り付け ↵");
  await press({ key: "ArrowDown" });
  await press({ key: "ArrowDown" });
  await press({ key: "n", ctrlKey: true });
  await press({ key: "n", ctrlKey: true });
  expect(chosen()).toBe("すべて削除…");
  await press({ key: "p", ctrlKey: true });
  expect(chosen()).toBe("削除 ⌘X");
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
    expect(actions()).toHaveLength(4);
    await close();
    await settle();
    expect(actions()).toEqual([]);
    expect(document.activeElement).toBe(input());
  }

  expect(callsOf("hide_launcher")).toEqual([]);
  expect(rows()).toHaveLength(3);
});

test("only closes the actions on a press on another clip", async () => {
  await openHistory();
  const second = screen.getAllByRole("option")[1];
  for (const [open, clip] of [
    [true, "金曜の定例は 15 時から"],
    [false, "git fetch origin main"],
  ] as const) {
    if (open) await press(COMMAND_K);
    fireEvent.mouseDown(second);
    fireEvent.click(second);
    await settle();
    expect(actions()).toEqual([]);
    expect(selected()).toBe(clip);
  }
});

test("opens and closes the actions with their button", async () => {
  await openHistory();
  const button = screen.getByRole("button", { name: /アクション/ });
  for (const count of [4, 0]) {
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
  expect(actions()).toHaveLength(4);
  await press({ key: "Enter", repeat: true });
  await press({ ...COPY, repeat: true });
  expect(taken()).toEqual([]);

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

test("keeps what is typed while everything is deleted", async () => {
  await openHistory();
  await type("git");
  await openActionsAt("すべて削除…");
  await press({ key: "Enter" });
  await press({ key: "ArrowDown" });
  const release = hold("delete_all_clips");
  await press({ key: "Enter" });
  await type("件");

  await release();

  expect(input().value).toBe("件");
  expect(said()).toBe("履歴はありません");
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
  await openActionsAt("すべて削除…");
  await press({ key: "Enter" });

  expect(screen.getByRole("menu", { name: "3 件の履歴をすべて削除しますか？" })).toBeDefined();
  expect(actions()).toEqual(["すべて削除", "キャンセル"]);

  // Nothing is chosen yet, and the key that deletes one deletes nothing.
  await press({ key: "Enter" });
  await press(COPY);
  await press(COMMAND_X);
  expect(callsOf("delete_all_clips")).toEqual([]);
  expect(taken()).toEqual([]);
  expect(deleted()).toEqual([]);

  await press({ key: "ArrowDown" });
  await press({ key: "Enter" });
  expect(callsOf("delete_all_clips")).toHaveLength(1);
  expect(input().value).toBe("");
  expect(said()).toBe("履歴はありません");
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
  for (const goBack of ways) {
    await openActionsAt("すべて削除…");
    await press({ key: "Enter" });
    await goBack();
    expect(actions()).toEqual(["貼り付け ↵", "コピー ⌘↵", "削除 ⌘X", "すべて削除…"]);
    expect(chosen()).toBe("貼り付け ↵");
    await press({ key: "Escape" });
  }
  expect(callsOf("delete_all_clips")).toEqual([]);
});
