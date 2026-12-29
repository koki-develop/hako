import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { Permission, PermissionState } from "../page/backend";
import { usePermissions } from "../page/usePermissions";
import { Permissions } from "./Permissions";

const control: PermissionState = {
  permission: "controlApps",
  nameInSettings: "アクセシビリティ",
  given: false,
};
const clipboard: PermissionState = {
  permission: "readClipboard",
  nameInSettings: "ほかのアプリからペースト",
  given: false,
};

// What macOS has, and whether Rust can tell.
let kept: PermissionState[];
let fails: boolean;
let pressed: Permission[];
let next: ReturnType<typeof vi.fn<() => void>>;

beforeEach(() => {
  vi.useFakeTimers();
  kept = [control, { ...clipboard, given: true }];
  fails = false;
  pressed = [];
  next = vi.fn();
  mockWindows("welcome");
  mockIPC((command, args) => {
    if (command === "read_permissions") {
      if (fails) throw new Error("not now");
      return kept;
    }
    if (command === "press_permission") pressed.push((args as PermissionState).permission);
  });
});

afterEach(() => {
  vi.useRealTimers();
});

async function pass(ms: number) {
  await act(() => vi.advanceTimersByTimeAsync(ms));
}

// The screen as the first start has it.
function Page() {
  const { shown, press } = usePermissions();
  const button = { given: "次へ", missing: "あとで" };
  return <Permissions shown={shown} press={press} button={button} leave={next} />;
}

async function start() {
  const page = render(<Page />);
  await pass(0);
  return page;
}

function give(permission: Permission, given = true) {
  kept = kept.map((state) => (state.permission === permission ? { ...state, given } : state));
}

// The switches, by name, and whether each is on.
function switches(): [string, boolean][] {
  return screen
    .getAllByRole("switch")
    .map((one) => [
      document.getElementById(one.getAttribute("aria-labelledby")!)?.textContent ?? "",
      one.getAttribute("aria-checked") === "true",
    ]);
}

test("shows a permission by what Hako and System Settings call it", async () => {
  await start();
  const one = screen.getByRole("switch", {
    name: "ほかのアプリの操作",
    description: "アクセシビリティ",
  });
  expect(one.getAttribute("aria-checked")).toBe("false");
});

test("leaves out reading the clipboard where macOS lets every app do it", async () => {
  await start();
  expect(switches()).toEqual([["ほかのアプリの操作", false]]);
});

test("keeps the row of a permission that was missing once it is given", async () => {
  kept = [control, clipboard];
  await start();
  give("readClipboard");
  await pass(500);
  expect(switches()).toEqual([
    ["ほかのアプリの操作", false],
    ["コピーした内容の読み取り", true],
  ]);
});

test("a switch turns on once macOS says so, and not as it is pressed", async () => {
  await start();
  fireEvent.click(screen.getByRole("switch"));
  await pass(500);
  expect(pressed).toEqual(["controlApps"]);
  expect(switches()).toEqual([["ほかのアプリの操作", false]]);

  give("controlApps");
  await pass(500);
  expect(switches()).toEqual([["ほかのアプリの操作", true]]);

  give("controlApps", false);
  await pass(500);
  expect(switches()).toEqual([["ほかのアプリの操作", false]]);
});

test("a double click presses a switch once", async () => {
  await start();
  fireEvent.click(screen.getByRole("switch"), { detail: 1 });
  fireEvent.click(screen.getByRole("switch"), { detail: 2 });
  expect(pressed).toEqual(["controlApps"]);
});

test("can wait until later, and goes on with Return once all are given", async () => {
  kept = [control, clipboard];
  await start();
  give("controlApps");
  await pass(500);
  fireEvent.keyDown(document.activeElement!, { key: "Enter" });
  expect(next).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "あとで" }));
  expect(next).toHaveBeenCalledTimes(1);

  give("readClipboard");
  await pass(500);
  expect(screen.queryByRole("button", { name: "あとで" })).toBeNull();
  expect(screen.getByRole("button", { name: "次へ" })).toBeTruthy();
  fireEvent.keyDown(document.activeElement!, { key: "Enter" });
  expect(next).toHaveBeenCalledTimes(2);
});

test("shows what it had when the permissions cannot be read", async () => {
  await start();
  fails = true;
  await pass(500);
  expect(switches()).toEqual([["ほかのアプリの操作", false]]);
  fails = false;
  give("controlApps");
  await pass(500);
  expect(switches()).toEqual([["ほかのアプリの操作", true]]);
});

test("stops asking once it is gone, and says that nobody waits for one", async () => {
  const page = await start();
  const asked: string[] = [];
  mockIPC((command) => void asked.push(command));
  page.unmount();
  await pass(5000);
  expect(asked).toEqual(["leave_permissions"]);
});
