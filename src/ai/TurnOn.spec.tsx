import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { heard, seen } from "../shared/page/testing";
import { TurnOn } from "./TurnOn";

let calls: string[];
// How turning them on ends.
let ends: () => Promise<void>;
// How long the user has looked, in milliseconds.
let looked: number;

beforeEach(() => {
  calls = [];
  ends = () => Promise.resolve();
  looked = 0;
  const now = performance.now.bind(performance);
  vi.spyOn(performance, "now").mockImplementation(() => now() + looked);
  // jsdom loads no images.
  vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockReturnValue(true);
  mockIPC((command) => {
    calls.push(command);
    if (command === "turn_ai_on") return ends();
  });
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function start() {
  render(<TurnOn />);
  await settle();
  expect(calls).toEqual(["window_ready"]);
  calls = [];
}

async function press(key: string, init: KeyboardEventInit = {}) {
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...init });
  await settle();
}

test("says what is used, and on whose account, before anything is turned on", async () => {
  await start();
  const heading = screen.getByRole("heading");
  expect(heading.textContent).toBe("AI 機能を有効にしますか？");
  expect(document.querySelector("p")?.textContent).toBe(
    "お使いの Claude アカウントで Claude Code を使用します。",
  );
  const buttons = screen.getAllByRole("button");
  expect(buttons.map(seen)).toEqual(["キャンセル esc", "有効にする ↵"]);
  expect(buttons.map(heard)).toEqual(["キャンセル エスケープ", "有効にする リターン"]);
  // No button is pressed by a key meant for something else.
  expect(document.activeElement).toBe(heading);
});

test("turns them on once, and not by the Enter that brought the user here", async () => {
  await start();
  await press("Enter");
  looked += 1_000;
  await press("Enter", { repeat: true });
  expect(calls).toEqual([]);

  ends = () => new Promise(() => {});
  await press("Enter");
  await press("Enter");
  await press("Escape");
  // Rust closes the window.
  expect(calls).toEqual(["turn_ai_on"]);
});

test("can be asked again when it failed", async () => {
  ends = () => Promise.reject(new Error("no"));
  await start();
  looked += 1_000;
  await press("Enter");
  await press("Enter");
  await press("Escape");
  expect(calls).toEqual(["turn_ai_on", "turn_ai_on", "leave_ai"]);
});

test("leaves them off by Escape and by the button", async () => {
  await start();
  await press("Escape");
  fireEvent.click(screen.getByRole("button", { name: /キャンセル/ }));
  expect(calls).toEqual(["leave_ai", "leave_ai"]);
});
