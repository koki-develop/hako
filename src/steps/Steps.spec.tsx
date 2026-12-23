import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { StepsTo } from "./backend";
import Steps from "./Steps";

let to: StepsTo | null;
let heights: number;
let finished: number;

beforeEach(() => {
  vi.useFakeTimers();
  to = "add";
  heights = 0;
  finished = 0;
  mockWindows("steps");
  mockIPC(
    (command) => {
      if (command === "read_steps") return to;
      if (command === "steps_drawn") heights += 1;
      if (command === "steps_finished") finished += 1;
    },
    { shouldMockEvents: true },
  );
});

afterEach(() => {
  vi.useRealTimers();
});

async function pass(ms: number) {
  await act(() => vi.advanceTimersByTimeAsync(ms));
}

async function start() {
  render(<Steps />);
  await pass(0);
}

async function tell(event: string) {
  await act(() => emit(event));
  await pass(0);
}

function heading(): string {
  return screen.getByRole("heading").textContent ?? "";
}

function steps(): string[] {
  return screen.queryAllByRole("listitem").map((step) =>
    Array.from(step.querySelectorAll("[role=img]"), (sign) => sign.getAttribute("aria-label"))
      .concat(step.textContent)
      .join(" ")
      .trim(),
  );
}

const add = [
  "＋ Hako",
  "システムの保護を回避",
  "OK5回",
  "システムとアプリの保護の上書きを許可",
  "Touch ID かパスワード",
];

test("says what to press to add Hako, and tells Rust how tall that is", async () => {
  await start();
  expect(heading()).toBe("システム設定で Hako を許可");
  expect(steps()).toEqual(add);
  expect(heights).toBe(1);
});

test("has the user add Hako again when some apps alone are allowed", async () => {
  await start();
  to = "addAgain";
  await tell("steps-changed");
  expect(heading()).toBe("Hako を追加し直す");
  expect(screen.getByText("一部のアプリしか許可されていません。")).toBeTruthy();
  expect(steps()).toEqual(["− Hako", ...add]);
  expect(heights).toBe(2);
});

test.each<[StepsTo, string]>([
  ["allowAllApps", "すべてのアプリの操作を許可してください。"],
  ["allowReading", "「ほかのアプリからペースト」で許可してください。"],
  ["allowFinder", "「オートメーション」で許可してください。"],
])("says what to allow where the steps are not known: %s", async (which, line) => {
  to = which;
  await start();
  expect(screen.getByText(line)).toBeTruthy();
  expect(steps()).toEqual([]);
});

test("tells Rust how tall it is again when the steps are the same", async () => {
  await start();
  await tell("steps-changed");
  expect(heights).toBe(2);
});

test("shows that the permission is given for a second", async () => {
  await start();
  await tell("steps-given");
  expect(screen.getByRole("img", { name: "許可されました" })).toBeTruthy();
  await pass(999);
  expect(finished).toBe(0);
  await pass(1);
  expect(finished).toBe(1);
});

test("other steps take the place of the check mark, and the window stays", async () => {
  await start();
  await tell("steps-given");
  to = "allowReading";
  await tell("steps-changed");
  await pass(5000);
  expect(screen.queryByRole("img", { name: "許可されました" })).toBeNull();
  expect(finished).toBe(0);
});
