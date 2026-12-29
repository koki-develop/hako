import { emit } from "@tauri-apps/api/event";
import { act, fireEvent, screen } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import { seen } from "../shared/page/testing";
import {
  calendar,
  callsOf,
  click,
  COMMAND_K,
  displays,
  hide,
  log,
  menu,
  menuItems,
  notes,
  nova,
  numbers,
  press,
  pressCommandK,
  pressInMenu,
  rust,
  searchInput,
  standInForRust,
  start,
  type,
} from "./testing";

beforeEach(standInForRust);

test("lists what can be done with the selected app on ⌘K, with the first selected", async () => {
  await start();
  press({ key: "ArrowDown" });

  await pressCommandK();

  expect(callsOf("item_actions").map((call) => call.args)).toEqual([{ id: calendar.id }]);
  expect(menuItems()).toEqual(["開く ↵", "終了", "強制終了"]);
  expect(seen(document.activeElement)).toBe("開く ↵");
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
  expect(screen.getByRole("option", { selected: true }).textContent).toBe(numbers.name);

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
  press({ key: "ArrowDown" });
  press({ key: "Enter" });
  await pressCommandK();
  expect(callsOf("run_item")).toEqual([]);

  await act(async () => list(["quit"]));
  expect(callsOf("item_actions").map((call) => call.args)).toEqual([{ id: numbers.id }]);
  expect(menuItems()).toEqual(["開く ↵", "終了"]);
});

test("keeps the keys pressed before the actions are there from the input", async () => {
  rust.actions = () => new Promise(() => {});
  await start();
  await pressCommandK();

  for (const key of [{ key: "ArrowDown" }, { key: "Enter" }, COMMAND_K]) {
    expect(press(key)).toBe(false);
  }
  expect(press({ key: "a" })).toBe(true);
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

test("opens no actions when text was typed before they are there", async () => {
  let list: (found: string[]) => void = () => {};
  rust.actions = () => new Promise((resolve) => (list = resolve));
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
