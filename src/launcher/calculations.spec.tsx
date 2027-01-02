// What the launcher does with a calculation. What it comes to is worked out in Rust.

import { emit } from "@tauri-apps/api/event";
import { act, fireEvent, screen } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import {
  calculate,
  callsOf,
  chosenAction,
  everyApp,
  everyName,
  hide,
  listed,
  menu,
  menuItems,
  notes,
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
  typeInActions,
} from "./testing";

beforeEach(standInForRust);

const taken = () => callsOf("take_answer").map((call) => call.args);

test("lists what a calculation comes to above the apps, selected, and copies it on Enter", async () => {
  calculate("128*30");
  rust.answer = () => [notes];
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
  rust.answer = () => [notes];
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
  rust.calculation = () => ({ state: "other" });
  await act(async () => void emit("items-changed"));
  press({ key: "Enter", repeat: true });

  expect(taken()).toHaveLength(1);
  expect(callsOf("run_item")).toEqual([]);
});

test("pastes an answer no more once the user does something else before", async () => {
  calculate("128*30");
  rust.taking = () => new Promise(() => {});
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
  rust.taking = () => new Promise(() => {});
  await start();
  await type("128*30");

  press({ key: "Enter", metaKey: true });
  press({ key: "Enter", metaKey: true, repeat: true });

  expect(taken()).toHaveLength(1);
  expect(callsOf("stop_taking")).toEqual([]);
});

test("copies an answer whatever is pressed before Enter is up, as Command+V can be", async () => {
  calculate("128*30");
  rust.taking = () => new Promise(() => {});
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
    () => (rust.taking = () => Promise.reject(new Error("not now"))),
    async () => {},
  ],
  ["the launcher was hidden before", () => (rust.taking = () => new Promise(() => {})), hide],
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
  rust.answer = () => new Promise(() => {});
  await type("128*301");

  press({ key: "Enter" });

  expect(taken()).toEqual([{ answer: "3840", how: "copy" }]);
});

test("shows the input alone while a calculation is typed that finds no app", async () => {
  calculate("128*30");
  rust.answer = (query) => (query === "" ? everyApp : []);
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
  rust.answer = () => new Promise(() => {});

  await hide();

  expect(listed()).toEqual(everyName);
});

test.each([
  { name: "copies on Enter", keys: [{ key: "Enter" }], how: "copy" },
  { name: "pastes on Enter", keys: [{ key: "ArrowDown" }, { key: "Enter" }], how: "paste" },
  { name: "pastes on ⌘Enter", keys: [{ key: "Enter", metaKey: true }], how: "paste" },
  { name: "pastes once it is found", typed: "paste", keys: [{ key: "Enter" }], how: "paste" },
])("lists what can be done with an answer on ⌘K, and $name", async ({ typed, keys, how }) => {
  calculate("128*30");
  await start();
  await type("128*30");
  await pressCommandK();
  expect(menuItems()).toEqual(["コピー ↵", "貼り付け ⌘↵"]);
  expect(chosenAction()).toBe("コピー ↵");
  expect(callsOf("item_actions")).toEqual([]);

  if (typed) await typeInActions(typed);
  for (const key of keys) await pressInMenu(key);

  expect(taken()).toEqual([{ answer: "3840", how }]);
  // Nothing may come of it, as when it cannot be put on the clipboard.
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(searchInput());
});

test("keeps the actions of an answer until it is taken, and takes nothing once they close", async () => {
  calculate("128*30");
  rust.taking = () => new Promise(() => {});
  await start();
  await type("128*30");
  await pressCommandK();
  await pressInMenu({ key: "Enter", metaKey: true });
  expect(menu()).not.toBeNull();

  await pressInMenu({ key: "Escape" });
  expect(menu()).toBeNull();
  expect(callsOf("stop_taking")).toHaveLength(1);
});
