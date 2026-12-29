import type { Channel } from "@tauri-apps/api/core";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type { Action, Hotkeys, InUse } from "../shared/page/backend";
import { firstHotkeys, heard, seen } from "../shared/page/testing";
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
    if (command === "remove_hotkey_of") {
      const { action } = args as { action: Action };
      return { ...firstHotkeys, [action]: null };
    }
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
  expect(field().textContent).toBe("キーを入力");
  const chosen = { ...firstHotkeys, clipboardHistory: "⌥ H" };
  await end(chosen);
  expect(onChosen).toHaveBeenCalledWith(chosen);
});

test("the hotkey can be removed without waiting for keys", async () => {
  const onChosen = show("clipboardHistory", "⇧ ⌘ V");
  await act(async () => press(button("ホットキーを解除")!));
  expect(calls).toEqual(["remove_hotkey_of"]);
  expect(onChosen).toHaveBeenCalledWith({ ...firstHotkeys, clipboardHistory: null });
  expect(document.activeElement).toBe(field());
  // The second click of a double click on the button.
  fireEvent.click(field(), { detail: 2 });
  expect(calls).toEqual(["remove_hotkey_of"]);
});

test("the hotkey can be removed while it waits for keys", () => {
  show("clipboardHistory", "⇧ ⌘ V");
  press(field());
  press(button("ホットキーを解除")!);
  expect(calls).toEqual(["choose_hotkey", "remove_hotkey"]);
  expect(document.activeElement).toBe(field());
});

test("the second click of a double click on the button does not choose again", async () => {
  show("clipboardHistory", "⇧ ⌘ V");
  press(field());
  press(button("ホットキーを解除")!);
  await end({ ...firstHotkeys, clipboardHistory: null });
  fireEvent.click(field(), { detail: 2 });
  expect(calls).toEqual(["choose_hotkey", "remove_hotkey"]);
});

test.each<[string, string | null, boolean]>([
  ["there is none", null, false],
  ["the action always has one", "⇧ ⌘ V", true],
])("no hotkey can be removed when %s", (_when, hotkey, required) => {
  show("clipboardHistory", hotkey, required);
  expect(button("ホットキーを解除")).toBeNull();
  press(field());
  expect(button("ホットキーを解除")).toBeNull();
});

test("keys that are in use can be taken from the action that has them", async () => {
  show("launcher", "⌥ H");
  press(field());
  refuse(taken);
  expect(seen(screen.getByRole("alert"))).toBe("⇧ ⌘ V はクリップボード履歴で使用中");
  expect(heard(screen.getByRole("alert"))).toBe("シフト コマンド V はクリップボード履歴で使用中");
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

test("the keys held down show as soon as they are, and are read as nothing but waiting", () => {
  show("clipboardHistory", "⇧ ⌘ V");
  press(field());
  fireEvent.keyDown(field(), { key: "Alt", altKey: true });
  expect(field().textContent).toBe("⌥");
  fireEvent.keyDown(field(), { key: "Shift", altKey: true, shiftKey: true });
  expect(field().textContent).toBe("⌥ ⇧");
  expect(screen.getByRole("button", { name: "履歴を開く キーを入力" })).toBe(field());
  fireEvent.keyUp(field(), { key: "Alt", shiftKey: true });
  expect(field().textContent).toBe("⇧");
  fireEvent.keyUp(field(), { key: "Shift" });
  expect(field().textContent).toBe("キーを入力");
});

test("keys held down while it does not wait leave the hotkey shown", () => {
  show("clipboardHistory", "⇧ ⌘ V");
  fireEvent.keyDown(field(), { key: "Alt", altKey: true });
  expect(seen(field())).toBe("⇧ ⌘ V");
});

// Tab ends the waiting, and what is there only meanwhile would go with the keyboard on it.
test("Tab reaches the button that removes the hotkey, but none while it waits", () => {
  show("launcher", "⌥ H");
  expect(button("ホットキーを解除")!.tabIndex).toBe(0);
  press(field());
  refuse(taken);
  expect(button("置き換える")).not.toBeNull();
  const reached = screen.getAllByRole("button").filter((one) => one.tabIndex === 0);
  expect(reached).toEqual([field()]);
});
