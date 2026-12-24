import type { Channel } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { InUse, PermissionState, Values } from "../backend";
import { Mark } from "../Mark";
import { firstHotkeys, heard, seen } from "../testing";
import Welcome from "./Welcome";

type Call = { command: string; args: Record<string, unknown> };

let calls: Call[];
// What Rust has, and how it answers.
let kept: Values;
let read: () => Values | Promise<Values>;
let change: (change: Partial<Values>) => Values | Promise<Values>;
// Ends choosing with the hotkey, as Rust does when the keys are pressed.
let chosen: (hotkey: string) => void;
// Says that the keys that were pressed are in use.
let refused: (inUse: InUse) => void;
let permissions: () => PermissionState[] | Promise<PermissionState[]>;
let reducesMotion: boolean;

beforeEach(() => {
  calls = [];
  kept = {
    hotkeys: firstHotkeys,
    launchAtLogin: false,
    keepClipsFor: "month",
  };
  read = () => kept;
  change = (wanted) => {
    kept = { ...kept, ...wanted };
    return kept;
  };
  permissions = () => having(true);
  reducesMotion = false;
  vi.stubGlobal("matchMedia", () => ({ matches: reducesMotion }));
  mockWindows("welcome");
  mockIPC(
    async (command, args) => {
      calls.push({ command, args: args as Record<string, unknown> });
      if (command === "read_settings") return read();
      if (command === "read_permissions") return permissions();
      if (command === "change_settings")
        return change((args as { change: Partial<Values> }).change);
      if (command === "stop_choosing_hotkey") chosen(kept.hotkeys.launcher!);
      if (command === "replace_hotkey") chosen("⇧ ⌘ V");
      if (command === "choose_hotkey") {
        const { inUse } = args as { inUse: Channel<InUse> };
        refused = (told) => act(() => inUse.onmessage(told));
        return new Promise((resolve) => {
          chosen = (hotkey) => {
            kept = { ...kept, hotkeys: { ...kept.hotkeys, launcher: hotkey } };
            resolve({ how: "chosen", hotkeys: kept.hotkeys });
          };
        });
      }
    },
    { shouldMockEvents: true },
  );
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function start() {
  render(<Welcome />);
  await settle();
}

function having(...given: boolean[]): PermissionState[] {
  const all = [
    { permission: "controlApps", nameInSettings: "アクセシビリティ" },
    { permission: "readClipboard", nameInSettings: "ほかのアプリからペースト" },
  ] as const;
  return given.map((is, index) => ({ ...all[index], given: is }));
}

function callsOf(command: string): Record<string, unknown>[] {
  return calls.filter((call) => call.command === command).map((call) => call.args);
}

// What Rust was last told of the screen that shows.
function lastShown() {
  return callsOf("welcome_shows").slice(-1)[0];
}

function heading(): string {
  return screen.getByRole("heading").textContent ?? "";
}

async function press(name: string) {
  fireEvent.click(screen.getByRole("button", { name }));
  await settle();
}

async function pressEnter(more: KeyboardEventInit = {}, on: Element = document.activeElement!) {
  fireEvent.keyDown(on, { key: "Enter", ...more });
  await settle();
}

// The bar: what each part of it says, and what VoiceOver reads.
function progress() {
  const bar = screen.queryByRole("progressbar");
  if (!bar) return null;
  const parts = Array.from(bar.children, (part) => (part as HTMLElement).dataset.is);
  return [bar.getAttribute("aria-valuetext"), ...parts];
}

function chosenAnswer(): string | undefined {
  return document.querySelector(".chosen")?.textContent ?? undefined;
}

function switches(): (string | null)[] {
  return screen.getAllByRole("switch").map((one) => one.getAttribute("aria-checked"));
}

async function goToHotkey() {
  await start();
  await press("はじめる");
  await press("起動しない");
}

// The line under the heading, as it is seen.
function line(): string | undefined {
  return seen(document.querySelector(".words p"));
}

function caps(): string[] {
  return Array.from(document.querySelectorAll(".cap"), (cap) => cap.textContent ?? "");
}

test("shows once the settings are read", async () => {
  let answer!: (values: Values) => void;
  read = () => new Promise((resolve) => (answer = resolve));
  await start();
  expect(callsOf("window_ready")).toHaveLength(0);
  answer(kept);
  await settle();
  expect(callsOf("window_ready")).toHaveLength(1);
});

test("shows once it knows whether a permission is missing, and without that when it cannot", async () => {
  let fail!: () => void;
  permissions = () => new Promise((_, reject) => (fail = () => reject("not now")));
  await start();
  expect(callsOf("window_ready")).toHaveLength(0);
  fail();
  await settle();
  expect(callsOf("window_ready")).toHaveLength(1);
  await press("はじめる");
  await press("起動しない");
  expect(heading()).toBe("ホットキーで Hako を開く");
});

test("a permission that is missing has a screen before the hotkey, which can wait", async () => {
  permissions = () => having(true, false);
  await start();
  await press("はじめる");
  await press("起動しない");
  expect(heading()).toBe("macOS の許可を設定");
  expect(lastShown()).toEqual({ asksForHotkey: false });
  fireEvent.click(screen.getByRole("switch", { name: "コピーした内容の読み取り" }));
  expect(callsOf("press_permission")).toEqual([{ permission: "readClipboard" }]);

  await press("あとで");
  expect(callsOf("leave_permissions")).toHaveLength(1);
  expect(heading()).toBe("ホットキーで Hako を開く");
  expect(lastShown()).toEqual({ asksForHotkey: true });
});

test("the screen stays when what is missing is given before it shows", async () => {
  permissions = () => having(false);
  await start();
  await press("はじめる");
  permissions = () => having(true);
  await press("起動しない");
  expect(heading()).toBe("macOS の許可を設定");
  expect(screen.getByRole("switch").getAttribute("aria-checked")).toBe("true");
  await pressEnter();
  expect(heading()).toBe("ホットキーで Hako を開く");
});

test("the first screen does not fade in, as the window shows with it", async () => {
  await start();
  const first = () => document.querySelector<HTMLElement>(".screen")?.dataset.first;
  expect(first()).toBe("true");
  await press("はじめる");
  expect(first()).toBe("false");
  await press("戻る");
  expect(first()).toBe("false");
});

test("each screen but the first leads back to the one before it", async () => {
  permissions = () => having(true, false);
  await start();
  expect(screen.queryByRole("button", { name: "戻る" })).toBeNull();
  await press("はじめる");
  await press("起動しない");
  await press("あとで");
  expect(lastShown()).toEqual({ asksForHotkey: true });

  await press("戻る");
  expect(heading()).toBe("macOS の許可を設定");
  expect(document.activeElement).toBe(screen.getByRole("heading"));
  expect(lastShown()).toEqual({ asksForHotkey: false });
  await press("戻る");
  expect(heading()).toBe("ログイン時に自動で起動しますか？");
  await press("戻る");
  expect(heading()).toBe("Hako へようこそ");
  expect(screen.queryByRole("button", { name: "戻る" })).toBeNull();
});

test("a double click, and Enter held, go back one screen alone", async () => {
  await goToHotkey();
  fireEvent.click(screen.getByRole("button", { name: "戻る" }), { detail: 1 });
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "戻る" }), { detail: 2 });
  await settle();
  // The keyboard has left the button that went.
  await pressEnter({ repeat: true });
  expect(heading()).toBe("ログイン時に自動で起動しますか？");
});

test("the bar has a part for each screen after the first", async () => {
  permissions = () => having(false);
  await start();
  expect(progress()).toBeNull();
  await press("はじめる");
  expect(progress()).toEqual(["3つ中1つ目", "now", "left", "left"]);
  await press("起動しない");
  permissions = () => having(true);
  await new Promise((resolve) => setTimeout(resolve, 600));
  await settle();
  expect(progress()).toEqual(["3つ中2つ目", "done", "now", "left"]);
  await press("次へ");
  expect(progress()).toEqual(["3つ中3つ目", "done", "done", "now"]);
  await press("ホットキーを変更");
  expect(progress()).toEqual(["3つ中3つ目", "done", "done", "now"]);
  expect(screen.queryByRole("button", { name: "戻る" })).toBeNull();
  await press("キャンセル");
  await press("戻る");
  expect(progress()).toEqual(["3つ中2つ目", "done", "now", "left"]);
});

test("with every permission given the bar has two parts, which are done at the end", async () => {
  await goToHotkey();
  expect(progress()).toEqual(["2つ中2つ目", "done", "now"]);
  await act(() => emit("welcome-finish"));
  expect(progress()).toEqual(["2つ中2つ目", "done", "done"]);
  expect(document.querySelector(".back")?.closest("[inert]")).not.toBeNull();
});

test.each([
  ["起動する", "起動しない"],
  ["起動しない", "起動する"],
])("back at the start at login, %s is marked and Enter goes on with it", async (name, other) => {
  await start();
  await press("はじめる");
  expect(chosenAnswer()).toBeUndefined();
  await press(name);
  await press("戻る");
  expect(chosenAnswer()).toBe(name);
  await pressEnter();
  expect(heading()).toBe("ホットキーで Hako を開く");
  expect(callsOf("change_settings")).toHaveLength(1);

  await press("戻る");
  await press(other);
  await press("戻る");
  expect(chosenAnswer()).toBe(other);
  expect(callsOf("change_settings")).toHaveLength(2);
});

test("what was changed in the settings since is what is marked", async () => {
  await goToHotkey();
  kept = { ...kept, launchAtLogin: true };
  fireEvent.focus(window);
  await settle();
  await press("戻る");
  expect(chosenAnswer()).toBe("起動する");
});

test("an answer that is not kept is not marked", async () => {
  change = () => Promise.reject("no room");
  await start();
  await press("はじめる");
  await press("起動する");
  expect(chosenAnswer()).toBeUndefined();
});

test("back before an answer is kept, it does not go on once it is", async () => {
  let answer!: () => void;
  change = () => new Promise((resolve) => (answer = () => resolve(kept)));
  await start();
  await press("はじめる");
  await press("起動しない");
  await press("戻る");
  answer();
  await settle();
  expect(heading()).toBe("Hako へようこそ");
});

test("nor does it from the same screen, once the user is there again", async () => {
  let answer!: () => void;
  change = () => new Promise((resolve) => (answer = () => resolve(kept)));
  await start();
  await press("はじめる");
  await press("起動しない");
  await press("戻る");
  await press("はじめる");
  answer();
  await settle();
  expect(heading()).toBe("ログイン時に自動で起動しますか？");
});

test("back at the permissions, they show at once and the one given meanwhile stays", async () => {
  permissions = () => having(true, false);
  await start();
  await press("はじめる");
  await press("起動しない");
  permissions = () => having(true, true);
  await new Promise((resolve) => setTimeout(resolve, 600));
  await settle();
  expect(switches()).toEqual(["true", "true"]);
  await press("次へ");
  permissions = () => new Promise(() => {});
  await press("戻る");
  expect(switches()).toEqual(["true", "true"]);
});

test("goes through the screens, and says which one asks for the hotkey", async () => {
  await start();
  expect(heading()).toBe("Hako へようこそ");
  expect(lastShown()).toEqual({ asksForHotkey: false });

  await press("はじめる");
  expect(heading()).toBe("ログイン時に自動で起動しますか？");
  expect(lastShown()).toEqual({ asksForHotkey: false });

  await press("起動しない");
  expect(heading()).toBe("ホットキーで Hako を開く");
  expect(lastShown()).toEqual({ asksForHotkey: true });
  expect(line()).toBe("⌥ Space を押してください。");
  expect(heard(document.querySelector(".words p"))).toBe("オプション スペースを押してください。");
  expect(caps()).toEqual(["option", "space"]);
});

test.each([
  ["起動する", true],
  ["起動しない", false],
])("%s is kept before it goes on", async (name, launchAtLogin) => {
  let answer!: () => void;
  change = () => new Promise((resolve) => (answer = () => resolve(kept)));
  await start();
  await press("はじめる");
  await press(name);
  await press(name);
  expect(callsOf("change_settings")).toEqual([{ change: { launchAtLogin } }]);
  expect(heading()).toBe("ログイン時に自動で起動しますか？");
  answer();
  await settle();
  expect(heading()).toBe("ホットキーで Hako を開く");
});

// macOS has System Settings open for the user to allow it, in front.
test("start at login that macOS does not allow yet goes on all the same", async () => {
  change = () => kept;
  await start();
  await press("はじめる");
  await press("起動する");
  expect(callsOf("change_settings")).toEqual([{ change: { launchAtLogin: true } }]);
  expect(heading()).toBe("ホットキーで Hako を開く");
});

test("an answer that is not kept can be given again", async () => {
  const works = change;
  change = () => Promise.reject("no room");
  await start();
  await press("はじめる");
  await press("起動する");
  expect(heading()).toBe("ログイン時に自動で起動しますか？");
  change = works;
  await press("起動する");
  expect(heading()).toBe("ホットキーで Hako を開く");
});

test("the second click of a double click, and Enter held, do not skip a screen", async () => {
  await start();
  const button = screen.getByRole("button", { name: "はじめる" });
  fireEvent.click(button, { detail: 1 });
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "起動する" }), { detail: 2 });
  await settle();
  await pressEnter({ repeat: true });
  expect(heading()).toBe("ログイン時に自動で起動しますか？");
});

test("Enter does what the main button does, unless another button has the keyboard", async () => {
  await start();
  expect(document.activeElement).toBe(screen.getByRole("heading"));
  await pressEnter({ shiftKey: true });
  expect(heading()).toBe("Hako へようこそ");
  await pressEnter();
  expect(heading()).toBe("ログイン時に自動で起動しますか？");
  expect(document.activeElement).toBe(screen.getByRole("heading"));

  const other = screen.getByRole("button", { name: "起動しない" });
  other.focus();
  await pressEnter({}, other);
  expect(callsOf("change_settings")).toHaveLength(0);
  screen.getByRole("heading").focus();
  await pressEnter();
  expect(callsOf("change_settings")).toEqual([{ change: { launchAtLogin: true } }]);
  expect(heading()).toBe("ホットキーで Hako を開く");
  await pressEnter();
  expect(heading()).toBe("ホットキーで Hako を開く");
});

test("the hotkey pressed before it is asked for presses no button", async () => {
  await start();
  const button = screen.getByRole("button", { name: "はじめる" });
  // Says whether the page is to do what the key does there.
  expect(fireEvent.keyDown(button, { code: "Space", altKey: true })).toBe(false);
  expect(fireEvent.keyDown(button, { code: "Space" })).toBe(true);
});

test("another hotkey takes the place of the one there was", async () => {
  await goToHotkey();
  await press("ホットキーを変更");
  expect(heading()).toBe("ホットキーを変更");
  expect(callsOf("choose_hotkey").map((args) => args.action)).toEqual(["launcher"]);
  chosen("⌃ ⇧ K");
  await settle();
  expect(heading()).toBe("ホットキーで Hako を開く");
  expect(line()).toBe("⌃ ⇧ K を押してください。");
  expect(caps()).toEqual(["control", "shift", "K"]);
});

test("Cancel leaves the hotkey as it is", async () => {
  await goToHotkey();
  await press("ホットキーを変更");
  const cancel = screen.getByRole("button", { name: "キャンセル" });
  // The button is where the other one shows next, before the click is over.
  fireEvent.pointerDown(cancel);
  await settle();
  fireEvent.click(cancel);
  await settle();
  expect(heading()).toBe("ホットキーで Hako を開く");
  expect(line()).toBe("⌥ Space を押してください。");
  expect(callsOf("choose_hotkey")).toHaveLength(1);
  expect(callsOf("stop_choosing_hotkey")).toHaveLength(1);
});

test("keys that are in use can be taken, and another can be pressed instead", async () => {
  await goToHotkey();
  await press("ホットキーを変更");
  expect(screen.queryByRole("alert")).toBeNull();
  refused({ hotkey: "⇧ ⌘ V", by: "clipboardHistory", app: null, replaceable: true });
  expect(seen(screen.getByRole("alert"))).toBe("⇧ ⌘ V はクリップボード履歴で使用中");
  expect(heard(screen.getByRole("alert"))).toBe("シフト コマンド V はクリップボード履歴で使用中");
  expect(heading()).toBe("ホットキーを変更");
  await press("置き換える");
  expect(callsOf("replace_hotkey")).toHaveLength(1);
  expect(heading()).toBe("ホットキーで Hako を開く");
  expect(line()).toBe("⇧ ⌘ V を押してください。");

  await press("ホットキーを変更");
  expect(screen.queryByRole("alert")).toBeNull();
  refused({ hotkey: "⌃ K", by: "launcher", app: null, replaceable: false });
  expect(screen.queryByRole("button", { name: "置き換える" })).toBeNull();
  chosen("⌃ ⌥ K");
  await settle();
  expect(line()).toBe("⌃ ⌥ K を押してください。");
});

test("while another is chosen, the keys held down show for as long as they are", async () => {
  await goToHotkey();
  await press("ホットキーを変更");
  expect(caps()).toEqual([]);
  fireEvent.keyDown(document.body, { key: "Control", ctrlKey: true });
  fireEvent.keyDown(document.body, { key: "Shift", ctrlKey: true, shiftKey: true });
  expect(caps()).toEqual(["control", "shift"]);
  fireEvent.keyUp(document.body, { key: "Control", shiftKey: true });
  expect(caps()).toEqual(["shift"]);
  fireEvent.blur(window);
  expect(caps()).toEqual([]);
});

test("a hotkey chosen in the settings meanwhile shows once the window has the keyboard", async () => {
  await goToHotkey();
  kept = { ...kept, hotkeys: { ...kept.hotkeys, launcher: "⌃ ⌥ K" } };
  fireEvent.focus(window);
  await settle();
  expect(line()).toBe("⌃ ⌥ K を押してください。");
});

test.each([
  [false, 1140],
  [true, 600],
])("pressed, the hotkey shows a check mark for a moment (less motion: %s)", async (less, ms) => {
  reducesMotion = less;
  await goToHotkey();
  expect(document.querySelector(".check")).toBeNull();
  vi.useFakeTimers();
  await act(() => emit("welcome-finish"));
  await act(() => emit("welcome-finish"));
  expect(document.querySelector(".check")).not.toBeNull();
  expect(screen.getByRole("heading", { hidden: true }).closest("[inert]")).not.toBeNull();
  await act(() => vi.advanceTimersByTimeAsync(ms - 1));
  expect(callsOf("welcome_finished")).toHaveLength(0);
  await act(() => vi.advanceTimersByTimeAsync(1));
  expect(callsOf("welcome_finished")).toHaveLength(1);
  await act(() => vi.advanceTimersByTimeAsync(5000));
  expect(callsOf("welcome_finished")).toHaveLength(1);
});

test.each([2, 3, 5])("the square grows by as much with each of %i screens", (all) => {
  const { container, rerender } = render(<Mark done={0} all={all} />);
  const square = () => container.querySelector<HTMLElement>(".square");
  expect(square()).toBeNull();
  for (let done = 1; done <= all; done++) {
    rerender(<Mark done={done} all={all} />);
    const { style } = square()!;
    expect(Number(style.getPropertyValue("--from"))).toBeCloseTo((done - 1) / all);
    expect(Number(style.getPropertyValue("--to"))).toBeCloseTo(done / all);
    expect(container.querySelector(".check") !== null).toBe(done === all);
  }
  for (let done = all - 1; done >= 0; done--) {
    rerender(<Mark done={done} all={all} />);
    const { style } = square()!;
    expect(Number(style.getPropertyValue("--from"))).toBeCloseTo((done + 1) / all);
    expect(Number(style.getPropertyValue("--to"))).toBeCloseTo(done / all);
    expect(container.querySelector(".check")).toBeNull();
  }
});
