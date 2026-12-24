import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { act, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import type { StepsTo } from "./backend";
import Steps from "./Steps";

let to: StepsTo | null;
let heights: number;

beforeEach(() => {
  to = "add";
  heights = 0;
  mockWindows("steps");
  mockIPC(
    (command) => {
      if (command === "read_steps") return to;
      if (command === "steps_drawn") heights += 1;
    },
    { shouldMockEvents: true },
  );
});

async function start() {
  await act(async () => render(<Steps />));
}

async function tell(event: string) {
  await act(() => emit(event));
}

function heading(): string {
  return screen.getByRole("heading").textContent ?? "";
}

// What each step says, with the signs by their names and without what is listed
// under it.
function steps(): string[] {
  return Array.from(document.querySelectorAll("ol > li"), (step) =>
    Array.from(step.childNodes, (part) => {
      if (!(part instanceof Element)) return part.textContent;
      return part.matches("ul") ? "" : (part.getAttribute("aria-label") ?? part.textContent);
    }).join(""),
  );
}

const add = [
  "＋を押してHako を選ぶ",
  "システム保護を上書きを押す",
  "5つの項目のOKをすべて押す",
  "システムとアプリの保護の上書きを許可を押す",
];

test("says what to press to add Hako, and tells Rust how tall that is", async () => {
  await start();
  expect(heading()).toBe("システム設定で Hako を許可");
  expect(steps()).toEqual(add);
  expect(heights).toBe(1);
});

test("lists the warnings whose OK is to be pressed as macOS does", async () => {
  await start();
  const warnings = within(screen.getAllByRole("listitem")[2]).getAllByRole("listitem");
  expect(warnings.map((warning) => warning.textContent)).toEqual([
    "すべてのデータの読み取り、変更、削除、および書き出しOK",
    "非表示の写真と最近削除した写真を表示OK",
    "履歴を確認し、あなた本人としてウェブサイトで閲覧OK",
    "この Mac、アプリ、および設定を制御OK",
    "すべての読み取りと監視OK",
  ]);
});

test("has the user add Hako again when some apps alone are allowed", async () => {
  await start();
  to = "addAgain";
  await tell("steps-changed");
  expect(heading()).toBe("Hako を追加し直す");
  expect(screen.getByText("一部のアプリしか許可されていません。")).toBeTruthy();
  expect(steps()).toEqual(["Hako を選んで−を押す", ...add]);
  expect(heights).toBe(2);
});

test.each<[StepsTo, string[]]>([
  ["allowReading", ["Hako を許可にする"]],
  ["allowFinder", ["Hako の開閉ボタンを押す", "Finder のスイッチをオンにする"]],
])("says what to do where Hako is listed already: %s", async (which, listed) => {
  to = which;
  await start();
  expect(heading()).toBe("システム設定で Hako を許可");
  expect(steps()).toEqual(listed);
});

test("says what to allow where the steps are not known", async () => {
  to = "allowAllApps";
  await start();
  expect(screen.getByText("すべてのアプリの操作を許可してください。")).toBeTruthy();
  expect(steps()).toEqual([]);
});

test("tells Rust how tall it is again when the steps are the same", async () => {
  await start();
  await tell("steps-changed");
  expect(heights).toBe(2);
});
