import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { heard, seen } from "../shared/page/testing";
import type { Bot } from "./backend";
import { Quit } from "./Quit";

const NAMES = ["レビュー", "ドキュメント", "調査", "リリース", "テスト", "デザイン"];

let bots: Bot[];
let calls: string[];
// How long the user has looked, in milliseconds.
let looked: number;

beforeEach(() => {
  bots = some(2);
  calls = [];
  looked = 0;
  const now = performance.now.bind(performance);
  vi.spyOn(performance, "now").mockImplementation(() => now() + looked);
  mockIPC((command) => {
    calls.push(command);
    if (command === "read_quit") return bots;
  });
});

function some(count: number): Bot[] {
  return NAMES.slice(0, count).map((name, mark) => ({ name, mark }));
}

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function start() {
  render(<Quit />);
  await settle();
  expect(calls).toEqual(["read_quit", "window_ready"]);
  calls = [];
}

async function press(key: string, init: KeyboardEventInit = {}) {
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...init });
  await settle();
}

test("says why Hako does not quit, and what quitting does", async () => {
  await start();
  const heading = screen.getByRole("heading");
  expect(heading.textContent).toBe("実行中の Bot があります");
  expect(document.querySelector("p")?.textContent).toBe(
    "Hako を終了すると停止します。次に開いて「再開」を押すと続けられます。",
  );
  const buttons = screen.getAllByRole("button");
  expect(buttons.map(seen)).toEqual(["キャンセル esc", "停止して終了 ↵"]);
  expect(buttons.map(heard)).toEqual(["キャンセル エスケープ", "停止して終了 リターン"]);
  // No button is pressed by a key meant for something else.
  expect(document.activeElement).toBe(heading);
});

test.each([
  [1, ["レビュー"]],
  [4, ["レビュー", "ドキュメント", "調査", "リリース"]],
  [5, ["レビュー", "ドキュメント", "調査", "ほか 2 つ"]],
  [6, ["レビュー", "ドキュメント", "調査", "ほか 3 つ"]],
])("shows which Bots are at work when there are %i", async (count, shown) => {
  bots = some(count);
  await start();
  // VoiceOver reads them too.
  expect(screen.getAllByRole("listitem").map(heard)).toEqual(shown);
  const marks = [...document.querySelectorAll("svg.bot-mark")];
  expect(marks.map((mark) => mark.getAttribute("data-kind"))).toEqual(
    ["box", "post", "chest", "bird"].slice(0, count > 4 ? 3 : count),
  );
});

test("quits once, and not by the Enter that brought the user here", async () => {
  await start();
  await press("Enter");
  looked += 1_000;
  await press("Enter", { repeat: true });
  expect(calls).toEqual([]);

  await press("Enter");
  await press("Enter");
  await press("Escape");
  expect(calls).toEqual(["quit_hako"]);
});

test("quits by the button", async () => {
  await start();
  looked += 1_000;
  fireEvent.click(screen.getByRole("button", { name: /停止して終了/ }));
  expect(calls).toEqual(["quit_hako"]);
});

test("leaves all as it is by Escape and by the button", async () => {
  await start();
  await press("Escape");
  fireEvent.click(screen.getByRole("button", { name: /キャンセル/ }));
  expect(calls).toEqual(["leave_quit", "leave_quit"]);
});
