import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, configure, fireEvent, render, screen } from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeEach, describe, expect, onTestFinished, test, vi } from "vitest";

import config from "../../src-tauri/tauri.conf.json";
import { heard, seen } from "../testing";
import type { Calculation } from "./backend";
import Launcher from "./Launcher";
import { PADDING_TOP, ROW_HEIGHT } from "./list";

import style from "./style.css?raw";

// The page keeps its list from assistive technology while the launcher is
// hidden, as it is from the start. A test looks at the list all the same.
configure({ defaultHidden: true });

type Hit = {
  id: string;
  name: string;
  icon: string;
  place: string | null;
  inside: boolean;
  lacksPermission?: boolean;
  opens?: boolean;
  hotkey?: string | null;
};
type Call = { command: string; args: Record<string, unknown> };

// An app says nothing of where it is.
const alone = { place: null, inside: false };
const notes: Hit = {
  name: "メモ",
  id: "app:/System/Applications/Notes.app",
  icon: "icon://localhost/%2FSystem%2FApplications%2FNotes%2Eapp?v=1",
  ...alone,
};
const numbers: Hit = {
  name: "Numbers",
  id: "app:/Applications/Numbers.app",
  icon: "icon://localhost/%2FApplications%2FNumbers%2Eapp?v=2",
  ...alone,
};
const nova: Hit = {
  name: "Nova",
  id: "app:/Applications/Nova.app",
  icon: "icon://localhost/%2FApplications%2FNova%2Eapp?v=3",
  ...alone,
};
const calendar: Hit = {
  name: "カレンダー",
  id: "app:/System/Applications/Calendar.app",
  icon: "icon://localhost/%2FSystem%2FApplications%2FCalendar%2Eapp?v=4",
  ...alone,
};
const displays: Hit = {
  name: "ディスプレイ",
  id: "setting:displays",
  icon: "icon://localhost/displays",
  place: "システム設定",
  inside: false,
};
const nightShift: Hit = {
  name: "Night Shift",
  id: "setting:displays?night/Night Shift",
  icon: "icon://localhost/displays",
  place: "システム設定 › ディスプレイ",
  inside: true,
};
const log: Hit = {
  name: "ログの書き出し",
  id: "command:log",
  icon: "/log.svg",
  place: "Hako",
  inside: false,
  opens: false,
};
const history: Hit = {
  name: "クリップボード履歴",
  id: "command:clipboard-history",
  icon: "/clipboard-history.svg",
  place: "Hako",
  inside: false,
  hotkey: "⇧ ⌘ V",
};
// An item as Rust gives it: it opens and has no hotkey unless it says otherwise, and only
// apps have actions.
function whole(hit: Hit) {
  const hasActions = hit.id.startsWith("app:");
  return { opens: true, lacksPermission: false, hasActions, hotkey: null, ...hit };
}
// What Rust lists for an empty input: every app, the ones used lately first.
const everyApp: Hit[] = [numbers, calendar, notes, nova];
const everyName = ["Numbers", "カレンダー", "メモ", "Nova"];
// App 01 to App 30: more apps than the seven the list shows at once.
const many: Hit[] = Array.from({ length: 30 }, (_, index) => {
  const name = `App ${String(index + 1).padStart(2, "0")}`;
  return {
    id: `app:/Applications/${name}.app`,
    name,
    icon: `icon://localhost/${index + 1}`,
    ...alone,
  };
});

let calls: Call[];
let commands: string[];
// What search_items answers. A test can hand back a promise to decide when the
// answer arrives.
let answer: (query: string) => Hit[] | Promise<Hit[]>;
// What search_items says the text is as a calculation.
let calculation: (query: string) => Calculation;
// Whether every kind of item had been listed, which search_items says with
// each answer.
let complete: boolean;
// What item_actions answers. A test can hand back a promise to decide when.
let actions: (id: string) => string[] | Promise<string[]>;
// What take_answer answers, once the answer is taken.
let taking: () => Promise<void> | void;

// Each test gets a fresh mock. The previous one is left in place rather than
// cleared, because the component stops listening through it after unmount.
beforeEach(() => {
  calls = [];
  commands = [];
  answer = (query) => (query.trim() === "" ? everyApp : [notes, numbers, nova]);
  calculation = () => ({ state: "other" });
  complete = true;
  actions = () => ["quit", "forceQuit"];
  taking = () => {};
  mockIPC(
    (command, args) => {
      calls.push({ command, args: args as Record<string, unknown> });
      commands.push(command);
      if (command === "search_items") {
        const { query } = args as { query: string };
        const said = { complete, calculation: calculation(query) };
        return Promise.resolve(answer(query)).then((hits) => ({ hits: hits.map(whole), ...said }));
      }
      if (command === "take_answer") return taking();
      if (command === "item_actions") {
        return Promise.resolve(actions((args as { id: string }).id)).then((all) =>
          all.map((action) => ({ action, permitted: true })),
        );
      }
    },
    { shouldMockEvents: true },
  );

  // jsdom lays nothing out, so the launcher measures as the input, 60 high,
  // and 40 more for each app listed, up to the seven the list shows at once, or
  // for the line that says nothing is found.
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const rows = this.querySelectorAll('[role="option"], .nothing-found').length;
    return DOMRect.fromRect({ width: 720, height: 60 + 40 * Math.min(rows, 7) });
  });
});

// Shows the launcher's page and waits for its list for an empty input, which
// it asks for once it listens to Rust.
async function start() {
  render(<Launcher />);
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

function searchInput(): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("combobox");
}

async function type(text: string) {
  await act(async () => {
    fireEvent.change(searchInput(), { target: { value: text } });
  });
}

// Fires a key on the input and says whether the page let the browser act on it.
function press(init: KeyboardEventInit & { keyCode?: number }): boolean {
  return fireEvent.keyDown(searchInput(), init);
}

function listed(): string[] {
  return screen.queryAllByRole("option").map((option) => option.textContent ?? "");
}

function selected(): string | undefined {
  return screen
    .queryAllByRole("option")
    .find((option) => option.getAttribute("aria-selected") === "true")?.textContent;
}

// What the input tells assistive technology is selected: the text of the row
// it points at, which has to be one that assistive technology can read.
function pointedAt(): string | undefined {
  const id = searchInput().getAttribute("aria-activedescendant");
  if (id === null) return undefined;
  const row = document.getElementById(id);
  expect(screen.queryAllByRole("option", { hidden: false })).toContain(row);
  return row?.textContent;
}

// What the page shows in the place of its list, which assistive technology can read there.
function told(): string {
  return screen.queryByText("見つかりません", { ignore: "[aria-hidden] *" })?.textContent ?? "";
}

// What Rust was asked to have macOS announce.
function announced(): unknown[] {
  return callsOf("announce").map(({ args }) => args.text);
}

async function pass(milliseconds: number) {
  await act(() => vi.advanceTimersByTimeAsync(milliseconds));
}

function callsOf(command: string): Call[] {
  return calls.filter((call) => call.command === command);
}

// What the page asked of Rust besides the list, which it asks for from the
// start.
function asked(): string[] {
  return commands.filter((command) => command !== "search_items");
}

// What the page searched for, in order.
function queries(): unknown[] {
  return callsOf("search_items").map((call) => call.args.query);
}

async function hide() {
  await act(async () => {
    await emit("launcher-hidden");
  });
}

async function show() {
  await act(async () => {
    await emit("launcher-shown");
  });
}

async function itemsChanged() {
  await act(async () => {
    await emit("items-changed");
  });
}

async function draw() {
  await act(async () => {
    await emit("launcher-draw");
  });
}

// Presses ctrl+n as many times.
function down(times: number) {
  for (let i = 0; i < times; i++) press({ key: "n", ctrlKey: true });
}

// What scrolls the apps.
function list(): HTMLElement {
  const scroller = screen.getByRole("listbox").parentElement;
  if (!scroller) throw new Error("the list is not in the page");
  return scroller;
}

// Scrolls the list as a wheel or a drag does: the list is already there when
// the page hears of it.
function scrollByHand(top: number) {
  list().scrollTop = top;
  fireEvent.scroll(list());
}

// Collects each place the page scrolls the list to from here on.
function placements(): number[] {
  const element = list();
  const tops: number[] = [];
  let current = element.scrollTop;
  Object.defineProperty(element, "scrollTop", {
    configurable: true,
    get: () => current,
    set: (top: number) => {
      tops.push(top);
      current = top;
    },
  });
  return tops;
}

test("shows the search input", () => {
  render(<Launcher />);

  expect(searchInput().placeholder).toBe("検索");
});

test("names the search input for assistive technology", () => {
  render(<Launcher />);

  expect(screen.getByRole("combobox", { name: "検索" })).toBe(searchInput());
});

test("focuses the search input from the start", () => {
  render(<Launcher />);

  expect(document.activeElement).toBe(searchInput());
});

test("takes what is typed as it is, with nothing corrected or filled in", () => {
  render(<Launcher />);

  const input = searchInput();
  expect(input.getAttribute("spellcheck")).toBe("false");
  expect(input.getAttribute("autocorrect")).toBe("off");
  expect(input.getAttribute("autocomplete")).toBe("off");
  expect(input.getAttribute("autocapitalize")).toBe("off");
});

test("lists the apps that match what is typed, with the first one selected", async () => {
  await start();

  await type("n");

  expect(queries()).toEqual(["", "n"]);
  expect(listed()).toEqual(["メモ", "Numbers", "Nova"]);
  expect(selected()).toBe("メモ");
});

test("shows the icon of each app before its name, from the address Rust gave", async () => {
  await start();

  await type("n");

  const icons = screen.getAllByRole("option").map((option) => {
    const icon = option.querySelector("img");
    // The icon comes first in the row, so the names start at the same place.
    expect(option.firstElementChild).toBe(icon);
    return icon?.getAttribute("src");
  });
  expect(icons).toEqual([notes.icon, numbers.icon, nova.icon]);
  expect(listed()).toEqual(["メモ", "Numbers", "Nova"]);
});

test("names each row by its app alone for assistive technology", async () => {
  await start();
  await show();

  await type("n");

  // The icon says nothing the name does not, so it is decoration.
  expect(screen.queryAllByRole("img")).toEqual([]);
  expect(screen.getByRole("option", { name: "メモ", hidden: false })).toBe(
    screen.getAllByRole("option")[0],
  );
});

test("shows where a setting is after its name, and nothing after that of an app", async () => {
  answer = () => [notes, displays, nightShift];
  await start();
  await show();

  await type("n");

  const places = screen
    .getAllByRole("option")
    .map((option) => option.querySelector(".hit-name")?.nextElementSibling?.textContent);
  expect(places).toEqual([undefined, "システム設定", "システム設定 › ディスプレイ"]);
  expect(
    screen.getByRole("option", {
      name: "Night Shift システム設定 › ディスプレイ",
      hidden: false,
    }),
  ).toBe(screen.getAllByRole("option")[2]);
});

test("draws a smaller icon for what is inside a pane, and not for the pane", async () => {
  answer = () => [notes, displays, nightShift];
  await start();

  await type("n");

  const small = screen
    .getAllByRole("option")
    .map((option) => option.querySelector("img")?.classList.contains("inside"));
  expect(small).toEqual([false, false, true]);
});

test("lists every app, with the first one selected, before anything is typed", async () => {
  await start();

  expect(queries()).toEqual([""]);
  expect(listed()).toEqual(everyName);
  expect(selected()).toBe("Numbers");
});

test("lists every app again when the input is emptied", async () => {
  await start();
  await type("n");

  await type("");

  expect(listed()).toEqual(everyName);
  expect(queries()).toEqual(["", "n", ""]);
});

test("lists every app when only spaces are left", async () => {
  await start();
  await type("n");

  await type(" \u3000");

  expect(listed()).toEqual(everyName);
  expect(queries()).toEqual(["", "n", " \u3000"]);
});

test("opens the first app listed on Enter before anything is typed", async () => {
  await start();

  press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: numbers.id } }]);
});

test("moves the selection one app with ctrl+n and ctrl+p, and stops at the ends", async () => {
  await start();
  await type("n");

  const up = press({ key: "p", ctrlKey: true });
  expect(selected()).toBe("メモ");
  const down = press({ key: "n", ctrlKey: true });
  expect(selected()).toBe("Numbers");
  press({ key: "n", ctrlKey: true });
  press({ key: "n", ctrlKey: true });
  expect(selected()).toBe("Nova");
  press({ key: "p", ctrlKey: true });
  expect(selected()).toBe("Numbers");

  // The browser would otherwise move the cursor in the input.
  expect([up, down]).toEqual([false, false]);
});

test("moves the selection one app with the down and up arrows, and stops at the ends", async () => {
  await start();
  await type("n");

  const up = press({ key: "ArrowUp" });
  expect(selected()).toBe("メモ");
  const down = press({ key: "ArrowDown" });
  expect(selected()).toBe("Numbers");
  press({ key: "ArrowDown" });
  press({ key: "ArrowDown" });
  expect(selected()).toBe("Nova");
  press({ key: "ArrowUp" });
  expect(selected()).toBe("Numbers");

  // The browser would otherwise move the cursor in the input.
  expect([up, down]).toEqual([false, false]);
});

test("moves the selection with ctrl+n and ctrl+p while Caps Lock is on", async () => {
  await start();
  await type("n");

  press({ key: "N", ctrlKey: true });
  press({ key: "N", ctrlKey: true });
  press({ key: "P", ctrlKey: true });

  expect(selected()).toBe("Numbers");
});

test.each([
  { name: "ctrl+shift+n", init: { key: "N", ctrlKey: true, shiftKey: true } },
  { name: "ctrl+alt+n", init: { key: "n", ctrlKey: true, altKey: true } },
  { name: "cmd+ctrl+n", init: { key: "n", ctrlKey: true, metaKey: true } },
  { name: "a plain n", init: { key: "n" } },
  { name: "shift+down", init: { key: "ArrowDown", shiftKey: true } },
  { name: "alt+down", init: { key: "ArrowDown", altKey: true } },
  { name: "cmd+down", init: { key: "ArrowDown", metaKey: true } },
  { name: "ctrl+down", init: { key: "ArrowDown", ctrlKey: true } },
  { name: "shift+up", init: { key: "ArrowUp", shiftKey: true } },
  { name: "alt+up", init: { key: "ArrowUp", altKey: true } },
  { name: "cmd+up", init: { key: "ArrowUp", metaKey: true } },
  { name: "ctrl+up", init: { key: "ArrowUp", ctrlKey: true } },
  { name: "Page Down", init: { key: "PageDown" } },
  { name: "Page Up", init: { key: "PageUp" } },
  { name: "End", init: { key: "End" } },
  { name: "Home", init: { key: "Home" } },
])("keeps the selection on $name, and leaves the key to the input", async ({ init }) => {
  await start();
  await type("n");
  // From the middle of the list, so that a move either way shows.
  press({ key: "n", ctrlKey: true });

  expect(press(init)).toBe(true);

  expect(selected()).toBe("Numbers");
});

test("selects the first app again after more is typed", async () => {
  await start();
  await type("n");
  press({ key: "n", ctrlKey: true });

  await type("no");

  expect(selected()).toBe("メモ");
});

test("ignores an answer that comes after the answer to a later query", async () => {
  let answerFirst: (hits: Hit[]) => void = () => {};
  answer = (query) => (query === "n" ? new Promise((resolve) => (answerFirst = resolve)) : [nova]);
  await start();
  await type("n");
  await type("nov");

  await act(async () => answerFirst([notes, numbers]));

  expect(listed()).toEqual(["Nova"]);
});

test("ignores an answer that comes after the input is emptied", async () => {
  let answerFirst: (hits: Hit[]) => void = () => {};
  answer = (query) =>
    query === "n" ? new Promise((resolve) => (answerFirst = resolve)) : everyApp;
  await start();
  await type("n");
  await type("");

  await act(async () => answerFirst([notes, numbers]));

  expect(listed()).toEqual(everyName);
});

test("searches again when the apps change, keeping the selected app", async () => {
  await start();
  await type("n");
  press({ key: "n", ctrlKey: true });
  answer = () => [nova, notes, numbers];

  await itemsChanged();

  expect(queries()).toEqual(["", "n", "n"]);
  expect(listed()).toEqual(["Nova", "メモ", "Numbers"]);
  expect(selected()).toBe("Numbers");
});

test("searches once for each change of the apps after it was taken off the page and put back", async () => {
  // Strict mode does that to every component while Hako is developed.
  render(
    <StrictMode>
      <Launcher />
    </StrictMode>,
  );
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
  expect(queries()).toEqual([""]);

  await itemsChanged();

  expect(queries()).toEqual(["", ""]);
  // It still says it is ready.
  await loadIcons();
  expect(callsOf("launcher_ready")).toHaveLength(1);
});

test("selects the first app when the apps change before more typed text is answered", async () => {
  await start();
  await type("n");
  press({ key: "n", ctrlKey: true });
  let asked = 0;
  // The answer to the typing never arrives: the search after the change
  // replaces it.
  answer = () => (++asked === 1 ? new Promise(() => {}) : [notes, numbers]);
  await type("nu");

  await itemsChanged();

  expect(listed()).toEqual(["メモ", "Numbers"]);
  expect(selected()).toBe("メモ");
});

test("selects the first app when the selected app is gone after the apps change", async () => {
  await start();
  await type("n");
  press({ key: "n", ctrlKey: true });
  answer = () => [nova, notes];

  await itemsChanged();

  expect(selected()).toBe("Nova");
});

test("lists every app again when the apps change while the input is empty, keeping the selected app", async () => {
  await start();
  press({ key: "n", ctrlKey: true });
  answer = () => [nova, calendar, numbers];

  await itemsChanged();

  expect(queries()).toEqual(["", ""]);
  expect(listed()).toEqual(["Nova", "カレンダー", "Numbers"]);
  expect(selected()).toBe("カレンダー");
});

test("keeps the image of a row whose icon has a new address, so that it shows the icon it had until the new one loads", async () => {
  await start();
  const icon = (name: string) =>
    screen.getByRole("option", { name }).querySelector("img") as HTMLImageElement;
  const notesBefore = icon("メモ");
  // The look of the Mac changed for Notes alone: its icon has a new address.
  const restyled: Hit = { ...notes, icon: `${notes.icon}.1` };
  answer = () => [numbers, calendar, restyled, nova];

  await itemsChanged();

  expect(icon("メモ")).toBe(notesBefore);
  expect(icon("メモ").getAttribute("src")).toBe(restyled.icon);
});

test("opens the selected app on Enter", async () => {
  await start();
  await type("n");
  press({ key: "n", ctrlKey: true });

  press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: numbers.id } }]);
});

test("opens the selected app once while Enter is held down", async () => {
  await start();
  await type("n");

  press({ key: "Enter" });
  press({ key: "Enter", repeat: true });

  expect(callsOf("run_item")).toHaveLength(1);
});

test("keeps the selected item by its id when two items share a name", async () => {
  const first: Hit = {
    id: "app:/Applications/Dup.app",
    name: "Dup",
    icon: "icon://localhost/a",
    ...alone,
  };
  const second: Hit = {
    id: "app:/Users/koki/Applications/Dup.app",
    name: "Dup",
    icon: "icon://localhost/b",
    ...alone,
  };
  answer = () => [first, second];
  await start();
  await type("d");
  press({ key: "n", ctrlKey: true });
  // The second is selected. Kept by name or by place, the first would be
  // selected once the order changes.
  answer = () => [second, first];

  await itemsChanged();
  press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: second.id } }]);
});

test("an item that lacks a permission says so, and running it is left to Rust", async () => {
  const lacking = { ...history, hotkey: null, lacksPermission: true };
  answer = () => [lacking, notes];
  await start();
  expect(listed()).toEqual(["クリップボード履歴 Hako 許可が必要", "メモ"]);

  press({ key: "Enter" });
  expect(calls.filter(({ command }) => command === "run_item")).toEqual([
    { command: "run_item", args: { id: history.id } },
  ]);

  // The user gave it, and Rust says that the items changed.
  answer = () => [{ ...lacking, lacksPermission: false }, notes];
  await act(() => emit("items-changed"));
  expect(listed()).toEqual(["クリップボード履歴 Hako", "メモ"]);
});

// The keys drawn in each row, one by one.
function keysInRows(): string[][] {
  return screen
    .getAllByRole("option")
    .map((row) => [...row.querySelectorAll("kbd")].map((key) => key.textContent));
}

// The rows as assistive technology reads them.
function read(): (string | undefined)[] {
  return screen.getAllByRole("option").map(heard);
}

test("shows the hotkey of the selected row alone, wherever the selection goes", async () => {
  answer = () => [{ ...notes, hotkey: "⌥ N" }, history, numbers];
  await start();
  await show();
  expect(keysInRows()).toEqual([["⌥", "N"], [], []]);
  expect(read()).toEqual(["メモ オプション N", "クリップボード履歴 Hako", "Numbers"]);

  press({ key: "ArrowDown" });
  expect(keysInRows()).toEqual([[], ["⇧", "⌘", "V"], []]);
  expect(read()).toEqual(["メモ", "クリップボード履歴 Hako シフト コマンド V", "Numbers"]);

  press({ key: "ArrowDown" });
  expect(keysInRows()).toEqual([[], [], []]);
});

test("shows no hotkey in the row under the pointer, nor beside an answer", async () => {
  calculate("1+1");
  answer = () => [history];
  await start();
  await show();
  await type("1+1");
  fireEvent.mouseMove(screen.getAllByRole("option")[1], { movementX: 5 });
  expect(listed()).toEqual(["=3,840", "クリップボード履歴 Hako"]);
});

test.each([
  ["⌃ ⌥ ⇧ ⌘ テンキー 5", ["⌃", "⌥", "⇧", "⌘", "テンキー 5"]],
  ["⌥ Space", ["⌥", "Space"]],
  ["F5", ["F5"]],
])("draws each key of %s by itself", async (hotkey, keys) => {
  answer = () => [{ ...notes, hotkey }];
  await start();
  expect(keysInRows()).toEqual([keys]);
});

test("has the hotkey between where an item is and that it lacks a permission", async () => {
  answer = () => [{ ...history, lacksPermission: true }];
  await start();
  expect(read()).toEqual(["クリップボード履歴 Hako シフト コマンド V 許可が必要"]);
});

test("follows a hotkey that changes, goes and comes to another item, with the selection as it was", async () => {
  answer = () => [notes, history];
  await start();
  await type("n");
  press({ key: "ArrowDown" });
  expect(read()).toEqual(["メモ", "クリップボード履歴 Hako シフト コマンド V"]);

  answer = () => [notes, { ...history, hotkey: "⌃ H" }];
  await itemsChanged();
  expect(read()).toEqual(["メモ", "クリップボード履歴 Hako コントロール H"]);

  answer = () => [
    { ...notes, hotkey: "⌃ H" },
    { ...history, hotkey: null },
  ];
  await itemsChanged();
  expect(selected()).toBe("クリップボード履歴 Hako");
  press({ key: "ArrowUp" });
  expect(read()).toEqual(["メモ コントロール H", "クリップボード履歴 Hako"]);
});

test("has a hotkey that changed while the launcher was hidden as it shows", async () => {
  answer = () => [{ ...notes, hotkey: "⌥ N" }];
  await start();
  await hide();
  answer = () => [{ ...notes, hotkey: "⌥ M" }];
  await itemsChanged();
  await show();
  expect(keysInRows()).toEqual([["⌥", "M"]]);
});

test("keeps the hotkey of the row while its actions are open", async () => {
  answer = () => [{ ...notes, hotkey: "⌥ N" }];
  await start();
  await show();
  press({ key: "k", metaKey: true });
  await act(async () => {});
  expect(screen.getByRole("menu")).not.toBeNull();
  expect(keysInRows()).toEqual([["⌥", "N"]]);
});

test("names the list of items for assistive technology", async () => {
  await start();
  await show();
  await type("n");

  expect(screen.getByRole("listbox", { name: "候補", hidden: false })).toBeDefined();
});

test("shows no list, and opens nothing on Enter, when no app matches", async () => {
  answer = (query) => (query === "zzz" ? [] : everyApp);
  await start();
  await show();
  await type("zzz");

  // Even with no row in it, the list would draw the line above it.
  expect(screen.queryByRole("listbox")).toBeNull();
  expect(document.querySelector(".hits")).toBeNull();

  press({ key: "Enter" });
  press({ key: "ArrowDown" });
  press({ key: "ArrowUp" });
  press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([]);
  expect(told()).toBe("見つかりません");
});

test("says so when nothing is found, until something is", async () => {
  answer = (query) => (query === "zzz" ? [] : everyApp);
  await start();
  await show();
  expect(told()).toBe("");

  await type("zz");
  expect(told()).toBe("");

  await type("zzz");
  expect(told()).toBe("見つかりません");

  await type("zz");
  expect(told()).toBe("");
  expect(listed()).toEqual(everyName);
});

test("does not say that nothing is found when nothing is typed", async () => {
  answer = () => [];
  await start();
  await show();

  expect(told()).toBe("");
});

test("says that nothing is found only once the input method is done composing", async () => {
  answer = (query) => (query === "めm" || query === "メモリ" ? [] : [notes]);
  await start();
  await show();

  fireEvent.compositionStart(searchInput());
  await type("め");
  await type("めm");
  expect(told()).toBe("");
  expect(listed()).toEqual([]);

  await type("メモリ");
  expect(told()).toBe("");

  await act(async () => void fireEvent.compositionEnd(searchInput()));
  expect(told()).toBe("見つかりません");
});

// Escape clears what is composed, and the composition ends before the list for the text left
// has come.
test.each(["", "メモ"])(
  "does not say that nothing is found once composing is given up, back to %o",
  async (left) => {
    let give: (hits: Hit[]) => void = () => {};
    answer = (query) => (query.endsWith("ぬ") ? [] : [notes]);
    await start();
    await show();
    await type(left);
    fireEvent.compositionStart(searchInput());
    await type(`${left}ぬ`);
    const sizes = callsOf("resize_launcher").length;

    answer = () => new Promise((resolve) => (give = resolve));
    await type(left);
    await act(async () => void fireEvent.compositionEnd(searchInput()));
    expect(told()).toBe("");
    expect(callsOf("resize_launcher")).toHaveLength(sizes);

    await act(async () => give([notes]));
    expect(told()).toBe("");
    expect(listed()).toEqual(["メモ"]);
  },
);

// VoiceOver says what was typed for a second after it.
describe("has macOS announce that nothing is found", () => {
  beforeEach(async () => {
    answer = (query) => (/z|めm/.test(query) ? [] : [notes]);
    await start();
    await show();
    vi.useFakeTimers();
  });
  afterEach(() => void vi.useRealTimers());

  test("once, a moment after the last letter", async () => {
    await type("z");
    await pass(1000);
    await type("zz");
    await pass(1399);
    expect(announced()).toEqual([]);

    await pass(1);
    expect(announced()).toEqual(["見つかりません"]);
    await pass(10_000);
    expect(announced()).toHaveLength(1);

    await type("zzz");
    await pass(1400);
    expect(announced()).toHaveLength(2);
  });

  test.each([
    ["something is found", () => type("m")],
    ["the input is emptied", () => type("")],
    ["the launcher is hidden", () => hide()],
  ])("but not when %s meanwhile", async (_what, change) => {
    await type("z");
    await pass(1399);
    await change();
    await pass(10_000);
    expect(announced()).toEqual([]);
  });

  test("but not while the search for the next letter runs", async () => {
    await type("z");
    await pass(1399);
    answer = () => new Promise(() => {});
    await type("");
    await pass(1399);
    expect(announced()).toEqual([]);
  });

  test("but not of what is being composed, until it is done", async () => {
    fireEvent.compositionStart(searchInput());
    await type("めm");
    await pass(10_000);
    expect(announced()).toEqual([]);

    await act(async () => void fireEvent.compositionEnd(searchInput()));
    await pass(1400);
    expect(announced()).toEqual(["見つかりません"]);
  });
});

test("keeps the window as it is when the next composition starts as one ends", async () => {
  answer = (query) => (query === "" ? everyApp : []);
  await start();
  await show();
  fireEvent.compositionStart(searchInput());
  await type("メモリ");
  const sizes = callsOf("resize_launcher").length;

  fireEvent.compositionEnd(searchInput());
  fireEvent.compositionStart(searchInput());
  await type("メモリの");
  expect(told()).toBe("");
  expect(callsOf("resize_launcher")).toHaveLength(sizes);
});

test("tells assistive technology nothing of text that comes while the launcher is hidden", async () => {
  answer = (query) => (query === "" ? everyApp : []);
  await start();
  await type("zzz");
  expect(told()).toBe("");
});

test("says nothing of the text the launcher was hidden with, even while it was composed", async () => {
  answer = (query) => (query === "" ? everyApp : []);
  await start();
  await show();
  fireEvent.compositionStart(searchInput());
  await type("zzz");

  await hide();
  await show();
  expect(told()).toBe("");
  expect(listed()).toEqual(everyName);

  await type("zzz");
  expect(told()).toBe("見つかりません");
});

// Rust says that this text comes to 3,840, which is copied without the comma.
function calculate(text: string) {
  calculation = (query) =>
    query === text
      ? { state: "answer", shown: "3,840", copied: "3840" }
      : { state: query === "" ? "other" : "unfinished" };
}

const taken = () => callsOf("take_answer").map((call) => call.args);

test("lists what a calculation comes to above the apps, selected, and copies it on Enter", async () => {
  calculate("128*30");
  answer = () => [notes];
  await start();
  await show();

  await type("128*30");
  expect(listed()).toEqual(["=3,840", "メモ"]);
  // The sign says nothing that the answer does not.
  expect(screen.getByRole("option", { name: "3,840", hidden: false }).id).toBe(
    searchInput().getAttribute("aria-activedescendant"),
  );
  press({ key: "Enter" });
  expect(taken()).toEqual([{ answer: "3840", how: "copy" }]);

  press({ key: "ArrowDown" });
  press({ key: "Enter" });
  expect(taken()).toHaveLength(1);
  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: notes.id }]);
});

test("pastes what a calculation comes to on ⌘Enter, which opens an app as Enter does", async () => {
  calculate("128*30");
  answer = () => [notes];
  await start();
  await type("128*30");

  press({ key: "Enter", metaKey: true });
  expect(taken()).toEqual([{ answer: "3840", how: "paste" }]);

  press({ key: "ArrowDown" });
  press({ key: "Enter", metaKey: true });
  expect(taken()).toHaveLength(1);
  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: notes.id }]);
});

test("takes an answer once however long Enter is held, and opens nothing after it", async () => {
  calculate("128*30");
  await start();
  await type("128*30");

  press({ key: "Enter" });
  await act(async () => {});
  press({ key: "Enter", repeat: true });
  // The text typed before is found only now.
  calculation = () => ({ state: "other" });
  await act(async () => void emit("items-changed"));
  press({ key: "Enter", repeat: true });

  expect(taken()).toHaveLength(1);
  expect(callsOf("run_item")).toEqual([]);
});

test("pastes an answer no more once the user does something else before", async () => {
  calculate("128*30");
  taking = () => new Promise(() => {});
  await start();
  await type("128*30");
  const ways = [
    async () => void press({ key: "ArrowDown" }),
    () => type("128*301"),
    async () => void fireEvent.click(screen.getByRole("option", { name: "Nova" })),
    async () => void press({ key: "k", metaKey: true }),
  ];
  for (const [index, leave] of ways.entries()) {
    await type("");
    await type("128*30");
    press({ key: "Enter", metaKey: true });
    // Letting go of the keys is part of the press.
    press({ key: "Meta" });
    expect(callsOf("stop_taking")).toHaveLength(index);

    await leave();
    expect(taken()).toHaveLength(index + 1);
    expect(callsOf("stop_taking")).toHaveLength(index + 1);
  }
});

test("goes on pasting an answer while the keys that asked for it are held", async () => {
  calculate("128*30");
  taking = () => new Promise(() => {});
  await start();
  await type("128*30");

  press({ key: "Enter", metaKey: true });
  press({ key: "Enter", metaKey: true, repeat: true });

  expect(taken()).toHaveLength(1);
  expect(callsOf("stop_taking")).toEqual([]);
});

test("copies an answer whatever is pressed before Enter is up, as Command+V can be", async () => {
  calculate("128*30");
  taking = () => new Promise(() => {});
  await start();
  await type("128*30");

  press({ key: "Enter" });
  press({ key: "v", metaKey: true });
  await type("128*30 pasted");

  expect(taken()).toEqual([{ answer: "3840", how: "copy" }]);
  expect(callsOf("stop_taking")).toEqual([]);
});

test.each([
  [
    "nothing came of it",
    () => (taking = () => Promise.reject(new Error("not now"))),
    async () => {},
  ],
  ["the launcher was hidden before", () => (taking = () => new Promise(() => {})), hide],
])("can take an answer again after %s", async (_, fail, leave) => {
  calculate("128*30");
  await start();
  await type("128*30");
  fail();
  press({ key: "Enter" });
  await act(leave);

  await type("128*30");
  press({ key: "Enter" });

  expect(taken()).toHaveLength(2);
});

test("copies what a calculation comes to on a click", async () => {
  calculate("128*30");
  await start();
  await type("128*30");

  fireEvent.click(screen.getByRole("option", { name: "3,840" }));

  expect(taken()).toEqual([{ answer: "3840", how: "copy" }]);
});

test("copies the answer that shows when the next one has not come", async () => {
  calculate("128*30");
  await start();
  await type("128*30");
  answer = () => new Promise(() => {});
  await type("128*301");

  press({ key: "Enter" });

  expect(taken()).toEqual([{ answer: "3840", how: "copy" }]);
});

test("shows the input alone while a calculation is typed that finds no app", async () => {
  calculate("128*30");
  answer = (query) => (query === "" ? everyApp : []);
  await start();
  await show();

  await type("128*");
  expect(told()).toBe("");
  expect(screen.queryByRole("listbox")).toBeNull();
  await type("128*30");
  expect(listed()).toEqual(["=3,840"]);

  expect(callsOf("resize_launcher").map((call) => call.args.height)).toEqual([220, 60, 100]);
});

test("leaves nothing of a calculation once the launcher hides", async () => {
  calculate("128*30");
  await start();
  await show();
  await type("128*30");
  answer = () => new Promise(() => {});

  await hide();

  expect(listed()).toEqual(everyName);
});

test.each([
  { name: "Enter while composing", init: { key: "Enter", isComposing: true } },
  { name: "ctrl+n while composing", init: { key: "n", ctrlKey: true, isComposing: true } },
  { name: "ctrl+p while composing", init: { key: "p", ctrlKey: true, isComposing: true } },
  // As WebKit reports the arrows that move through what an input method offers.
  { name: "down while composing", init: { key: "ArrowDown", keyCode: 229, isComposing: true } },
  { name: "up while composing", init: { key: "ArrowUp", keyCode: 229, isComposing: true } },
  // WebKit reports the key that ends a composition with keyCode 229 after
  // isComposing has already gone back to false.
  { name: "the Enter that ends a composition", init: { key: "Enter", keyCode: 229 } },
])("leaves $name to the input method", async ({ init }) => {
  await start();
  await type("n");
  press({ key: "n", ctrlKey: true });

  press(init);

  expect(selected()).toBe("Numbers");
  expect(callsOf("run_item")).toEqual([]);
});

test("keeps the keyboard in the input on Tab, but for the input method's own", async () => {
  await start();
  await type("n");

  // The browser would otherwise move the focus out of the input.
  expect(press({ key: "Tab" })).toBe(false);
  expect(press({ key: "Tab", shiftKey: true })).toBe(false);
  expect(press({ key: "Tab", isComposing: true })).toBe(true);
  expect(press({ key: "Tab", keyCode: 229 })).toBe(true);
});

test("hides the launcher on Escape", () => {
  render(<Launcher />);

  fireEvent.keyDown(searchInput(), { key: "Escape" });

  expect(asked()).toEqual(["hide_launcher"]);
});

test("hides the launcher on Escape while apps are listed", async () => {
  await start();
  await type("n");

  press({ key: "Escape" });

  expect(callsOf("hide_launcher")).toHaveLength(1);
  expect(callsOf("run_item")).toEqual([]);
});

test("keeps the keys it does something with from the input", async () => {
  await start();

  for (const key of [{ key: "Escape" }, { key: "Enter" }, { key: "k", metaKey: true }]) {
    expect(press(key)).toBe(false);
  }
  expect(press({ key: "Enter", repeat: true })).toBe(false);
});

test.each([
  { name: "while composing", init: { key: "Escape", isComposing: true } },
  // WebKit reports the key that ends a composition with keyCode 229 after
  // isComposing has already gone back to false.
  { name: "on the key that ends a composition", init: { key: "Escape", keyCode: 229 } },
  // It was pressed in a screen that went back to this one, and is still down.
  { name: "held down", init: { key: "Escape", repeat: true } },
])("keeps the launcher on Escape $name", ({ init }) => {
  render(<Launcher />);

  fireEvent.keyDown(searchInput(), init);

  expect(asked()).toEqual([]);
});

test("keeps the launcher on other keys", () => {
  render(<Launcher />);

  fireEvent.keyDown(searchInput(), { key: "a" });

  expect(asked()).toEqual([]);
});

test("focuses the input each time the launcher is shown", async () => {
  await start();
  await hide();
  const input = searchInput();
  input.blur();

  await show();

  expect(document.activeElement).toBe(input);
});

test("empties text that reached the input after the launcher was hidden, when it is shown", async () => {
  await start();
  await hide();
  await type("n");

  await show();

  expect(searchInput().value).toBe("");
  expect(listed()).toEqual(everyName);
});

test("keeps the list made while the launcher was hidden, and a selection moved since it was shown", async () => {
  await start();
  await hide();
  await show();

  press({ key: "n", ctrlKey: true });
  await act(async () => {});

  expect(queries()).toEqual(["", ""]);
  expect(selected()).toBe("カレンダー");
});

test("lists every app at once when the launcher is hidden, before the new list comes", async () => {
  await start();
  await type("n");
  // The list asked for when the launcher is hidden never comes.
  answer = () => new Promise(() => {});

  await hide();

  expect(searchInput().value).toBe("");
  expect(listed()).toEqual(everyName);
  expect(selected()).toBe("Numbers");
});

test("lists every app again when the launcher is hidden, with the first selected", async () => {
  await start();
  press({ key: "n", ctrlKey: true });
  answer = () => [nova, numbers];

  await hide();

  expect(queries()).toEqual(["", ""]);
  expect(listed()).toEqual(["Nova", "Numbers"]);
  expect(selected()).toBe("Nova");
});

test("fits the window to every app when the launcher is hidden", async () => {
  await start();
  await type("n");

  await hide();

  expect(callsOf("resize_launcher").map((call) => call.args.height)).toEqual([220, 180, 220]);
});

test("ignores an answer that comes after the launcher is hidden", async () => {
  let answerFirst: (hits: Hit[]) => void = () => {};
  answer = (query) =>
    query === "n" ? new Promise((resolve) => (answerFirst = resolve)) : everyApp;
  await start();
  await type("n");
  await hide();

  await act(async () => answerFirst([notes, numbers]));

  expect(listed()).toEqual(everyName);
});

test("selects the first app when the apps change their order under a selection nobody moved", async () => {
  await start();
  // An app opened from the launcher is recorded as used after it is shown again.
  answer = () => [nova, numbers, calendar, notes];

  await itemsChanged();

  expect(listed()).toEqual(["Nova", "Numbers", "カレンダー", "メモ"]);
  expect(selected()).toBe("Nova");
});

test("keeps a selection moved right after the launcher is shown, when the list asked for on hiding comes late", async () => {
  await start();
  let answerHidden: (hits: Hit[]) => void = () => {};
  answer = () => new Promise((resolve) => (answerHidden = resolve));
  await hide();
  await show();
  press({ key: "n", ctrlKey: true });

  await act(async () => answerHidden([nova, calendar, numbers]));

  expect(listed()).toEqual(["Nova", "カレンダー", "Numbers"]);
  expect(selected()).toBe("カレンダー");
});

test("selects the first app when the apps change while the launcher is hidden", async () => {
  await start();
  await hide();
  // An app opened from the launcher is now used the most.
  answer = () => [nova, numbers, calendar, notes];

  await itemsChanged();

  expect(listed()).toEqual(["Nova", "Numbers", "カレンダー", "メモ"]);
  expect(selected()).toBe("Nova");
});

test("starts the list at the top, with the first app selected, when the launcher comes back", async () => {
  answer = () => many;
  await start();
  await type("app");
  down(12);
  expect(list().scrollTop).toBe(240);
  await hide();
  await show();

  await type("app");

  expect(selected()).toBe("App 01");
  expect(list().scrollTop).toBe(0);
});

test("fits the window to the apps listed", async () => {
  await start();

  await type("n");
  await type("");

  expect(callsOf("resize_launcher").map((call) => call.args.height)).toEqual([220, 180, 220]);
});

test("fits the window to the line that says nothing is found, as it comes and goes", async () => {
  answer = (query) => (query === "" ? everyApp : []);
  await start();
  await show();
  fireEvent.compositionStart(searchInput());
  await type("zzz");
  await act(async () => void fireEvent.compositionEnd(searchInput()));
  await type("");

  expect(callsOf("resize_launcher").map((call) => call.args.height)).toEqual([220, 60, 100, 220]);
});

test("fits the window as it was left when the launcher is shown again", async () => {
  await start();
  await hide();

  await show();
  await type("n");

  expect(callsOf("resize_launcher").map((call) => call.args.height)).toEqual([220, 180]);
});

test("makes the window tall enough for a page whose height is not whole", async () => {
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(
    DOMRect.fromRect({ width: 720, height: 220.25 }),
  );

  await start();

  expect(callsOf("resize_launcher").map((call) => call.args)).toEqual([{ height: 221, below: 0 }]);
});

test("starts from the height the window and the input are given", async () => {
  // The page asks for no other height while it shows the input alone, so the
  // window has to be made as tall as the input is drawn.
  const { height } = config.app.windows[0];
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(
    DOMRect.fromRect({ width: 720, height }),
  );
  answer = () => [];

  await start();

  expect(callsOf("resize_launcher")).toEqual([]);
  expect(style).toMatch(new RegExp(`\\.search \\{[^}]*\\sheight: ${height}px;`));
});

test("lists every app that matches, and draws only the ones near the window", async () => {
  answer = () => many;
  await start();

  await type("app");

  const options = screen.getAllByRole("option");
  expect(listed()).toEqual(many.slice(0, 14).map((hit) => hit.name));
  expect(options.map((option) => option.getAttribute("aria-setsize"))).toEqual(
    options.map(() => "30"),
  );
  expect(options.map((option) => option.getAttribute("aria-posinset"))).toEqual(
    options.map((_, index) => String(index + 1)),
  );
});

test("scrolls the list when the selection moves past the window", async () => {
  answer = () => many;
  await start();
  await type("app");

  down(6);
  expect(selected()).toBe("App 07");
  expect(list().scrollTop).toBe(0);

  down(1);
  expect(selected()).toBe("App 08");
  expect(list().scrollTop).toBe(40);

  press({ key: "p", ctrlKey: true });
  expect(list().scrollTop).toBe(40);
});

test("reaches the last app of a long list, and opens it", async () => {
  answer = () => many;
  await start();
  await type("app");

  down(40);
  expect(selected()).toBe("App 30");
  expect(list().scrollTop).toBe(920);
  expect(listed()).toContain("App 30");

  press({ key: "Enter" });
  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: many[29].id } }]);
});

test("tells assistive technology the place of each app in the whole list, however far it is scrolled", async () => {
  answer = () => many;
  await start();
  await show();

  scrollByHand(600);

  const drawn = screen.getAllByRole("option", { hidden: false });
  expect(drawn[1].textContent).not.toBe("App 02");
  for (const option of drawn) {
    const place = many.findIndex((hit) => hit.name === option.textContent) + 1;
    expect(option.getAttribute("aria-posinset")).toBe(String(place));
    expect(option.getAttribute("aria-setsize")).toBe("30");
  }
});

test("leaves the list where a scroll by hand put it", async () => {
  answer = () => many;
  await start();
  await type("app");
  list().scrollTop = 600;
  const placed = placements();

  fireEvent.scroll(list());

  expect(placed).toEqual([]);
  expect(listed()).toContain("App 20");
  expect(listed()).not.toContain("App 02");
});

test("opens the selected app on Enter after a scroll by hand took it out of the window", async () => {
  answer = () => many;
  await start();
  await type("app");
  press({ key: "n", ctrlKey: true });
  scrollByHand(880);

  press({ key: "Enter" });

  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: many[1].id } }]);
});

test("comes back to the selection on the next move after a scroll by hand", async () => {
  answer = () => many;
  await start();
  await type("app");
  scrollByHand(880);

  press({ key: "n", ctrlKey: true });

  expect(selected()).toBe("App 02");
  expect(list().scrollTop).toBe(40);
});

test("comes back to the selection after a scroll by hand the page has not heard of yet", async () => {
  answer = () => many;
  await start();
  await type("app");
  list().scrollTop = 880;

  press({ key: "n", ctrlKey: true });

  expect(selected()).toBe("App 02");
  expect(list().scrollTop).toBe(40);
});

test("starts the list at the top again after more is typed", async () => {
  answer = () => many;
  await start();
  await type("app");
  down(12);
  expect(list().scrollTop).toBe(240);

  await type("app ");

  expect(selected()).toBe("App 01");
  expect(list().scrollTop).toBe(0);
});

test("starts the list at the top again after more is typed, wherever a scroll by hand left it", async () => {
  answer = () => many;
  await start();
  await type("app");
  list().scrollTop = 400;

  await type("app ");

  expect(list().scrollTop).toBe(0);
});

test("leaves the list where it is when the apps change and the selected app is still listed", async () => {
  answer = () => many;
  await start();
  await type("app");
  down(12);
  scrollByHand(600);
  const placed = placements();

  await itemsChanged();

  expect(placed).toEqual([]);
  expect(list().scrollTop).toBe(600);
  press({ key: "Enter" });
  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: many[12].id } }]);
});

test("leaves the list where a scroll by hand put it when the same apps are listed again", async () => {
  answer = () => many;
  await start();
  scrollByHand(400);
  const placed = placements();

  await itemsChanged();

  expect(placed).toEqual([]);
  expect(list().scrollTop).toBe(400);
});

test("leaves the list where a scroll by hand the page has not heard of yet put it when the apps change", async () => {
  answer = () => many;
  await start();
  list().scrollTop = 400;
  const placed = placements();

  await itemsChanged();

  expect(placed).toEqual([]);
  expect(list().scrollTop).toBe(400);
});

test("leaves the list where a scroll by hand put it, with the first app selected, when the apps change", async () => {
  answer = () => many;
  await start();
  scrollByHand(400);
  const placed = placements();
  // An app that comes first was installed.
  answer = () => [nova, ...many];

  await itemsChanged();

  expect(placed).toEqual([]);
  press({ key: "Enter" });
  expect(callsOf("run_item")).toEqual([{ command: "run_item", args: { id: nova.id } }]);
});

test("starts the list at the top when the launcher is shown again after a scroll by hand", async () => {
  answer = () => many;
  await start();
  scrollByHand(400);

  await hide();
  await show();

  expect(list().scrollTop).toBe(0);
  expect(selected()).toBe("App 01");
});

test("starts the list at the top when the selected app is gone after the apps change", async () => {
  answer = () => many;
  await start();
  await type("app");
  down(12);
  answer = () => many.filter((hit) => hit !== many[12]);

  await itemsChanged();

  expect(selected()).toBe("App 01");
  expect(list().scrollTop).toBe(0);
});

test("keeps the keyboard in the input when anything but the input is pressed", async () => {
  await start();
  await type("n");

  // The browser would otherwise take the focus from the input.
  expect(fireEvent.mouseDown(screen.getAllByRole("option")[1])).toBe(false);
  expect(fireEvent.mouseDown(screen.getByRole("listbox"))).toBe(false);
  expect(fireEvent.mouseDown(list())).toBe(false);
  expect(fireEvent.mouseDown(document.body)).toBe(false);
  expect(fireEvent.mouseDown(searchInput())).toBe(true);
});

test("opens the app in a row that is clicked, whichever app is selected", async () => {
  await start();
  await type("n");

  fireEvent.click(screen.getAllByRole("option")[1]);

  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: numbers.id }]);
  expect(selected()).toBe("メモ");
});

test("opens the app whose name is clicked in a row far down a list scrolled by hand", async () => {
  answer = () => many;
  await start();
  await type("app");
  scrollByHand(800);

  fireEvent.click(screen.getByText("App 21"));

  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: many[20].id }]);
});

test("opens nothing when the list is clicked outside its rows", async () => {
  await start();
  await type("n");

  fireEvent.click(screen.getByRole("listbox"));
  fireEvent.click(list());

  expect(callsOf("run_item")).toEqual([]);
});

// Whether the row under the pointer is lit: the launcher says so for its rows
// to style themselves by.
function pointerLit(): boolean {
  const launcher = searchInput().parentElement;
  if (!launcher) throw new Error("the input is not in the launcher");
  return launcher.hasAttribute("data-pointer");
}

test("leaves the selection where it is when the pointer moves over a row", async () => {
  await start();
  await type("n");
  const nova = screen.getAllByRole("option")[2];

  fireEvent.mouseOver(nova);
  fireEvent.mouseMove(nova, { movementX: 5 });

  expect(pointerLit()).toBe(true);
  expect(selected()).toBe("メモ");
  press({ key: "n", ctrlKey: true });
  expect(selected()).toBe("Numbers");
  press({ key: "Enter" });
  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: numbers.id }]);
});

test("lights the row under the pointer once the pointer moves, and not when the list moves under it", async () => {
  answer = () => many;
  await start();
  await type("app");
  const row = screen.getAllByRole("option")[2];
  expect(pointerLit()).toBe(false);

  // WebKit says the pointer moved when the list scrolls or grows under it, at
  // another place in the page, but by nothing.
  fireEvent.mouseMove(row, { clientX: 300, clientY: 140 });
  fireEvent.mouseMove(row, { clientX: 300, clientY: 180 });
  expect(pointerLit()).toBe(false);

  fireEvent.mouseMove(row, { clientX: 300, clientY: 183, movementY: 3 });
  expect(pointerLit()).toBe(true);
});

test("lights the row under the pointer once the list is scrolled with the wheel", async () => {
  answer = () => many;
  await start();
  await type("app");

  fireEvent.wheel(list(), { deltaY: 40 });

  expect(pointerLit()).toBe(true);
});

test.each([
  ["a letter", { key: "a" }],
  ["ctrl+n", { key: "n", ctrlKey: true }],
  ["a key an input method takes", { key: "a", keyCode: 229 }],
  ["Enter while composing", { key: "Enter", isComposing: true }],
  ["the Enter that ends a composition", { key: "Enter", keyCode: 229 }],
])("stops lighting the row under the pointer when %s is pressed", async (_, init) => {
  await start();
  await type("n");
  fireEvent.mouseMove(screen.getAllByRole("option")[1], { movementX: 4 });
  expect(pointerLit()).toBe(true);

  press(init);

  expect(pointerLit()).toBe(false);
});

test("stops lighting the row under the pointer when the launcher is hidden", async () => {
  await start();
  await type("n");
  fireEvent.mouseMove(screen.getAllByRole("option")[1], { movementX: 4 });
  expect(pointerLit()).toBe(true);

  await hide();

  expect(pointerLit()).toBe(false);
});

test("starts a new list at the top even when a key comes before the list is drawn", async () => {
  let answerMore: (hits: Hit[]) => void = () => {};
  answer = (query) => (query === "app" ? many : new Promise((resolve) => (answerMore = resolve)));
  await start();
  await type("app");
  down(20);
  expect(list().scrollTop).toBe(560);
  await type("app ");

  // The answer arrives, and the key is pressed before the page draws it.
  await act(async () => {
    answerMore(many);
    await new Promise((resolve) => setTimeout(resolve, 0));
    press({ key: "n", ctrlKey: true });
  });

  expect(selected()).toBe("App 02");
  expect(list().scrollTop).toBe(0);
});

test("leaves room for the apps it does not draw, above, below and beside the selected one", async () => {
  answer = () => many;
  await start();
  await type("app");
  const rows = screen.getByRole("listbox");
  const gaps = () =>
    screen
      .getAllByRole("option")
      .filter((option) => parseFloat(option.style.marginTop) > 0)
      .map((option) => [option.textContent, option.style.marginTop]);

  // The padding above the first app, which style.css takes from the page.
  expect(list().style.getPropertyValue("--list-padding-top")).toBe("6px");
  expect(style).toMatch(/\.rows \{[^}]*\spadding: var\(--list-padding-top\) 8px 0;/);
  // 14 apps drawn, and room for the other 16.
  expect(gaps()).toEqual([]);
  expect(rows.style.paddingBottom).toBe("640px");

  scrollByHand(920);

  // The selected app and 15 from the 16th: 14 rows between them.
  expect(listed()).toEqual([many[0], ...many.slice(15)].map((hit) => hit.name));
  expect(gaps()).toEqual([["App 16", "560px"]]);
  expect(rows.style.paddingBottom).toBe("0px");
});

test("is a combobox that completes nothing in the input itself, for assistive technology", async () => {
  await start();

  expect(searchInput().getAttribute("aria-autocomplete")).toBe("list");
});

test("tells assistive technology which list the input has, and that there is none when no app matches", async () => {
  answer = (query) => (query === "zzz" ? [] : everyApp);
  await start();
  await show();
  const input = searchInput();
  expect(input.getAttribute("aria-expanded")).toBe("true");
  expect(document.getElementById(input.getAttribute("aria-controls") ?? "")).toBe(
    screen.getByRole("listbox"),
  );

  await type("zzz");

  expect(input.getAttribute("aria-expanded")).toBe("false");
  expect(input.hasAttribute("aria-controls")).toBe(false);
  expect(pointedAt()).toBeUndefined();

  // The first app is the one selected before the list went away.
  await type("");

  expect(input.getAttribute("aria-expanded")).toBe("true");
  expect(pointedAt()).toBe("Numbers");
});

test("points the input at the selected app as the selection and the list change", async () => {
  await start();
  await show();
  expect(pointedAt()).toBe("Numbers");

  press({ key: "n", ctrlKey: true });
  expect(pointedAt()).toBe("カレンダー");

  await type("n");
  expect(pointedAt()).toBe("メモ");

  press({ key: "ArrowDown" });
  expect(pointedAt()).toBe("Numbers");

  answer = () => [nova, notes, numbers];
  await itemsChanged();
  expect(pointedAt()).toBe("Numbers");
});

// WebKit looks for the row as the attribute is written, and tells VoiceOver
// nothing when it is not in the page yet or when the value stays the same.
test("points the input at a new first app only once its row is in the page, by another name", async () => {
  await start();
  await show();
  const before = searchInput().getAttribute("aria-activedescendant");
  // No row of the list before is one of these.
  answer = () => many;
  const written: { id: string; inPage: boolean }[] = [];
  const setAttribute = Element.prototype.setAttribute;
  vi.spyOn(Element.prototype, "setAttribute").mockImplementation(function (
    this: Element,
    name: string,
    value: string,
  ) {
    if (name === "aria-activedescendant") {
      written.push({ id: value, inPage: document.getElementById(value) !== null });
    }
    setAttribute.call(this, name, value);
  });

  await type("app");

  expect(written).toEqual([{ id: screen.getAllByRole("option")[0].id, inPage: true }]);
  expect(written[0].id).not.toBe(before);
});

test("tells assistive technology of no selected app while the launcher is hidden", async () => {
  const readable = () => screen.queryAllByRole("option", { hidden: false }).length > 0;
  await start();
  // Hako starts with the launcher hidden.
  expect([pointedAt(), readable()]).toEqual([undefined, false]);
  expect(searchInput().getAttribute("aria-expanded")).toBe("false");
  await show();
  expect([pointedAt(), readable()]).toEqual(["Numbers", true]);
  await type("n");
  press({ key: "n", ctrlKey: true });

  await hide();
  expect([pointedAt(), readable()]).toEqual([undefined, false]);

  answer = () => [nova, numbers];
  await itemsChanged();
  expect([pointedAt(), readable()]).toEqual([undefined, false]);
  // The launcher is shown with what it drew last, so the row is lit already.
  expect(selected()).toBe("Nova");

  await show();
  expect(pointedAt()).toBe("Nova");
});

test.each([
  { name: "apps are listed", text: "n", expanded: "true" },
  { name: "no app is listed", text: "zzz", expanded: "false" },
])(
  "tells assistive technology that the list opens only as the launcher shows, when it was hidden while $name",
  async ({ text, expanded }) => {
    answer = (query) => (query === "zzz" ? [] : everyApp);
    await start();
    await show();
    await type(text);

    await hide();
    // Every app is listed again, out of sight.
    expect(listed()).toEqual(everyName);
    expect(searchInput().getAttribute("aria-expanded")).toBe(expanded);

    await show();
    expect(searchInput().getAttribute("aria-expanded")).toBe("true");
  },
);

test("points the input at an app whose name has spaces", async () => {
  answer = () => many;
  await start();
  await show();

  // An id with a space in it points at nothing.
  expect(searchInput().getAttribute("aria-activedescendant")).not.toMatch(/\s/);
  expect(pointedAt()).toBe("App 01");
});

test.each([
  { name: "above", steps: 1, top: 880, app: "App 02" },
  { name: "below", steps: 29, top: 0, app: "App 30" },
])("still points the input at the selected app far $name after a scroll by hand", async (away) => {
  answer = () => many;
  await start();
  await show();
  down(away.steps);

  scrollByHand(away.top);

  expect(list().scrollTop).toBe(away.top);
  expect(pointedAt()).toBe(away.app);
});

test("still points the input at the selected app far from a scroll by hand when the apps change", async () => {
  answer = () => many;
  await start();
  await show();
  down(1);
  scrollByHand(880);
  // An app that comes first was installed.
  answer = () => [nova, ...many];

  await itemsChanged();

  expect(list().scrollTop).toBe(880);
  expect(pointedAt()).toBe("App 02");
});

test("starts the list at the top when the apps change before more typed text is answered", async () => {
  answer = () => many;
  await start();
  await type("app");
  down(12);
  let asked = 0;
  // The answer to the typing never arrives: the search after the change
  // replaces it.
  answer = () => (++asked === 1 ? new Promise(() => {}) : many);
  await type("app ");

  await itemsChanged();

  expect(selected()).toBe("App 01");
  expect(list().scrollTop).toBe(0);
});

// Says each icon on the page has loaded, as WebKit does once Rust answers.
async function loadIcons() {
  await act(async () => {
    for (const icon of document.querySelectorAll("img")) fireEvent.load(icon);
  });
}

test("says it is ready once the window is sized to the full list and its icons have loaded", async () => {
  await start();
  expect(callsOf("launcher_ready")).toEqual([]);

  await loadIcons();

  expect(callsOf("launcher_ready").map(({ args }) => args)).toEqual([{ gaveUpAfter: null }]);
  // After the window was sized to the list.
  expect(commands.indexOf("launcher_ready")).toBeGreaterThan(commands.indexOf("resize_launcher"));
});

test("does not say it is ready while a kind of item is not listed yet", async () => {
  complete = false;
  await start();
  await loadIcons();
  expect(callsOf("launcher_ready")).toEqual([]);

  // The same apps, now that every kind is listed: the window keeps its height.
  complete = true;
  await itemsChanged();
  await loadIcons();

  expect(callsOf("resize_launcher")).toHaveLength(1);
  expect(callsOf("launcher_ready")).toHaveLength(1);
});

test("does not say it is ready with the list of what is typed already", async () => {
  complete = false;
  await start();
  complete = true;
  await type("n");
  await loadIcons();
  expect(callsOf("launcher_ready")).toEqual([]);

  await type("");
  await loadIcons();
  expect(callsOf("launcher_ready")).toHaveLength(1);
});

test("says it is ready with nothing to list", async () => {
  answer = () => [];
  await start();

  expect(callsOf("resize_launcher")).toEqual([]);
  expect(callsOf("launcher_ready")).toHaveLength(1);
});

test("says it is ready once", async () => {
  await start();
  await loadIcons();
  await itemsChanged();
  await loadIcons();
  await hide();
  await show();
  await loadIcons();

  expect(callsOf("launcher_ready")).toHaveLength(1);
});

test("says it is ready without the icons that have not loaded after three seconds", async () => {
  vi.useFakeTimers();
  onTestFinished(() => {
    vi.useRealTimers();
  });
  render(<Launcher />);
  // The page has its list, and waits for the icons from here on.
  await act(() => vi.advanceTimersByTimeAsync(0));
  await act(() => vi.advanceTimersByTimeAsync(2999));
  expect(callsOf("launcher_ready")).toEqual([]);

  await act(() => vi.advanceTimersByTimeAsync(1));

  expect(callsOf("launcher_ready").map(({ args }) => args)).toEqual([{ gaveUpAfter: 3000 }]);
});

test("does not wait for an icon that cannot be loaded before it says it is ready", async () => {
  await start();
  const [failing, ...loading] = document.querySelectorAll("img");
  await act(async () => {
    for (const icon of loading) fireEvent.load(icon);
  });
  expect(callsOf("launcher_ready")).toEqual([]);

  await act(async () => {
    fireEvent.error(failing);
  });

  expect(callsOf("launcher_ready")).toHaveLength(1);
});

test("does not wait for icons that had loaded before it looks at them", async () => {
  vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockReturnValue(true);

  await start();

  expect(callsOf("launcher_ready")).toHaveLength(1);
});

test("says it has drawn two frames after Rust asks it to draw", async () => {
  await start();
  const frames: FrameRequestCallback[] = [];
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) => {
    frames.push(callback);
    return frames.length;
  });

  await draw();
  expect(callsOf("launcher_drawn")).toEqual([]);
  await act(async () => frames.shift()?.(0));
  expect(callsOf("launcher_drawn")).toEqual([]);
  await act(async () => frames.shift()?.(16));

  expect(callsOf("launcher_drawn")).toHaveLength(1);
});

test("says it is ready only once the window has been sized", async () => {
  let sized = () => {};
  const resizing = new Promise<void>((resolve) => {
    sized = resolve;
  });
  mockIPC(
    (command, args) => {
      calls.push({ command, args: args as Record<string, unknown> });
      commands.push(command);
      if (command === "search_items") {
        return { hits: everyApp.map(whole), complete: true, calculation: { state: "other" } };
      }
      if (command === "resize_launcher") return resizing;
    },
    { shouldMockEvents: true },
  );
  await start();
  await loadIcons();
  expect(callsOf("launcher_ready")).toEqual([]);

  await act(async () => sized());

  expect(callsOf("launcher_ready")).toHaveLength(1);
});

test("says it is ready even when the list changes while its icons load", async () => {
  await start();
  await itemsChanged();
  await loadIcons();

  expect(callsOf("launcher_ready")).toHaveLength(1);
});

// ---- What else can be done with an item

const COMMAND_K = { key: "k", metaKey: true };

const menu = () => screen.queryByRole("menu");
const menuItems = () => screen.queryAllByRole("menuitem").map(seen);

async function pressCommandK() {
  await act(async () => void press(COMMAND_K));
}

// Fires a key where the keyboard is.
async function pressInMenu(init: KeyboardEventInit) {
  await act(async () => void fireEvent.keyDown(document.activeElement ?? document.body, init));
}

test("lists what can be done with the selected app on ⌘K, with the first selected", async () => {
  await start();
  press({ key: "ArrowDown" });

  await pressCommandK();

  expect(callsOf("item_actions").map((call) => call.args)).toEqual([{ id: calendar.id }]);
  expect(menuItems()).toEqual(["開く ↵", "終了", "強制終了"]);
  expect(seen(document.activeElement)).toBe("開く ↵");
});

test.each([
  { name: "copies on Enter", keys: [{ key: "Enter" }], how: "copy" },
  { name: "pastes on Enter", keys: [{ key: "ArrowDown" }, { key: "Enter" }], how: "paste" },
  { name: "pastes on ⌘Enter", keys: [{ key: "Enter", metaKey: true }], how: "paste" },
])("lists what can be done with an answer on ⌘K, and $name", async ({ keys, how }) => {
  calculate("128*30");
  await start();
  await type("128*30");
  await pressCommandK();
  expect(menuItems()).toEqual(["コピー ↵", "貼り付け ⌘↵"]);
  expect(seen(document.activeElement)).toBe("コピー ↵");
  expect(callsOf("item_actions")).toEqual([]);

  for (const key of keys) await pressInMenu(key);

  expect(taken()).toEqual([{ answer: "3840", how }]);
  // Nothing may come of it, as when a window of Hako is in front.
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(searchInput());
});

test("keeps the actions of an answer until it is taken, and takes nothing once they close", async () => {
  calculate("128*30");
  taking = () => new Promise(() => {});
  await start();
  await type("128*30");
  await pressCommandK();
  await pressInMenu({ key: "Enter", metaKey: true });
  expect(menu()).not.toBeNull();

  await pressInMenu({ key: "Escape" });
  expect(menu()).toBeNull();
  expect(callsOf("stop_taking")).toHaveLength(1);
});

test.each([
  ["quit", 1],
  ["forceQuit", 2],
])("asks Rust for %s, once however long Enter is held", async (action, steps) => {
  await start();
  await pressCommandK();
  for (let step = 0; step < steps; step++) await pressInMenu({ key: "ArrowDown" });

  await pressInMenu({ key: "Enter" });
  await pressInMenu({ key: "Enter", repeat: true });

  expect(callsOf("act_on_item").map((call) => call.args)).toEqual([{ id: numbers.id, action }]);
  expect(callsOf("run_item")).toEqual([]);
});

test("opens the app with the first action, once however long Enter is held", async () => {
  await start();
  await pressCommandK();

  await pressInMenu({ key: "Enter" });
  await pressInMenu({ key: "Enter", repeat: true });

  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: numbers.id }]);
  expect(callsOf("act_on_item")).toEqual([]);
});

test("does an action that is clicked", async () => {
  await start();
  await pressCommandK();

  await act(async () => void fireEvent.click(screen.getByText("強制終了")));

  expect(callsOf("act_on_item").map((call) => call.args)).toEqual([
    { id: numbers.id, action: "forceQuit" },
  ]);
});

test("keeps to the app the actions were opened for when the list changes under them", async () => {
  await start();
  await pressCommandK();
  answer = () => [nova, numbers];
  await act(async () => void emit("items-changed"));
  expect(screen.getByRole("option", { selected: true }).textContent).toBe(numbers.name);

  await pressInMenu({ key: "Enter" });

  expect(callsOf("run_item").map((call) => call.args.id)).toEqual([numbers.id]);
});

test.each([
  ["a setting", displays],
  ["what Hako can do", log],
])("opens nothing on ⌘K for %s, which has no actions", async (_, hit) => {
  answer = () => [hit];
  await start();

  await pressCommandK();

  expect(callsOf("item_actions")).toEqual([]);
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(searchInput());
});

test.each([
  ["Escape", { key: "Escape" }],
  ["⌘K", COMMAND_K],
])("goes back to the text typed on %s, without hiding the launcher", async (_, key) => {
  await start();
  await type("n");
  await pressCommandK();

  await pressInMenu(key);

  expect(menu()).toBeNull();
  expect(searchInput().value).toBe("n");
  expect(document.activeElement).toBe(searchInput());
  expect(callsOf("hide_launcher")).toEqual([]);
});

// Presses the button of the mouse on an element, and lets go.
async function click(element: Element, button = 0) {
  await act(async () => void fireEvent.mouseDown(element, { button }));
  if (button === 0) await act(async () => void fireEvent.click(element));
}

test.each([
  ["another app", () => screen.getAllByRole("option")[1]],
  ["the input", searchInput],
])("only closes the actions on a press on %s", async (_, target) => {
  await start();
  await pressCommandK();
  await click(target());
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(searchInput());
  expect(callsOf("run_item")).toEqual([]);

  await click(screen.getAllByRole("option")[1]);
  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: calendar.id }]);
});

test("closes the actions on a right click, after which a click opens an app", async () => {
  await start();
  await pressCommandK();
  await click(searchInput(), 2);
  expect(menu()).toBeNull();

  await click(screen.getAllByRole("option")[1]);
  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: calendar.id }]);
});

test("closes the actions once the app is gone from the list", async () => {
  await start();
  await pressCommandK();
  answer = () => [calendar, nova];
  await act(async () => void emit("items-changed"));
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(searchInput());
});

test("opens no app and moves nothing by the keys pressed before the actions are there", async () => {
  let list: (found: string[]) => void = () => {};
  actions = () => new Promise((resolve) => (list = resolve));
  await start();
  await pressCommandK();
  press({ key: "ArrowDown" });
  press({ key: "Enter" });
  await pressCommandK();
  expect(callsOf("run_item")).toEqual([]);

  await act(async () => list(["quit"]));
  expect(callsOf("item_actions").map((call) => call.args)).toEqual([{ id: numbers.id }]);
  expect(menuItems()).toEqual(["開く ↵", "終了"]);
});

test("keeps the keys pressed before the actions are there from the input", async () => {
  actions = () => new Promise(() => {});
  await start();
  await pressCommandK();

  for (const key of [{ key: "ArrowDown" }, { key: "Enter" }, COMMAND_K]) {
    expect(press(key)).toBe(false);
  }
  expect(press({ key: "a" })).toBe(true);
});

test("does an action by the keys that come with them", async () => {
  let list: (found: string[]) => void = () => {};
  actions = () => new Promise((resolve) => (list = resolve));
  await start();
  await pressCommandK();

  // No act(), which would have the page drawn before the key is pressed.
  list(["quit"]);
  for (let turn = 0; turn < 10 && callsOf("act_on_item").length === 0; turn++) {
    await Promise.resolve();
    for (const key of ["ArrowDown", "Enter"])
      fireEvent.keyDown(document.activeElement ?? document.body, { key });
  }

  expect(callsOf("run_item")).toEqual([]);
  expect(callsOf("act_on_item").map((call) => call.args)).toEqual([
    { id: numbers.id, action: "quit" },
  ]);
});

test("opens no actions when text was typed before they are there", async () => {
  let list: (found: string[]) => void = () => {};
  actions = () => new Promise((resolve) => (list = resolve));
  await start();
  await pressCommandK();
  await type("n");
  await act(async () => list(["quit"]));
  expect(menu()).toBeNull();
  press({ key: "Enter" });
  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: notes.id }]);
});

test("opens no actions with no app selected, and none while an input method composes", async () => {
  await start();
  press({ ...COMMAND_K, isComposing: true });
  answer = () => [];
  await type("zzz");
  await pressCommandK();
  expect(callsOf("item_actions")).toEqual([]);
});

test("closes the actions as the launcher is hidden, also those Rust still lists", async () => {
  await start();
  await pressCommandK();
  await hide();
  expect(menu()).toBeNull();

  let list: (found: string[]) => void = () => {};
  actions = () => new Promise((resolve) => (list = resolve));
  await pressCommandK();
  await hide();
  await act(async () => list(["quit"]));
  expect(menu()).toBeNull();
});

// ---- Where the actions are

// Lays out `count` rows and the actions, 204 high: 8 under the launcher, or in it.
function layOut() {
  vi.mocked(Element.prototype.getBoundingClientRect).mockImplementation(function (this: Element) {
    const rows = Math.min(screen.queryAllByRole("option").length, 7);
    const height = 60 + 1 + 6 + 40 * rows + 38;
    const isBelow = document.querySelector('[data-actions="below"]') !== null;
    if (this.classList.contains("actions"))
      return DOMRect.fromRect({ y: isBelow ? height + 8 : height - 242, height: 204 });
    return DOMRect.fromRect({ width: 750, height });
  });
}

const lastSize = () => callsOf("resize_launcher").slice(-1)[0]?.args;

test.each([
  [1, 145, "below"],
  [5, 305, "below"],
  [6, 345, "over"],
  [7, 385, "over"],
  [8, 385, "over"],
])(
  "with %d listed, the launcher stays %d high with the actions %s",
  async (count, height, place) => {
    await start();
    layOut();
    answer = () => many.slice(0, count);
    await type("app");
    expect(lastSize()).toEqual({ height, below: 0 });

    await pressCommandK();
    expect(menu()?.parentElement?.dataset.actions).toBe(place);
    // Where they are below: 8 between the two, and 1 for their edge.
    const below = place === "below" ? 8 + 204 + 1 : 0;
    expect(lastSize()).toEqual({ height, below });

    await pressInMenu({ key: "Escape" });
    expect(lastSize()).toEqual({ height, below: 0 });
  },
);

test("has the actions where the list leaves room for them when it changes under them", async () => {
  answer = () => many.slice(0, 5);
  await start();
  layOut();
  await pressCommandK();
  answer = () => many.slice(0, 6);
  await itemsChanged();
  expect(menu()?.parentElement?.dataset.actions).toBe("over");
  expect(lastSize()).toEqual({ height: 345, below: 0 });

  answer = () => many.slice(0, 2);
  await itemsChanged();
  expect(menu()?.parentElement?.dataset.actions).toBe("below");
  expect(lastSize()).toEqual({ height: 185, below: 213 });
});

test("scrolls nothing as the actions take the keyboard, before the window has room for them", async () => {
  await start();
  const focus = vi.spyOn(HTMLElement.prototype, "focus");
  await pressCommandK();
  await pressInMenu({ key: "ArrowDown" });
  expect(focus.mock.calls).toEqual([[{ preventScroll: true }], [{ preventScroll: true }]]);
});

test("draws the rows as high as the scrolling is worked out for", () => {
  // The sizes that are worked out in list.ts and written again in the style.
  expect([PADDING_TOP, ROW_HEIGHT]).toEqual([6, 40]);
});

// ---- The keys at the bottom

// What the bottom of the launcher shows, a key beside each.
const keys = () => screen.queryAllByRole("button", { hidden: false }).map(seen);

test("says the keys in words, at the bottom and in the actions", async () => {
  answer = () => [notes];
  await start();
  await show();
  const buttons = screen.queryAllByRole("button", { hidden: false });
  expect(buttons.map(heard)).toEqual(["開く リターン", "アクション コマンド K"]);
  await pressCommandK();
  expect(screen.queryAllByRole("menuitem").map(heard)[0]).toBe("開く リターン");
});

test.each<[string, Hit, string[]]>([
  ["an app", notes, ["開く ↵", "アクション ⌘K"]],
  ["a setting", displays, ["開く ↵"]],
  ["what is done at once", log, ["実行 ↵"]],
  ["what lacks a permission", { ...displays, lacksPermission: true }, ["許可を設定 ↵"]],
])("shows the keys of %s", async (_, hit, shown) => {
  answer = () => [hit];
  await start();
  await show();
  expect(keys()).toEqual(shown);
});

test("shows the keys of the selected row as the selection moves", async () => {
  answer = () => [notes, displays];
  await start();
  await show();
  press({ key: "ArrowDown" });
  expect(keys()).toEqual(["開く ↵"]);
});

test("shows the keys of an answer, and none where there is nothing to do", async () => {
  calculate("128*30");
  answer = (query) => (query === "" ? everyApp : []);
  await start();
  await show();
  await type("128*30");
  expect(keys()).toEqual(["コピー ↵", "アクション ⌘K"]);

  calculation = () => ({ state: "other" });
  await type("zzz");
  expect(told()).toBe("見つかりません");
  expect(keys()).toEqual([]);
  // The room for them stays, so that the launcher is as tall as with one row.
  expect(document.querySelector(".footer")).not.toBeNull();

  calculate("128*30");
  await type("128*");
  expect(document.querySelector(".footer")).toBeNull();
});

test("tells assistive technology of no keys while the launcher is hidden", async () => {
  await start();
  expect(keys()).toEqual([]);
  await show();
  expect(keys()).toHaveLength(2);
  await hide();
  expect(keys()).toEqual([]);
});

test("does what Enter does on a click on its key, which is not there while the actions are open", async () => {
  await start();
  await show();
  await pressCommandK();
  expect(keys()).toEqual(["アクション ⌘K"]);
  await pressInMenu({ key: "Escape" });

  await click(screen.getByRole("button", { name: /開く/ }));

  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: numbers.id }]);
});

test("opens and closes the actions with their button", async () => {
  await start();
  await show();
  const button = screen.getByRole("button", { name: /アクション/ });
  expect(button.getAttribute("aria-expanded")).toBe("false");

  await click(button);
  expect(menuItems()).toEqual(["開く ↵", "終了", "強制終了"]);
  expect(button.getAttribute("aria-expanded")).toBe("true");

  await click(button);
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(searchInput());
});

test("calls off uninstalling an app when the button closes the actions before its files are found", async () => {
  actions = () => ["uninstall"];
  await start();
  await pressCommandK();
  await pressInMenu({ key: "ArrowDown" });
  await pressInMenu({ key: "Enter" });
  await pressInMenu({ key: "ArrowUp" });
  await pressInMenu({ key: "Enter" });
  expect(callsOf("run_item")).toEqual([]);
  expect(callsOf("leave_uninstall")).toEqual([]);

  await click(screen.getByRole("button", { name: /アクション/ }));

  expect(callsOf("leave_uninstall")).toHaveLength(1);
  expect(menu()).toBeNull();
});

// ---- Under the clipboard history

async function cover() {
  await act(async () => {
    await emit("launcher-covered");
  });
}

async function uncover() {
  await act(async () => {
    await emit("launcher-uncovered");
  });
}

const isCovered = () => document.querySelector(".launcher")?.hasAttribute("data-covered");
const caretLine = () => document.querySelector<HTMLElement>(".caret-line");

test("closes what can be done with an item as the history covers the launcher", async () => {
  await start();
  await show();
  await pressCommandK();
  expect(menu()).not.toBeNull();

  await cover();

  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(searchInput());
});

test("is fainter under the history, where nothing in its list is pressed or read", async () => {
  await start();
  await show();
  expect(pointedAt()).toBe("Numbers");

  await cover();

  expect(isCovered()).toBe(true);
  expect(list().getAttribute("aria-hidden")).toBe("true");
  expect(searchInput().hasAttribute("aria-activedescendant")).toBe(false);
  // What is typed stays as dark as it was.
  expect(style).toMatch(
    /\.launcher\[data-covered\] > :not\(\.search\) \{[^}]*\sopacity: 0\.5;[^}]*\spointer-events: none;/,
  );
  expect(style).toMatch(
    /\.launcher\[data-covered\] \.hit\[aria-selected="true"\] \{[^}]*\sbackground: none;/,
  );

  await uncover();

  expect(isCovered()).toBe(false);
  expect(pointedAt()).toBe("Numbers");
});

test("draws the cursor of the input itself under the history, where it was", async () => {
  await start();
  await show();
  await type("npm zod");
  searchInput().setSelectionRange(4, 4);

  await cover();

  const [before, cursor, after] = Array.from(caretLine()?.children ?? []);
  expect(caretLine()?.hidden).toBe(false);
  expect(before.textContent).toBe("npm ");
  expect(cursor.tagName).toBe("I");
  expect(after.textContent).toBe("zod");
  expect(caretLine()?.getAttribute("aria-hidden")).toBe("true");

  await uncover();

  expect(caretLine()).toBeNull();
});

test("draws the cursor after what an input method finished as the history covered it", async () => {
  await start();
  await show();
  await type("にほ");
  await cover();

  await type("日本");

  const [before] = Array.from(caretLine()?.children ?? []);
  expect(before.textContent).toBe("日本");
});

test("draws no cursor of its own while text is selected in the input", async () => {
  await start();
  await show();
  await type("npm zod");
  searchInput().setSelectionRange(0, 3);

  await cover();

  expect(caretLine()?.hidden).toBe(true);
});

test("is as it always is when it shows again after it hid under the history", async () => {
  await start();
  await show();
  await cover();

  await hide();
  await show();

  expect(isCovered()).toBe(false);
  expect(caretLine()).toBeNull();
  expect(pointedAt()).toBe("Numbers");
});
