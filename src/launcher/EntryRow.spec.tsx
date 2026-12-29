import { emit } from "@tauri-apps/api/event";
import { act, fireEvent, screen } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import { heard } from "../shared/page/testing";
import type { Lack } from "./backend";
import {
  calculate,
  calendar,
  displays,
  hide,
  Hit,
  itemsChanged,
  listed,
  notes,
  nova,
  numbers,
  press,
  rust,
  selected,
  show,
  standInForRust,
  start,
  type,
} from "./testing";

beforeEach(standInForRust);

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

const nightShift: Hit = {
  name: "Night Shift",
  id: "setting:displays?night/Night Shift",
  icon: "icon://localhost/displays",
  place: "システム設定 › ディスプレイ",
  inside: true,
};

test("shows where a setting is after its name, and nothing after that of an app", async () => {
  rust.answer = () => [notes, displays, nightShift];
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
  rust.answer = () => [notes, displays, nightShift];
  await start();

  await type("n");

  const small = screen
    .getAllByRole("option")
    .map((option) => option.querySelector("img")?.classList.contains("inside"));
  expect(small).toEqual([false, false, true]);
});

test("keeps the image of a row whose icon has a new address, so that it shows the icon it had until the new one loads", async () => {
  await start();
  const icon = (name: string) =>
    screen.getByRole("option", { name }).querySelector("img") as HTMLImageElement;
  const notesBefore = icon("メモ");
  // The look of the Mac changed for Notes alone: its icon has a new address.
  const restyled: Hit = { ...notes, icon: `${notes.icon}.1` };
  rust.answer = () => [numbers, calendar, restyled, nova];

  await itemsChanged();

  expect(icon("メモ")).toBe(notesBefore);
  expect(icon("メモ").getAttribute("src")).toBe(restyled.icon);
});

const history: Hit = {
  name: "クリップボード履歴",
  id: "command:clipboard-history",
  icon: "/clipboard-history.svg",
  place: "Hako",
  inside: false,
  hotkey: "⇧ ⌘ V",
};

test.each<[Lack, string]>([
  ["permission", "権限が必要"],
  ["ai", "有効化が必要"],
])("an item that lacks %s says so, and running it is left to Rust", async (lacks, says) => {
  const lacking: Hit = { ...history, hotkey: null, lacks };
  rust.answer = () => [lacking, notes];
  await start();
  expect(listed()).toEqual([`クリップボード履歴 Hako ${says}`, "メモ"]);

  press({ key: "Enter" });
  expect(rust.calls.filter(({ command }) => command === "run_item")).toEqual([
    { command: "run_item", args: { id: history.id } },
  ]);

  // It has it now, and Rust says that the items changed.
  rust.answer = () => [{ ...lacking, lacks: null }, notes];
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
  rust.answer = () => [{ ...notes, hotkey: "⌥ N" }, history, numbers];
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
  rust.answer = () => [history];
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
  rust.answer = () => [{ ...notes, hotkey }];
  await start();
  expect(keysInRows()).toEqual([keys]);
});

test("has the hotkey between where an item is and that it lacks a permission", async () => {
  rust.answer = () => [{ ...history, lacks: "permission" }];
  await start();
  expect(read()).toEqual(["クリップボード履歴 Hako シフト コマンド V 権限が必要"]);
});

test("follows a hotkey that changes, goes and comes to another item, with the selection as it was", async () => {
  rust.answer = () => [notes, history];
  await start();
  await type("n");
  press({ key: "ArrowDown" });
  expect(read()).toEqual(["メモ", "クリップボード履歴 Hako シフト コマンド V"]);

  rust.answer = () => [notes, { ...history, hotkey: "⌃ H" }];
  await itemsChanged();
  expect(read()).toEqual(["メモ", "クリップボード履歴 Hako コントロール H"]);

  rust.answer = () => [
    { ...notes, hotkey: "⌃ H" },
    { ...history, hotkey: null },
  ];
  await itemsChanged();
  expect(selected()).toBe("クリップボード履歴 Hako");
  press({ key: "ArrowUp" });
  expect(read()).toEqual(["メモ コントロール H", "クリップボード履歴 Hako"]);
});

test("has a hotkey that changed while the launcher was hidden as it shows", async () => {
  rust.answer = () => [{ ...notes, hotkey: "⌥ N" }];
  await start();
  await hide();
  rust.answer = () => [{ ...notes, hotkey: "⌥ M" }];
  await itemsChanged();
  await show();
  expect(keysInRows()).toEqual([["⌥", "M"]]);
});

test("keeps the hotkey of the row while its actions are open", async () => {
  rust.answer = () => [{ ...notes, hotkey: "⌥ N" }];
  await start();
  await show();
  press({ key: "k", metaKey: true });
  await act(async () => {});
  expect(screen.getByRole("menu")).not.toBeNull();
  expect(keysInRows()).toEqual([["⌥", "N"]]);
});
