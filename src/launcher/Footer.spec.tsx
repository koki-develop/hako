import { screen } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import { heard } from "../shared/page/testing";
import {
  calculate,
  callsOf,
  click,
  displays,
  everyApp,
  hide,
  Hit,
  keys,
  log,
  menu,
  menuItems,
  menuRows,
  notes,
  numbers,
  press,
  pressCommandK,
  pressInMenu,
  rust,
  searchInput,
  show,
  standInForRust,
  start,
  told,
  type,
} from "./testing";

beforeEach(standInForRust);

test("says the keys in words, at the bottom and in the actions", async () => {
  rust.answer = () => [notes];
  await start();
  await show();
  const buttons = screen.queryAllByRole("button", { hidden: false });
  expect(buttons.map(heard)).toEqual(["開く リターン", "アクション コマンド K"]);
  await pressCommandK();
  expect(menuRows().map(heard)[0]).toBe("開く リターン");
});

test.each<[string, Hit, string[]]>([
  ["an app", notes, ["開く ↵", "アクション ⌘K"]],
  ["a setting", displays, ["開く ↵"]],
  ["what is done at once", log, ["実行 ↵", "アクション ⌘K"]],
  ["what lacks a permission", { ...displays, lacks: "permission" }, ["権限を設定 ↵"]],
  ["what waits for the AI features", { ...displays, lacks: "ai" }, ["有効化 ↵"]],
])("shows the keys of %s", async (_, hit, shown) => {
  rust.answer = () => [hit];
  await start();
  await show();
  expect(keys()).toEqual(shown);
});

test("shows the keys of the selected row as the selection moves", async () => {
  rust.answer = () => [notes, displays];
  await start();
  await show();
  press({ key: "ArrowDown" });
  expect(keys()).toEqual(["開く ↵"]);
});

test("shows the keys of an answer, and none where there is nothing to do", async () => {
  calculate("128*30");
  rust.answer = (query) => (query === "" ? everyApp : []);
  await start();
  await show();
  await type("128*30");
  expect(keys()).toEqual(["コピー ↵", "アクション ⌘K"]);

  rust.calculation = () => ({ state: "other" });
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
  rust.actions = () => ["uninstall"];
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
