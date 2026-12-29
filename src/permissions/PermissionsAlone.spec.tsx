import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { PermissionState } from "../shared/page/backend";
import { PermissionsAlone } from "./PermissionsAlone";

let kept: PermissionState[];
let fails: boolean;
let asked: string[];

beforeEach(() => {
  vi.useFakeTimers();
  kept = [
    { permission: "controlApps", nameInSettings: "アクセシビリティ", given: false },
    { permission: "readClipboard", nameInSettings: "ほかのアプリからペースト", given: false },
  ];
  fails = false;
  asked = [];
  mockWindows("permissions");
  mockIPC((command) => {
    if (command !== "read_permissions") asked.push(command);
    else if (fails) throw new Error("not now");
    else return kept;
  });
});

afterEach(() => {
  vi.useRealTimers();
});

async function pass(ms: number) {
  await act(() => vi.advanceTimersByTimeAsync(ms));
}

async function start() {
  render(<PermissionsAlone />);
  await pass(0);
}

async function give(...given: boolean[]) {
  kept = kept.map((state, index) => ({ ...state, given: given[index] }));
  await pass(500);
}

function square(): HTMLElement | null {
  return document.querySelector<HTMLElement>(".square");
}

test("the window shows once it has the permissions, or knows that it cannot have them", async () => {
  await start();
  expect(asked).toEqual(["window_ready"]);
  expect(screen.getAllByRole("switch")).toHaveLength(2);

  document.body.replaceChildren();
  fails = true;
  await start();
  expect(asked).toEqual(["window_ready", "window_ready"]);
});

test("the mark is whole once every permission is given", async () => {
  await start();
  expect(square()).toBeNull();
  await give(true, false);
  expect(square()?.dataset.whole).toBe("false");
  await give(true, true);
  expect(square()?.dataset.whole).toBe("true");
  await give(true, false);
  expect(square()?.dataset.whole).toBe("false");
  expect(square()?.style.getPropertyValue("--from")).toBe("1");
});

test("it closes with its button at any time, and with Return once every one is given", async () => {
  await start();
  fireEvent.keyDown(document.activeElement!, { key: "Enter" });
  expect(asked).not.toContain("permissions_finished");
  fireEvent.click(screen.getByRole("button", { name: "閉じる" }));
  expect(asked.filter((command) => command === "permissions_finished")).toHaveLength(1);

  await give(true, true);
  fireEvent.keyDown(document.activeElement!, { key: "Enter" });
  expect(asked.filter((command) => command === "permissions_finished")).toHaveLength(2);
});
