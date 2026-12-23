import type { Channel } from "@tauri-apps/api/core";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type { Hotkeys, InUse } from "../backend";
import { firstHotkeys } from "../testing";
import { HotkeyRow } from "./parts";

const taken: InUse = {
  hotkey: "⇧ ⌘ V",
  by: "clipboardHistory",
  app: null,
  replaceable: true,
};

let calls: string[];
// Says that the keys that were pressed are in use.
let refuse: (inUse: InUse) => void;
// Ends choosing with the hotkeys as they are then.
let end: (hotkeys: Hotkeys) => Promise<void>;

beforeEach(() => {
  calls = [];
  mockIPC((command, args) => {
    calls.push(command);
    if (command !== "choose_hotkey") return;
    const { inUse } = args as { inUse: Channel<InUse> };
    refuse = (told) => act(() => inUse.onmessage(told));
    return new Promise((resolve) => {
      end = (hotkeys) => act(async () => resolve({ how: "chosen", hotkeys }));
    });
  });
});

const names = {
  launcher: "ランチャーを開く",
  clipboardHistory: "履歴を開く",
  switcher: "ウィンドウを切り替える",
};

function show(action: keyof typeof names, hotkey: string | null, required = false) {
  const onChosen = vi.fn();
  render(
    <HotkeyRow
      name={names[action]}
      action={action}
      required={required}
      hotkeys={{ ...firstHotkeys, [action]: hotkey }}
      onChosen={onChosen}
    />,
  );
  return onChosen;
}

function field() {
  return screen.getByRole("button", { name: /を開く/ });
}

function button(name: string) {
  return screen.queryByRole("button", { name });
}

// As a click does, which the page hears of first.
function press(pressed: HTMLElement) {
  fireEvent.pointerDown(pressed);
  fireEvent.click(pressed);
}

test("an action without a hotkey says so, and can be given one", async () => {
  const onChosen = show("clipboardHistory", null);
  expect(screen.getByRole("button", { name: "履歴を開く なし" })).toBe(field());
  press(field());
  expect(field().textContent).toBe("キーを押してください");
  const chosen = { ...firstHotkeys, clipboardHistory: "⌥ H" };
  await end(chosen);
  expect(onChosen).toHaveBeenCalledWith(chosen);
});

test("the hotkey can be removed while it waits for keys", () => {
  show("clipboardHistory", "⇧ ⌘ V");
  expect(button("なしにする")).toBeNull();
  press(field());
  press(button("なしにする")!);
  expect(calls).toEqual(["choose_hotkey", "remove_hotkey"]);
  expect(document.activeElement).toBe(field());
});

test("the second click of a double click on the button does not choose again", async () => {
  show("clipboardHistory", "⇧ ⌘ V");
  press(field());
  press(button("なしにする")!);
  await end({ ...firstHotkeys, clipboardHistory: null });
  fireEvent.click(field(), { detail: 2 });
  expect(calls).toEqual(["choose_hotkey", "remove_hotkey"]);
});

test.each<[string, string | null, boolean]>([
  ["there is none", null, false],
  ["the action always has one", "⇧ ⌘ V", true],
])("no hotkey can be removed when %s", (_when, hotkey, required) => {
  show("clipboardHistory", hotkey, required);
  press(field());
  expect(button("なしにする")).toBeNull();
});

test("keys that are in use can be taken from the action that has them", async () => {
  show("launcher", "⌥ H");
  press(field());
  refuse(taken);
  expect(screen.getByRole("alert").textContent).toBe("⇧ ⌘ V はクリップボード履歴で使用中");
  press(button("置き換える")!);
  expect(calls).toEqual(["choose_hotkey", "replace_hotkey"]);
  expect(document.activeElement).toBe(field());
  await end({ ...firstHotkeys, launcher: "⇧ ⌘ V", clipboardHistory: null });
  expect(screen.queryByRole("alert")).toBeNull();
});

test("a press on what is said, and not on a button, stops it", () => {
  show("launcher", "⌥ H");
  press(field());
  refuse(taken);
  fireEvent.pointerDown(screen.getByRole("alert"));
  expect(calls).toEqual(["choose_hotkey", "stop_choosing_hotkey"]);
});

// Tab ends the waiting, and they are gone then with the keyboard on them.
test("Tab goes by the buttons that are there only while it waits", () => {
  show("launcher", "⌥ H");
  press(field());
  refuse(taken);
  expect(button("置き換える")).not.toBeNull();
  const reached = screen.getAllByRole("button").filter((one) => one.tabIndex === 0);
  expect(reached).toEqual([field()]);
});
