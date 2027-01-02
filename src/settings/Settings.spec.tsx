import type { Channel } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import type { Hotkeys, How, InUse, Values } from "../shared/page/backend";
import { firstHotkeys, seen } from "../shared/page/testing";
import Settings from "./Settings";

import "../shared/style/values.css";
import "../shared/style/pointer.css";
import "./style.css";

type Call = { command: string; args: Record<string, unknown> };

let calls: Call[];
let listens: boolean;
// The page Rust wants shown, which it says once.
let page: string | null;
let take: () => string | null | Promise<string | null>;
// What Rust has, and how it answers. A test can hand back a promise to decide
// when the answer arrives.
let kept: Values;
let version: () => string | Promise<string>;
let read: () => Values | Promise<Values>;
let change: (change: Partial<Values>) => Values | Promise<Values>;
let turnOff: (mayStop: boolean) => string | null;
type Ended = { how: How; hotkeys: Hotkeys };
let choose: (onInUse: (inUse: InUse) => void) => Promise<Ended>;

beforeEach(() => {
  calls = [];
  listens = true;
  page = null;
  take = () => {
    const taken = page;
    page = null;
    return taken;
  };
  kept = values(false);
  version = () => "0.3.0";
  read = () => kept;
  change = (wanted) => {
    kept = { ...kept, ...wanted };
    return kept;
  };
  turnOff = () => {
    kept = { ...kept, aiFeatures: false };
    return null;
  };
  choose = () => new Promise(() => {});
  mockIPC(
    async (command, args) => {
      calls.push({ command, args: args as Record<string, unknown> });
      if (command === "plugin:app|version") return version();
      if (command === "plugin:event|listen" && !listens) throw new Error("no");
      if (command === "read_settings") return read();
      if (command === "take_settings_page") return take();
      if (command === "change_settings")
        return change((args as { change: Partial<Values> }).change);
      if (command === "turn_ai_off") return turnOff((args as { mayStop: boolean }).mayStop);
      if (command === "search_app_hotkeys") return { rows: [], complete: true };
      if (command === "choose_hotkey") {
        const { inUse } = args as { inUse: Channel<InUse> };
        return choose(inUse.onmessage);
      }
    },
    { shouldMockEvents: true },
  );
});

function values(launchAtLogin: boolean): Values {
  return {
    hotkeys: firstHotkeys,
    launchAtLogin,
    aiFeatures: false,
    keepClipsFor: "month",
    emojiTone: "none",
  };
}

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function start() {
  render(<Settings />);
  await settle();
}

async function show(category: string) {
  fireEvent.click(screen.getByRole("button", { name: category }));
  await settle();
}

function launchAtLogin(): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("switch", { name: "ログイン時に起動" });
}

// The names of the settings, from the top.
function settingsShown(): (string | null)[] {
  return [...document.querySelectorAll(".row > :first-child")].map(
    (name) => (name.querySelector("label, span") ?? name).textContent,
  );
}

function isOn(): boolean {
  return launchAtLogin().getAttribute("aria-checked") === "true";
}

function callsOf(command: string): Call[] {
  return calls.filter((call) => call.command === command);
}

// A promise and what settles it.
function later<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}

test.each([true, false])("shows whether Hako starts at login: %s", async (launchAtLoginNow) => {
  kept = values(launchAtLoginNow);
  await start();
  expect(isOn()).toBe(launchAtLoginNow);
  expect(launchAtLogin().disabled).toBe(false);
});

test("shows the version of Hako", async () => {
  await start();
  expect(screen.getByText("Hako 0.3.0")).toBeTruthy();
});

test("asks to be shown with the name of Hako alone when the version cannot be read", async () => {
  version = () => Promise.reject(new Error("no"));
  await start();
  expect(screen.getByText("Hako")).toBeTruthy();
  expect(callsOf("window_ready")).toHaveLength(1);
});

const shown = () => screen.getByRole("heading", { level: 1 }).textContent;

test("starts at the page it was opened for, which is there before the window is", async () => {
  let give!: (page: string) => void;
  take = () => new Promise((resolve) => (give = resolve));
  await start();
  expect(callsOf("window_ready")).toEqual([]);

  give("emoji");
  await settle();

  expect(shown()).toBe("絵文字と記号");
  expect(callsOf("window_ready")).toHaveLength(1);
});

test("turns to the page asked for while it is open, and stays there", async () => {
  await start();
  expect(shown()).toBe("一般");

  page = "clipboardHistory";
  await act(() => emit("settings-page"));
  await settle();
  expect(shown()).toBe("クリップボード履歴");

  await act(() => emit("settings-page"));
  await settle();
  expect(shown()).toBe("クリップボード履歴");
});

test("shows the first page when it cannot be told of one", async () => {
  take = () => Promise.reject(new Error("no"));
  await start();
  expect(shown()).toBe("一般");
  expect(callsOf("window_ready")).toHaveLength(1);
});

test("shows the first page when it cannot listen for one", async () => {
  listens = false;
  await start();
  expect(shown()).toBe("一般");
  expect(callsOf("window_ready")).toHaveLength(1);
});

test("says which category is shown, in the list and over its settings", async () => {
  await start();
  for (const category of ["一般", "アプリ", "クリップボード履歴", "ウィンドウ", "一般"]) {
    await show(category);
    expect(screen.getByRole("button", { current: "page" }).textContent).toBe(category);
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(category);
  }
});

test("opens with the general settings, and shows those of the category that is pressed", async () => {
  await start();
  expect(settingsShown()).toEqual(["ログイン時に起動", "ランチャーを開く", "AI 機能", "ログ"]);
  await show("クリップボード履歴");
  expect(settingsShown()).toEqual(["保存期間", "履歴を開く"]);
  await show("一般");
  expect(settingsShown()).toEqual(["ログイン時に起動", "ランチャーを開く", "AI 機能", "ログ"]);
});

test("a heading is of the rows under it, and not of the group after them", async () => {
  await start();
  const hotkeys = within(screen.getByRole("group", { name: "ホットキー" }));
  expect(hotkeys.getAllByRole("button").map(seen)).toEqual(["⌥ Space"]);
});

test("a setting keeps what was chosen while another category was shown", async () => {
  await start();
  fireEvent.click(launchAtLogin());
  await settle();
  await startChoosing()("⌃ ⌥ K");
  await show("クリップボード履歴");
  await show("一般");
  expect(isOn()).toBe(true);
  expect(seen(hotkey())).toBe("⌃ ⌥ K");
});

test("asks to be shown once, when it has the settings and the version", async () => {
  const settings = later<Values>();
  read = () => settings.promise;
  await start();
  expect(callsOf("window_ready")).toHaveLength(0);

  settings.resolve(values(true));
  await settle();
  expect(callsOf("window_ready")).toHaveLength(1);

  fireEvent.click(launchAtLogin());
  await settle();
  expect(callsOf("window_ready")).toHaveLength(1);
});

test("is not shown before it has the version, with the settings there already", async () => {
  const answer = later<string>();
  version = () => answer.promise;
  await start();
  expect(launchAtLogin().disabled).toBe(false);
  expect(callsOf("window_ready")).toHaveLength(0);

  answer.resolve("0.3.0");
  await settle();
  expect(callsOf("window_ready")).toHaveLength(1);
});

test("asks to be shown with a switch that is off and cannot be pressed when the settings cannot be read", async () => {
  read = () => Promise.reject(new Error("no"));
  await start();
  expect(launchAtLogin().disabled).toBe(true);
  expect(launchAtLogin().getAttribute("aria-checked")).toBe("false");
  expect(callsOf("window_ready")).toHaveLength(1);
});

test("a press turns the setting on at once, and another turns it off", async () => {
  await start();
  const answer = later<Values>();
  change = () => answer.promise;
  fireEvent.click(launchAtLogin());
  expect(isOn()).toBe(true);
  answer.resolve(values(true));
  await settle();
  expect(isOn()).toBe(true);

  change = () => values(false);
  fireEvent.click(launchAtLogin());
  await settle();
  expect(isOn()).toBe(false);
  expect(callsOf("change_settings").map((call) => call.args)).toEqual([
    { change: { launchAtLogin: true } },
    { change: { launchAtLogin: false } },
  ]);
});

test("shows what Rust says came of a change", async () => {
  await start();
  change = () => values(false);
  fireEvent.click(launchAtLogin());
  await settle();
  expect(isOn()).toBe(false);
});

test("pressed many times, it keeps the last choice whatever order the answers come in", async () => {
  await start();
  const answers = [later<Values>(), later<Values>(), later<Values>()];
  let next = 0;
  change = () => answers[next++].promise;
  for (const _ of answers) fireEvent.click(launchAtLogin());
  expect(isOn()).toBe(true);

  answers[2].resolve(values(true));
  await settle();
  answers[1].resolve(values(false));
  await settle();
  answers[0].reject(new Error("no"));
  await settle();
  expect(isOn()).toBe(true);
});

test("goes back to what the setting is when the change fails", async () => {
  await start();
  change = () => Promise.reject(new Error("no"));
  fireEvent.click(launchAtLogin());
  expect(isOn()).toBe(true);
  await settle();
  expect(isOn()).toBe(false);
  expect(launchAtLogin().disabled).toBe(false);
});

test("shows what was changed in System Settings once the window is in front again", async () => {
  kept = values(true);
  await start();
  fireEvent.blur(window);
  kept = values(false);
  fireEvent.focus(window);
  await settle();
  expect(isOn()).toBe(false);
  expect(callsOf("window_ready")).toHaveLength(1);
});

test("a press that brings the window to the front is not undone by what was read before it", async () => {
  await start();
  const before = later<Values>();
  read = () => before.promise;
  fireEvent.focus(window);
  fireEvent.click(launchAtLogin());
  before.resolve(values(false));
  await settle();
  expect(isOn()).toBe(true);
});

test("the keyboard reaches everything there is to press, in the order it is read", async () => {
  await start();
  const pressed = [
    ...document.querySelectorAll<HTMLElement>("button, a, input, [role]:not([role=group])"),
  ];
  expect(pressed.map((button) => seen(button) || button.getAttribute("role"))).toEqual([
    "一般",
    "アプリ",
    "クリップボード履歴",
    "絵文字と記号",
    "ウィンドウ",
    "GitHub",
    "switch",
    "⌥ Space",
    "switch",
    "Finder に表示",
  ]);
  for (const button of pressed) {
    expect(button.tagName).toBe("BUTTON");
    expect(button.tabIndex).toBe(0);
  }
});

test("GitHub is opened by Rust, and the page goes nowhere", async () => {
  await start();
  const before = location.href;
  fireEvent.click(screen.getByRole("button", { name: "GitHub" }));
  await settle();
  expect(callsOf("open_repository")).toHaveLength(1);
  expect(location.href).toBe(before);
  expect(document.querySelector("a")).toBeNull();
});

test("each press on the button of the log has Rust make a file of it", async () => {
  await start();
  const button = screen.getByRole("button", { name: "ログ Finder に表示" });
  expect(callsOf("show_log_file")).toHaveLength(0);
  fireEvent.click(button);
  await settle();
  expect(callsOf("show_log_file")).toHaveLength(1);
  fireEvent.click(button);
  await settle();
  expect(callsOf("show_log_file")).toHaveLength(2);
});

test.each(["一般", "クリップボード履歴", "ウィンドウ"])(
  "the pointer stays an arrow over the categories, and is a hand over what %s has to press",
  async (category) => {
    await start();
    await show(category);
    const categories = [...document.querySelectorAll("nav button")];
    const settings = [...document.querySelectorAll("main :is(button, select)")];
    expect(settings).not.toHaveLength(0);
    const cursorsOf = (parts: Element[]) =>
      new Set(parts.map((part) => getComputedStyle(part).cursor));
    expect(cursorsOf(categories)).toEqual(new Set(["default"]));
    expect(cursorsOf([...settings, screen.getByRole("button", { name: "GitHub" })])).toEqual(
      new Set(["pointer"]),
    );
  },
);

function hotkey(): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("button", { name: /^ランチャーを開く/ });
}

// Presses the hotkey, and gives back what Rust answers it with, and says
// meanwhile.
function startChoosing() {
  const answer = later<Ended>();
  let onInUse!: (inUse: InUse) => void;
  choose = (told) => {
    onInUse = told;
    return answer.promise;
  };
  fireEvent.click(hotkey());
  const end = async (chosen: string) => {
    answer.resolve({ how: "chosen", hotkeys: { ...kept.hotkeys, launcher: chosen } });
    await settle();
  };
  return Object.assign(end, { inUse: (inUse: InUse) => act(() => onInUse(inUse)) });
}

test("shows the hotkey of the launcher, and says what it is for", async () => {
  kept = {
    ...values(false),
    hotkeys: { ...firstHotkeys, launcher: "⌃ ⌥ K", clipboardHistory: null },
  };
  await start();
  expect(seen(hotkey())).toBe("⌃ ⌥ K");
  expect(screen.getByRole("button", { name: "ランチャーを開く コントロール オプション K" })).toBe(
    hotkey(),
  );
});

test("a hotkey that cannot be read cannot be pressed", async () => {
  read = () => Promise.reject(new Error("no"));
  await start();
  expect(hotkey().disabled).toBe(true);
});

test("pressed, it waits for keys, and shows the hotkey they became", async () => {
  await start();
  const answer = startChoosing();
  expect(hotkey().textContent).toBe("キーを入力");
  expect(document.activeElement).toBe(hotkey());
  expect(callsOf("choose_hotkey").map((call) => call.args.action)).toEqual(["launcher"]);

  await answer("⌃ ⌥ K");
  expect(seen(hotkey())).toBe("⌃ ⌥ K");
});

test("pressed again once it ended, it waits for keys again", async () => {
  await start();
  await startChoosing()("⌃ ⌥ K");
  const answer = startChoosing();
  expect(hotkey().textContent).toBe("キーを入力");
  expect(callsOf("choose_hotkey")).toHaveLength(2);

  await answer("⌥ Space");
  expect(seen(hotkey())).toBe("⌥ Space");
});

test("waiting for keys, a press anywhere else stops it, and one on it does not", async () => {
  await start();
  fireEvent.pointerDown(document.body);
  expect(callsOf("stop_choosing_hotkey")).toHaveLength(0);

  const answer = startChoosing();
  fireEvent.pointerDown(hotkey());
  fireEvent.click(hotkey());
  expect(callsOf("stop_choosing_hotkey")).toHaveLength(0);
  expect(callsOf("choose_hotkey")).toHaveLength(1);
  fireEvent.pointerDown(screen.getByRole("heading", { level: 1 }));
  expect(callsOf("stop_choosing_hotkey")).toHaveLength(1);

  await answer("⌥ Space");
  fireEvent.pointerDown(document.body);
  expect(callsOf("stop_choosing_hotkey")).toHaveLength(1);
});

test("keys that are in use are said until it ended, and nothing is offered that Rust would not do", async () => {
  await start();
  const answer = startChoosing();
  answer.inUse({ hotkey: "⌥ K", by: "launcher", app: null, replaceable: false });
  expect(seen(screen.getByRole("alert"))).toBe("⌥ K はランチャーで使用中");
  expect(hotkey().textContent).toBe("キーを入力");
  expect(screen.queryByRole("button", { name: "置き換える" })).toBeNull();
  // The launcher always has a hotkey.
  expect(screen.queryByRole("button", { name: "ホットキーを解除" })).toBeNull();

  await answer("⌃ ⌥ K");
  expect(screen.queryByRole("alert")).toBeNull();
  startChoosing();
  expect(screen.queryByRole("alert")).toBeNull();
});

test("keys of the clipboard history can be taken for the launcher, and its page says so", async () => {
  await start();
  const answer = startChoosing();
  answer.inUse({ hotkey: "⇧ ⌘ V", by: "clipboardHistory", app: null, replaceable: true });
  expect(seen(screen.getByRole("alert"))).toBe("⇧ ⌘ V はクリップボード履歴で使用中");
  fireEvent.click(screen.getByRole("button", { name: "置き換える" }));
  expect(callsOf("replace_hotkey")).toHaveLength(1);

  kept = { ...kept, hotkeys: { ...firstHotkeys, launcher: "⇧ ⌘ V", clipboardHistory: null } };
  await answer("⇧ ⌘ V");
  expect(seen(hotkey())).toBe("⇧ ⌘ V");
  await show("クリップボード履歴");
  expect(screen.getByRole("button", { name: "履歴を開く なし" })).toBeTruthy();
});

test("another category stops the waiting for keys, and its hotkey is chosen on its own", async () => {
  await start();
  startChoosing();
  await show("クリップボード履歴");
  expect(callsOf("stop_choosing_hotkey")).toHaveLength(1);
  const history = screen.getByRole("button", { name: "履歴を開く シフト コマンド V" });
  fireEvent.click(history);
  expect(history.textContent).toBe("キーを入力");
  expect(callsOf("choose_hotkey").map((call) => call.args.action)).toEqual([
    "launcher",
    "clipboardHistory",
  ]);
});

test("the hotkey is as it was when none can be chosen", async () => {
  await start();
  choose = () => Promise.reject(new Error("no"));
  fireEvent.click(hotkey());
  await settle();
  expect(seen(hotkey())).toBe("⌥ Space");
});

test("a page that goes away while it waits for keys stops it", async () => {
  await start();
  startChoosing();
  cleanup();
  expect(callsOf("stop_choosing_hotkey")).toHaveLength(1);
});

test("the hotkeys that move a window are on a page of their own, and each can be chosen", async () => {
  await start();
  await show("ウィンドウ");
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("ホットキー");
  expect(settingsShown()).toEqual(["左半分", "右半分", "上半分", "下半分", "最大化"]);
  for (const row of [
    "左半分 コントロール オプション 左矢印",
    "右半分 コントロール オプション 右矢印",
    "上半分 コントロール オプション 上矢印",
    "下半分 コントロール オプション 下矢印",
    "最大化 コントロール オプション リターン",
  ]) {
    fireEvent.click(screen.getByRole("button", { name: row }));
  }
  expect(callsOf("choose_hotkey").map((call) => call.args.action)).toEqual([
    "leftHalf",
    "rightHalf",
    "topHalf",
    "bottomHalf",
    "maximized",
  ]);
});

test("the hotkey to switch between windows is there only where macOS lets Hako do so", async () => {
  kept = { ...kept, hotkeys: { ...kept.hotkeys, switcher: "⌥ ⇥" } };
  await start();
  await show("ウィンドウ");
  expect(settingsShown()).toEqual([
    "ウィンドウを切り替える",
    "左半分",
    "右半分",
    "上半分",
    "下半分",
    "最大化",
  ]);
  const hotkeys = within(screen.getByRole("group", { name: "ホットキー" }));
  expect(hotkeys.getAllByRole("button", { name: /オプション/ })).toHaveLength(6);
  fireEvent.click(screen.getByRole("button", { name: "ウィンドウを切り替える オプション タブ" }));
  expect(callsOf("choose_hotkey").map((call) => call.args.action)).toEqual(["switcher"]);
});

const aiFeatures = () => screen.getByRole<HTMLButtonElement>("switch", { name: "AI 機能" });
const hasAiOn = () => aiFeatures().getAttribute("aria-checked") === "true";
const question = () => screen.queryByRole("alertdialog");

test("turns the AI features on in a window of their own, and not by the switch", async () => {
  await start();
  const said = aiFeatures().getAttribute("aria-describedby");
  expect(document.getElementById(said!)?.textContent).toBe("Claude Code を使用します");
  fireEvent.click(aiFeatures());
  await settle();
  expect(callsOf("ask_for_ai")).toHaveLength(1);
  expect(callsOf("change_settings")).toEqual([]);
  expect(hasAiOn()).toBe(false);

  // The user left it, and then agreed.
  for (const agreed of [false, true]) {
    kept = { ...kept, aiFeatures: agreed };
    fireEvent.focus(window);
    await settle();
    expect(hasAiOn()).toBe(agreed);
  }
});

test("turns the AI features off without a question while none is at work", async () => {
  kept = { ...kept, aiFeatures: true };
  await start();
  fireEvent.click(aiFeatures());
  await settle();
  expect(callsOf("turn_ai_off").map(({ args }) => args)).toEqual([{ mayStop: false }]);
  expect(question()).toBeNull();
  expect(hasAiOn()).toBe(false);
});

test("asks before it stops an AI feature that is at work", async () => {
  kept = { ...kept, aiFeatures: true };
  const stopped = turnOff;
  turnOff = (mayStop) => (mayStop ? stopped(true) : "実行中の Bot があります");
  await start();
  const ask = async () => {
    fireEvent.click(aiFeatures());
    await settle();
    expect(question()?.textContent).toBe(
      "実行中の Bot があります停止して AI 機能を無効にしますか？キャンセル停止して無効化",
    );
    expect(hasAiOn()).toBe(true);
  };
  await ask();
  fireEvent.click(screen.getByRole("button", { name: "キャンセル" }));
  await settle();
  expect(question()).toBeNull();
  expect(hasAiOn()).toBe(true);

  await ask();
  fireEvent.click(screen.getByRole("button", { name: "停止して無効化" }));
  await settle();
  const asked = callsOf("turn_ai_off").map(({ args }) => args.mayStop);
  expect(asked).toEqual([false, false, true]);
  expect(question()).toBeNull();
  expect(hasAiOn()).toBe(false);
});

test("says nothing of AI features in a Hako that has none", async () => {
  kept = { ...kept, aiFeatures: null };
  await start();
  expect(settingsShown()).toEqual(["ログイン時に起動", "ランチャーを開く", "ログ"]);
});
