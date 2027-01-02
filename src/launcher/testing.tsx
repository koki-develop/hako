// What the specs of the launcher share: a stand-in for Rust, and what a user does and sees.

import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, configure, fireEvent, render, screen } from "@testing-library/react";
import { expect, vi } from "vitest";

import { seen } from "../shared/page/testing";
import type { Calculation, Lack } from "./backend";
import Launcher from "./Launcher";

export type Hit = {
  id: string;
  name: string;
  icon: string;
  place: string | null;
  inside: boolean;
  lacks?: Lack | null;
  opens?: boolean;
  hotkey?: string | null;
};
// An app says nothing of where it is.
export const alone = { place: null, inside: false };
export const notes: Hit = {
  name: "メモ",
  id: "app:/System/Applications/Notes.app",
  icon: "icon://localhost/%2FSystem%2FApplications%2FNotes%2Eapp?v=1",
  ...alone,
};
export const numbers: Hit = {
  name: "Numbers",
  id: "app:/Applications/Numbers.app",
  icon: "icon://localhost/%2FApplications%2FNumbers%2Eapp?v=2",
  ...alone,
};
export const nova: Hit = {
  name: "Nova",
  id: "app:/Applications/Nova.app",
  icon: "icon://localhost/%2FApplications%2FNova%2Eapp?v=3",
  ...alone,
};
export const calendar: Hit = {
  name: "カレンダー",
  id: "app:/System/Applications/Calendar.app",
  icon: "icon://localhost/%2FSystem%2FApplications%2FCalendar%2Eapp?v=4",
  ...alone,
};
export const displays: Hit = {
  name: "ディスプレイ",
  id: "setting:displays",
  icon: "icon://localhost/displays",
  place: "システム設定",
  inside: false,
};
export const log: Hit = {
  name: "ログの書き出し",
  id: "command:log",
  icon: "/log.svg",
  place: "Hako",
  inside: false,
  opens: false,
};
// An item as Rust gives it: it opens and has no hotkey unless it says otherwise, and only
// apps and what Hako does have actions.
export function itemOf(hit: Hit) {
  const hasActions = /^(app|command|window|update):/.test(hit.id);
  return { opens: true, lacks: null, hasActions, hotkey: null, ...hit };
}
// What Rust lists for an empty input: every app, the ones used lately first.
export const everyApp: Hit[] = [numbers, calendar, notes, nova];
export const everyName = ["Numbers", "カレンダー", "メモ", "Nova"];
// App 01 to App 30: more apps than the seven the list shows at once.
export const many: Hit[] = Array.from({ length: 30 }, (_, index) => {
  const name = `App ${String(index + 1).padStart(2, "0")}`;
  return {
    id: `app:/Applications/${name}.app`,
    name,
    icon: `icon://localhost/${index + 1}`,
    ...alone,
  };
});

// What Rust was asked, and what it answers. A test changes the answers.
export const rust = {
  calls: [] as { command: string; args: Record<string, unknown> }[],
  // What search_items answers. A test can hand back a promise to decide when the
  // answer arrives.
  answer: (_query: string): Hit[] | Promise<Hit[]> => [],
  // What search_items says the text is as a calculation.
  calculation: (_query: string): Calculation => ({ state: "other" }),
  // Whether every kind of item had been listed, which search_items says with
  // each answer.
  complete: true,
  // Whether an item can be given a hotkey, among its actions.
  canHaveHotkeys: false,
  // What item_actions answers. A test can hand back a promise to decide when.
  actions: (_id: string): string[] | Promise<string[]> => [],
  // What take_answer answers, once the answer is taken.
  taking: (): Promise<void> | void => {},
};

// Stands in for Rust, before each test. The mock before is left in place rather than
// cleared, because the component stops listening through it after unmount.
export function standInForRust() {
  // The page keeps its list from assistive technology while the launcher is
  // hidden, as it is from the start. A test looks at the list all the same.
  configure({ defaultHidden: true });
  rust.calls = [];
  rust.answer = (query) => (query.trim() === "" ? everyApp : [notes, numbers, nova]);
  rust.calculation = () => ({ state: "other" });
  rust.complete = true;
  rust.actions = () => ["quit", "forceQuit"];
  rust.canHaveHotkeys = false;
  rust.taking = () => {};
  mockIPC(
    (command, args) => {
      rust.calls.push({ command, args: args as Record<string, unknown> });
      if (command === "search_items") {
        const { query } = args as { query: string };
        const said = { complete: rust.complete, calculation: rust.calculation(query) };
        return Promise.resolve(rust.answer(query)).then((hits) => ({
          hits: hits.map(itemOf),
          ...said,
        }));
      }
      if (command === "hotkey_of_item" && rust.canHaveHotkeys)
        return Promise.resolve({ id: (args as { id: string }).id, hotkey: null });
      if (command === "choose_hotkey") return new Promise(() => {});
      if (command === "take_answer") return rust.taking();
      if (command === "item_actions") {
        return Promise.resolve(rust.actions((args as { id: string }).id)).then((all) =>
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
}

// Shows the launcher's page and waits for its list for an empty input, which
// it asks for once it listens to Rust.
export async function start() {
  render(<Launcher />);
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

export function searchInput(): HTMLInputElement {
  return screenInput();
}

export async function type(text: string) {
  await act(async () => {
    fireEvent.change(searchInput(), { target: { value: text } });
  });
}

// Fires a key on the input and says whether the page let the browser act on it.
export function press(init: KeyboardEventInit & { keyCode?: number }): boolean {
  return fireEvent.keyDown(searchInput(), init);
}

export function listed(): string[] {
  return screenRows().map((option) => option.textContent ?? "");
}

export function selected(): string | undefined {
  return screenRows().find((option) => option.getAttribute("aria-selected") === "true")
    ?.textContent;
}

// What the input tells assistive technology is selected: the text of the row
// it points at, which has to be one that assistive technology can read.
export function pointedAt(): string | undefined {
  const id = searchInput().getAttribute("aria-activedescendant");
  if (id === null) return undefined;
  const row = document.getElementById(id);
  expect(screen.queryAllByRole("option", { hidden: false })).toContain(row);
  return row?.textContent;
}

// What the page shows in the place of its list, which assistive technology can read there.
export function told(): string {
  return screen.queryByText("見つかりません", { ignore: "[aria-hidden] *" })?.textContent ?? "";
}

export function callsOf(command: string): typeof rust.calls {
  return rust.calls.filter((call) => call.command === command);
}

// What the page asked of Rust besides the list, which it asks for from the
// start.
export function asked(): string[] {
  return rust.calls.map(({ command }) => command).filter((command) => command !== "search_items");
}

export async function hide() {
  await act(async () => {
    await emit("launcher-hidden");
  });
}

export async function show() {
  await act(async () => {
    await emit("launcher-shown");
  });
}

export async function itemsChanged() {
  await act(async () => {
    await emit("items-changed");
  });
}

// Presses ctrl+n as many times.
export function down(times: number) {
  for (let i = 0; i < times; i++) press({ key: "n", ctrlKey: true });
}

// What scrolls the apps.
export function list(): HTMLElement {
  const scroller = screen.getByRole("listbox").parentElement;
  if (!scroller) throw new Error("the list is not in the page");
  return scroller;
}

// Scrolls the list as a wheel or a drag does: the list is already there when
// the page hears of it.
export function scrollByHand(top: number) {
  list().scrollTop = top;
  fireEvent.scroll(list());
}

// Rust says that this text comes to 3,840, which is copied without the comma.
export function calculate(text: string) {
  rust.calculation = (query) =>
    query === text
      ? { state: "answer", shown: "3,840", copied: "3840" }
      : { state: query === "" ? "other" : "unfinished" };
}

// Says each icon on the page has loaded, as WebKit does once Rust answers.
export async function loadIcons() {
  await act(async () => {
    for (const icon of document.querySelectorAll("img")) fireEvent.load(icon);
  });
}

export const COMMAND_K = { key: "k", metaKey: true };

export async function pressCommandK() {
  await act(async () => void press(COMMAND_K));
}

// Fires a key where the keyboard is.
export async function pressInMenu(init: KeyboardEventInit) {
  await act(async () => void fireEvent.keyDown(document.activeElement ?? document.body, init));
}

// Presses the button of the mouse on an element, and lets go.
export async function click(element: Element, button = 0) {
  await act(async () => void fireEvent.mouseDown(element, { button }));
  if (button === 0) await act(async () => void fireEvent.click(element));
}

// What the bottom of the launcher shows, a key beside each.
export const keys = () => screen.queryAllByRole("button", { hidden: false }).map(seen);

export async function cover() {
  await act(async () => {
    await emit("launcher-covered");
  });
}

export async function uncover() {
  await act(async () => {
    await emit("launcher-uncovered");
  });
}

export const caretLine = () => document.querySelector<HTMLElement>(".caret-line");

// The actions that are drawn in a way.
export function drawn(as: string): (string | null)[] {
  const names = document.querySelectorAll(`.action[data-${as}] .action-name`);
  return Array.from(names, (name) => name.textContent);
}

// What is done with what is selected, as it is open: the list, a question or the choice of a hotkey.
export const menu = () =>
  document.querySelector<HTMLElement>(".actions-place:not([data-pending], [data-gone]) > .actions");

const inActions = (element: Element) => element.closest(".actions-place") !== null;

export const menuRows = () =>
  Array.from(menu()?.querySelectorAll<HTMLElement>('[role="option"], [role="menuitem"]') ?? []);

export const menuItems = () => menuRows().map(seen);

// The one that Enter does, which the input of the list points at, or has the keyboard itself.
export function chosenAction(): string | undefined {
  const at = document.activeElement?.getAttribute("aria-activedescendant");
  const pointedAt = at ? document.getElementById(at) : document.activeElement;
  return seen(menuRows().find((row) => row === pointedAt));
}

// The input that makes the list shorter, which is there before the list is.
export const actionsInput = () =>
  screen
    .queryAllByRole<HTMLInputElement>("combobox", { hidden: true })
    .find((input) => inActions(input) && input.closest("[data-gone]") === null);

export async function typeInActions(text: string) {
  await act(async () => void fireEvent.change(actionsInput()!, { target: { value: text } }));
}

// The input of a screen and its rows, which those of the actions are none of.
export const screenInput = () =>
  screen.getAllByRole<HTMLInputElement>("combobox").find((input) => !inActions(input))!;

export const screenRows = () => screen.queryAllByRole("option").filter((row) => !inActions(row));
