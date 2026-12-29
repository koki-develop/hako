import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { heard, seen } from "../shared/page/testing";
import type { Question } from "./backend";
import { Install } from "./Install";

const NPM: Question = {
  file: "npm.hakoext",
  extension: {
    name: "npm",
    title: "npm パッケージを検索",
    icon: "icon://localhost/npm",
    replaces: false,
  },
};

let calls: { command: string; args: unknown }[];
let question: Question | null;
// How installing it ends.
let ends: () => Promise<void>;
// How long the user has looked, in milliseconds.
let looked: number;

beforeEach(() => {
  calls = [];
  question = NPM;
  ends = () => Promise.resolve();
  looked = 0;
  const now = performance.now.bind(performance);
  vi.spyOn(performance, "now").mockImplementation(() => now() + looked);
  // jsdom loads no images.
  vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockReturnValue(true);
  // And lays nothing out: it is as tall as what is in it.
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    return DOMRect.fromRect({ width: 520, height: this.querySelector("img") ? 296 : 140 });
  });
  mockIPC((command, args) => {
    calls.push({ command, args });
    if (command === "read_install") return question;
    if (command === "install_extension") return ends();
  });
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function start() {
  render(<Install />);
  await settle();
}

async function press(key: string, init: KeyboardEventInit = {}) {
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...init });
  await settle();
}

function callsOf(command: string) {
  return calls.filter((call) => call.command === command).map((call) => call.args);
}

const heading = () => screen.getByRole("heading");
const buttons = () => screen.getAllByRole("button").map(seen);

test("asks before it installs an extension", async () => {
  await start();
  expect(heading().textContent).toBe("「npm パッケージを検索」をインストールしますか？");
  expect(document.querySelector("p")?.textContent).toBe(
    "信頼できる提供元の拡張機能だけをインストールしてください。",
  );
  expect(buttons()).toEqual(["キャンセル esc", "インストール ↵"]);
  expect(screen.getAllByRole("button").map(heard)).toEqual([
    "キャンセル エスケープ",
    "インストール リターン",
  ]);
  // VoiceOver reads it, and no button is pressed by a key meant for something else.
  expect(document.activeElement).toBe(heading());
  expect(callsOf("install_extension")).toEqual([]);
});

test("shows how the launcher finds it", async () => {
  await start();
  expect(document.querySelector(".preview-input")?.textContent).toBe("npm");
  expect(document.querySelector(".preview-row")?.textContent).toBe("npm パッケージを検索");
  expect(document.querySelector("img")?.getAttribute("src")).toBe("icon://localhost/npm");
});

test("asks before one takes the place of another", async () => {
  question = { ...NPM, extension: { ...NPM.extension!, replaces: true } };
  await start();
  expect(heading().textContent).toBe("「npm パッケージを検索」を置き換えますか？");
  expect(document.querySelector("p")?.textContent).toBe(
    "同じ拡張機能がすでにインストールされています。",
  );
  expect(buttons()).toEqual(["キャンセル esc", "置き換え ↵"]);
});

test("shows the window once that is as tall as the page", async () => {
  await start();
  const asked = calls.map(({ command }) => command);
  expect(asked).toEqual(["read_install", "fit_install", "window_ready"]);
  expect(callsOf("fit_install")).toEqual([{ height: 296 }]);
});

test("installs it once, and not by a key pressed as the window shows", async () => {
  await start();
  await press("Enter");
  expect(callsOf("install_extension")).toEqual([]);

  looked += 1_000;
  // The window shows only now.
  fireEvent.focus(window);
  await press("Enter");
  expect(callsOf("install_extension")).toEqual([]);

  looked += 1_000;
  await press("Enter", { repeat: true });
  expect(callsOf("install_extension")).toEqual([]);
  await press("Enter");
  await press("Enter");
  fireEvent.click(screen.getByRole("button", { name: /インストール/ }));
  expect(callsOf("install_extension")).toHaveLength(1);
  // Rust closes the window.
  expect(callsOf("leave_install")).toEqual([]);
});

test("has no way back while it is installed", async () => {
  ends = () => new Promise(() => {});
  await start();
  looked += 1_000;
  await press("Enter");
  await press("Escape");
  fireEvent.click(screen.getByRole("button", { name: /キャンセル/ }));
  expect(callsOf("install_extension")).toHaveLength(1);
  expect(callsOf("leave_install")).toEqual([]);
});

test("leaves it by Escape and by the button", async () => {
  await start();
  await press("Escape", { repeat: true });
  expect(callsOf("leave_install")).toEqual([]);
  await press("Escape");
  fireEvent.click(screen.getByRole("button", { name: /キャンセル/ }));
  expect(callsOf("leave_install")).toHaveLength(2);
  expect(callsOf("install_extension")).toEqual([]);
});

test("says that a file cannot be installed", async () => {
  question = { file: "npm (1).hakoext", extension: null };
  await start();
  expect(heading().textContent).toBe("npm (1).hakoext をインストールできませんでした");
  expect(document.querySelector("p")).toBeNull();
  expect(buttons()).toEqual(["閉じる ↵"]);
  expect(callsOf("fit_install")).toEqual([{ height: 140 }]);

  looked += 1_000;
  await press("Enter");
  await press("Escape");
  expect(callsOf("leave_install")).toHaveLength(2);
  expect(callsOf("install_extension")).toEqual([]);
});

test("says so when installing fails", async () => {
  ends = () => Promise.reject(new Error("no"));
  await start();
  looked += 1_000;
  await press("Enter");
  expect(heading().textContent).toBe("npm.hakoext をインストールできませんでした");
  expect(document.activeElement).toBe(heading());
  expect(buttons()).toEqual(["閉じる ↵"]);
  expect(callsOf("fit_install")).toEqual([{ height: 296 }, { height: 140 }]);
  expect(callsOf("window_ready")).toHaveLength(1);

  // Pressed for the question before.
  await press("Enter");
  expect(callsOf("leave_install")).toEqual([]);
  looked += 1_000;
  await press("Enter");
  expect(callsOf("leave_install")).toHaveLength(1);
  expect(callsOf("install_extension")).toHaveLength(1);
});

test("closes when nothing is asked any more", async () => {
  question = null;
  await start();
  expect(callsOf("leave_install")).toHaveLength(1);
  expect(callsOf("window_ready")).toEqual([]);
});
