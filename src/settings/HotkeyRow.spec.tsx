import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import type { InUse } from "../backend";
import type { Choosing } from "../useChoosing";
import { HotkeyRow } from "./parts";

const taken: InUse = { hotkey: "⇧ ⌘ V", by: "launcher", replaceable: true };

function choosing(now: Partial<Choosing> = {}) {
  return {
    choosing: true,
    inUse: null,
    start: vi.fn(),
    stop: vi.fn(),
    replace: vi.fn(),
    remove: vi.fn(),
    ...now,
  };
}

function show(hotkey: string | null, now: Choosing, required = false) {
  render(<HotkeyRow name="履歴を開く" hotkey={hotkey} required={required} choosing={now} />);
}

function field() {
  return screen.getByRole("button", { name: /^履歴を開く/ });
}

function button(name: string) {
  return screen.queryByRole("button", { name });
}

// As a click does, which the page hears of first.
function press(pressed: HTMLElement) {
  fireEvent.pointerDown(pressed);
  fireEvent.click(pressed);
}

test("an action without a hotkey says so, and can be given one", () => {
  const now = choosing({ choosing: false });
  show(null, now);
  expect(screen.getByRole("button", { name: "履歴を開く なし" })).toBe(field());
  press(field());
  expect(now.start).toHaveBeenCalledTimes(1);
});

test("the hotkey can be removed while it waits for keys", () => {
  const now = choosing();
  show("⇧ ⌘ V", now);
  press(button("なしにする")!);
  expect(now.remove).toHaveBeenCalledTimes(1);
  expect(now.stop).not.toHaveBeenCalled();
  expect(document.activeElement).toBe(field());
});

test.each<[string, string | null, boolean, boolean]>([
  ["it does not wait for keys", "⇧ ⌘ V", false, false],
  ["there is none", null, true, false],
  ["the action always has one", "⇧ ⌘ V", true, true],
])("no hotkey can be removed when %s", (_when, hotkey, waits, required) => {
  show(hotkey, choosing({ choosing: waits }), required);
  expect(button("なしにする")).toBeNull();
});

test("keys that are in use can be taken from the action that has them", () => {
  const now = choosing({ inUse: taken });
  show("⌥ H", now);
  expect(screen.getByRole("alert").textContent).toBe("⇧ ⌘ V はランチャーで使用中");
  press(button("置き換える")!);
  expect(now.replace).toHaveBeenCalledTimes(1);
  expect(now.stop).not.toHaveBeenCalled();
  expect(document.activeElement).toBe(field());
});

test("a press on what is said, and not on a button, stops it", () => {
  const now = choosing({ inUse: taken });
  show("⌥ H", now);
  fireEvent.pointerDown(screen.getByRole("alert"));
  expect(now.stop).toHaveBeenCalledTimes(1);
});

// Tab ends the waiting, and they are gone then with the keyboard on them.
test("Tab goes by the buttons that are there only while it waits", () => {
  show("⌥ H", choosing({ inUse: taken }));
  const reached = screen.getAllByRole("button").filter((one) => one.tabIndex === 0);
  expect(reached).toEqual([field()]);
});
