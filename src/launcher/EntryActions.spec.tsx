import { emit } from "@tauri-apps/api/event";
import { act, fireEvent, screen } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import {
  actionsInput,
  calendar,
  callsOf,
  chosenAction,
  click,
  COMMAND_K,
  cover,
  displays,
  hide,
  itemsChanged,
  log,
  menu,
  menuItems,
  nova,
  numbers,
  press,
  pressCommandK,
  pressInMenu,
  rust,
  screenRows,
  searchInput,
  show,
  standInForRust,
  start,
  type,
  typeInActions,
} from "./testing";

beforeEach(standInForRust);

test("lists what can be done with the selected app on ⌘K, with the first selected", async () => {
  await start();
  press({ key: "ArrowDown" });

  await pressCommandK();

  expect(callsOf("item_actions").map((call) => call.args)).toEqual([{ id: calendar.id }]);
  expect(menuItems()).toEqual(["開く ↵", "終了", "強制終了"]);
  expect(chosenAction()).toBe("開く ↵");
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
  rust.answer = () => [nova, numbers];
  await act(async () => void emit("items-changed"));
  expect(screenRows().find((row) => row.ariaSelected === "true")!.textContent).toBe(numbers.name);

  await pressInMenu({ key: "Enter" });

  expect(callsOf("run_item").map((call) => call.args.id)).toEqual([numbers.id]);
});

test.each([
  ["a setting", displays],
  ["what Hako can do", log],
])("opens nothing on ⌘K for %s, which has no actions", async (_, hit) => {
  rust.answer = () => [hit];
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

test.each([
  ["another app", () => screenRows()[1]],
  ["the input", searchInput],
])("only closes the actions on a press on %s", async (_, target) => {
  await start();
  await pressCommandK();
  await click(target());
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(searchInput());
  expect(callsOf("run_item")).toEqual([]);

  await click(screenRows()[1]);
  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: calendar.id }]);
});

test("closes the actions on a right click, after which a click opens an app", async () => {
  await start();
  await pressCommandK();
  await click(searchInput(), 2);
  expect(menu()).toBeNull();

  await click(screenRows()[1]);
  expect(callsOf("run_item").map((call) => call.args)).toEqual([{ id: calendar.id }]);
});

test("closes the actions once the app is gone from the list", async () => {
  await start();
  await pressCommandK();
  rust.answer = () => [calendar, nova];
  await act(async () => void emit("items-changed"));
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(searchInput());
});

test("opens no app and moves nothing by the keys pressed before the actions are there", async () => {
  let list: (found: string[]) => void = () => {};
  rust.actions = () => new Promise((resolve) => (list = resolve));
  await start();
  await pressCommandK();
  await pressInMenu({ key: "ArrowDown" });
  await pressInMenu({ key: "Enter" });
  // Still held down.
  await pressInMenu({ ...COMMAND_K, repeat: true });
  expect(callsOf("run_item")).toEqual([]);

  await act(async () => list(["quit"]));
  expect(callsOf("item_actions").map((call) => call.args)).toEqual([{ id: numbers.id }]);
  expect(menuItems()).toEqual(["開く ↵", "終了"]);
  expect(chosenAction()).toBe("開く ↵");
});

// Whether nothing of the actions is there, and the keyboard is where the text is.
function isBack() {
  return actionsInput() === undefined && document.activeElement === searchInput();
}

test.each<[string, () => Promise<unknown>]>([
  ["Escape", () => pressInMenu({ key: "Escape" })],
  ["⌘K", () => pressInMenu(COMMAND_K)],
  ["a press on a row", () => click(screenRows()[1])],
  [
    "the app being gone",
    () => {
      rust.answer = () => [calendar];
      return itemsChanged();
    },
  ],
  ["the clipboard history over it", cover],
  ["the launcher hiding", hide],
])("nothing opens after %s before the actions are there", async (_, leave) => {
  let list: (found: string[]) => void = () => {};
  rust.actions = () => new Promise((resolve) => (list = resolve));
  await start();
  await show();
  await pressCommandK();
  await typeInActions("q");
  expect(menu()).toBeNull();
  expect(isBack()).toBe(false);

  await leave();
  expect(isBack()).toBe(true);
  await act(async () => list(["quit"]));
  expect(isBack()).toBe(true);
  expect(menu()).toBeNull();
  expect(callsOf("run_item")).toEqual([]);
});

test("nothing opens once the row is there again that was gone as its actions were asked for", async () => {
  let list: (found: string[]) => void = () => {};
  rust.actions = () => new Promise((resolve) => (list = resolve));
  await start();
  const before = rust.answer;
  await pressCommandK();
  rust.answer = () => [calendar];
  await itemsChanged();
  rust.answer = before;
  await itemsChanged();
  await act(async () => list(["quit"]));
  expect(isBack()).toBe(true);
  expect(menu()).toBeNull();
});

test("nothing opens when Rust cannot say what can be done", async () => {
  rust.actions = () => Promise.reject(new Error("no"));
  await start();
  await pressCommandK();
  expect(isBack()).toBe(true);
  expect(menu()).toBeNull();
});

test("does an action by the keys that come with them", async () => {
  let list: (found: string[]) => void = () => {};
  rust.actions = () => new Promise((resolve) => (list = resolve));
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

test("text typed before the actions are there is for them", async () => {
  let list: (found: string[]) => void = () => {};
  rust.actions = () => new Promise((resolve) => (list = resolve));
  await start();
  await type("n");
  await pressCommandK();
  const input = actionsInput();
  expect(document.activeElement).toBe(input);
  fireEvent.compositionStart(input!);
  await typeInActions("しゅう");
  await act(async () => list(["forceQuit", "quit"]));
  // The same one, or what is composed in it would be cut off.
  expect(actionsInput()).toBe(input);
  expect(document.activeElement).toBe(input);
  expect(menuItems()).toEqual(["終了 ↵", "強制終了"]);
  expect(searchInput().value).toBe("n");
  fireEvent.compositionEnd(input!);

  await pressInMenu({ key: "Enter" });
  expect(callsOf("run_item")).toEqual([]);
  expect(callsOf("act_on_item").map(({ args }) => args.action)).toEqual(["quit"]);
});

test("opens no actions with no app selected, and none while an input method composes", async () => {
  await start();
  press({ ...COMMAND_K, isComposing: true });
  rust.answer = () => [];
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
  rust.actions = () => new Promise((resolve) => (list = resolve));
  await pressCommandK();
  await hide();
  await act(async () => list(["quit"]));
  expect(menu()).toBeNull();
});
