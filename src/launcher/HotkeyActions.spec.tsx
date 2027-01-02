import type { Channel } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { How, InUse } from "../shared/page/backend";
import { heard, seen } from "../shared/page/testing";
import Launcher from "./Launcher";
import {
  actionsInput,
  alone,
  chosenAction,
  itemOf,
  menuItems,
  menuRows,
  screenRows,
  searchInput,
} from "./testing";

// The hotkey of an app, or of what Hako does, chosen from its actions. What else the actions do is in
// EntryActions.spec.tsx.

const slack = "app:/Applications/Slack.app";
const mail = "app:/System/Applications/Mail.app";
const names: Record<string, string> = { [slack]: "Slack", [mail]: "メール" };

const bots = "command:bots";
const clips = "command:clipboard-history";
// What the hotkey of what Hako does goes by, which is not the id of its item.
const ofHako: Record<string, string> = {
  [bots]: "bots",
  [clips]: "clipboardHistory",
  "command:restart": "restart",
};

let listed: Record<string, string>;
let mayHaveOne: boolean;
let calls: { command: string; args: Record<string, unknown> }[];
let actions: string[];
let hotkeys: Record<string, string | null>;
// Ends choosing.
let end: (how: How) => Promise<void>;
let refuse: (inUse: InUse) => void;

beforeEach(() => {
  vi.useFakeTimers();
  calls = [];
  listed = names;
  mayHaveOne = true;
  actions = ["quit", "forceQuit", "uninstall"];
  hotkeys = { [slack]: null, [mail]: "⌥ M" };
  mockIPC(
    (command, args) => {
      calls.push({ command, args: args as Record<string, unknown> });
      const { id, inUse } = args as { id: string; inUse: Channel<InUse> };
      if (command === "search_items") {
        const hits = Object.entries(listed).map(([id, name]) =>
          itemOf({ id, name, icon: `icon://localhost/${name}`, ...alone }),
        );
        return { hits, complete: true, calculation: { state: "other" } };
      }
      if (command === "item_actions") return actions.map((action) => ({ action, permitted: true }));
      if (command === "hotkey_of_item" && !mayHaveOne) return null;
      if (command === "hotkey_of_item") return { id: ofHako[id] ?? id, hotkey: hotkeys[id] };
      if (command !== "choose_hotkey") return;
      refuse = (told) => act(() => inUse.onmessage(told));
      return new Promise((resolve) => {
        end = async (how) => {
          await act(async () => resolve({ how, hotkeys: { launcher: "⌥ Space" } }));
          await settle();
        };
      });
    },
    { shouldMockEvents: true },
  );
});

afterEach(() => {
  vi.useRealTimers();
});

async function settle() {
  await act(() => vi.advanceTimersByTimeAsync(0));
}

async function start() {
  render(<Launcher />);
  await settle();
  await act(() => emit("launcher-shown"));
}

// Presses a key where the keyboard is.
async function press(init: KeyboardEventInit) {
  fireEvent.keyDown(document.activeElement!, init);
  await settle();
}

const COMMAND_K = { key: "k", metaKey: true };

async function openActions(steps = 0) {
  for (let step = 0; step < steps; step++) await press({ key: "ArrowDown" });
  await press(COMMAND_K);
}

// Goes to the hotkey, which comes after opening the app and the two that quit it.
async function choose() {
  await press({ key: "ArrowDown" });
  await press({ key: "ArrowDown" });
  await press({ key: "ArrowDown" });
  await press({ key: "Enter" });
}

const input = searchInput;
const isListed = () => menuRows().length > 0;
const items = menuItems;
const dialog = () => document.querySelector<HTMLElement>(".hotkey-choice");
const used = () => dialog()?.querySelector(".hotkey-used");
const announced = () => callsOf("announce").map(({ text }) => text);

function callsOf(command: string) {
  return calls.filter((call) => call.command === command).map((call) => call.args);
}

const usedBySafari: InUse = {
  hotkey: "⌥ S",
  by: "app:/Applications/Safari.app",
  app: "Safari",
  replaceable: true,
};

const isApart = () => menuRows().map(({ dataset }) => dataset.apart !== undefined);

test("the hotkey of an app comes between quitting it and uninstalling it, by what there is to do", async () => {
  await start();
  await openActions();
  expect(items()).toEqual(["開く ↵", "終了", "強制終了", "ホットキーを設定…", "アンインストール…"]);
  expect(isApart()).toEqual([false, false, false, true, true]);
  await press({ key: "Escape" });
  await openActions(1);
  expect(items()).toEqual(["開く ↵", "終了", "強制終了", "ホットキーを変更…", "アンインストール…"]);
});

test("an app that does not run can have one too", async () => {
  actions = ["uninstall"];
  await start();
  await openActions();
  expect(items()).toEqual(["開く ↵", "ホットキーを設定…", "アンインストール…"]);
  expect(isApart()).toEqual([false, true, true]);
});

test("no hotkey is chosen while the files of the app are looked for to uninstall it", async () => {
  actions = ["uninstall"];
  await start();
  await openActions();
  await press({ key: "ArrowDown" });
  await press({ key: "ArrowDown" });
  await press({ key: "Enter" });
  await press({ key: "ArrowUp" });
  await press({ key: "Enter" });
  expect(callsOf("act_on_item")).toEqual([{ id: slack, action: "uninstall" }]);
  expect(callsOf("choose_hotkey")).toEqual([]);
  expect(isListed()).toBe(true);
});

test("chosen, it is shown for a moment, and then the search goes on", async () => {
  await start();
  await openActions();
  await choose();
  expect(isListed()).toBe(false);
  expect(document.activeElement).toBe(dialog());
  expect(screen.getByRole("dialog", { name: "Slack のホットキー" }).textContent).toBe(
    "Slack のホットキーキーを入力",
  );
  expect(callsOf("choose_hotkey").map(({ action }) => action)).toEqual([slack]);

  hotkeys[slack] = "⌥ S";
  await end("chosen");
  expect(seen(dialog())).toBe("Slack のホットキー⌥ S");
  expect(heard(dialog())).toBe("Slack のホットキーオプション S");
  expect(announced()).toEqual(["Slack のホットキー オプション S"]);
  expect(dialog()?.querySelector("svg")).not.toBeNull();
  await act(() => vi.advanceTimersByTimeAsync(999));
  expect(dialog()).not.toBeNull();
  await act(() => vi.advanceTimersByTimeAsync(1));
  expect(dialog()).toBeNull();
  expect(document.activeElement).toBe(input());
  expect(callsOf("run_item")).toEqual([]);
  expect(callsOf("hide_launcher")).toEqual([]);
});

async function showChosen() {
  await start();
  await openActions();
  await choose();
  hotkeys[slack] = "⌥ S";
  await end("chosen");
  expect(document.activeElement).toBe(input());
}

test("a letter pressed while it is shown is the search's, and closes it at once", async () => {
  await showChosen();
  expect(fireEvent.keyDown(input(), { key: "z" })).toBe(true);
  expect(dialog()).toBeNull();
});

test("Command alone leaves it shown, and Command+K then only closes it", async () => {
  await showChosen();
  await press({ key: "Meta", metaKey: true });
  expect(dialog()).not.toBeNull();
  await press(COMMAND_K);
  expect(dialog()).toBeNull();
  expect(isListed()).toBe(false);
});

test.each(["Enter", "Escape"])("%s while it is shown only closes it", async (key) => {
  await showChosen();
  await press({ key });
  expect(dialog()).toBeNull();
  expect(callsOf("run_item")).toEqual([]);
  expect(callsOf("hide_launcher")).toEqual([]);
});

test("a press on it while it is shown closes it", async () => {
  await showChosen();
  fireEvent.mouseDown(dialog()!.firstElementChild!);
  expect(dialog()).toBeNull();
});

test("the hotkey there is stays in view while another is chosen, and can go", async () => {
  await start();
  await openActions(1);
  await choose();
  expect(seen(dialog())).toBe("メールのホットキー⌥ Mキーを入力");
  expect(heard(dialog())).toBe("メールのホットキーオプション Mキーを入力");
  fireEvent.keyDown(dialog()!, { key: "Alt", altKey: true });
  expect(seen(dialog())).toBe("メールのホットキー⌥ M⌥");
  expect(screen.getByRole("img", { name: "キーを入力" }).textContent).toBe("⌥");
  fireEvent.keyUp(dialog()!, { key: "Alt" });
  expect(seen(dialog())).toBe("メールのホットキー⌥ Mキーを入力");
  fireEvent.click(screen.getByRole("button", { name: "ホットキーを解除" }));
  expect(callsOf("remove_hotkey")).toHaveLength(1);

  hotkeys[mail] = null;
  await end("chosen");
  expect(seen(dialog())).toBe("メールのホットキーなし");
  expect(announced()).toEqual(["メールのホットキー なし"]);
  expect(dialog()?.querySelector("svg")).toBeNull();
  await act(() => vi.advanceTimersByTimeAsync(1000));
  expect(dialog()).toBeNull();
});

test("an app without one has nothing to take away", async () => {
  await start();
  await openActions();
  await choose();
  expect(screen.queryByRole("button", { name: "ホットキーを解除" })).toBeNull();
});

test("keys in use are said with what has them, and can be taken", async () => {
  await start();
  await openActions();
  await choose();
  refuse(usedBySafari);
  expect(seen(used())).toBe("⌥ S は Safari で使用中");
  expect(heard(used())).toBe("オプション S は Safari で使用中");
  expect(announced()).toEqual(["オプション S は Safari で使用中"]);
  const take = screen.getByRole("button", { name: "置き換える リターン" });
  expect(seen(take)).toBe("置き換える ↵");
  fireEvent.click(take);
  expect(callsOf("replace_hotkey")).toHaveLength(1);

  refuse({ hotkey: "⌥ Space", by: "launcher", app: null, replaceable: false });
  expect(seen(used())).toBe("⌥ Space はランチャーで使用中");
  expect(announced()).toEqual([
    "オプション S は Safari で使用中",
    "オプション スペースはランチャーで使用中",
  ]);
  expect(screen.queryByRole("button", { name: /^置き換える/ })).toBeNull();
});

test.each<How>(["stopped", "refused"])("%s, it goes back to the actions", async (how) => {
  await start();
  await openActions();
  await choose();
  await end(how);
  expect(dialog()).toBeNull();
  expect(items()).toHaveLength(5);
  expect(chosenAction()).toBe("ホットキーを設定… ↵");
});

test("left with Command+K, it closes", async () => {
  await start();
  await openActions();
  await choose();
  await end("left");
  expect(dialog()).toBeNull();
  expect(isListed()).toBe(false);
  expect(document.activeElement).toBe(input());
});

test("a press elsewhere closes it and does nothing to what it lands on", async () => {
  await start();
  await openActions();
  await choose();
  const row = screenRows()[1];
  fireEvent.mouseDown(row);
  fireEvent.click(row);
  expect(dialog()).toBeNull();
  expect(callsOf("stop_choosing_hotkey")).toHaveLength(1);
  expect(callsOf("run_item")).toEqual([]);
});

test.each<How>(["left", "chosen"])(
  "hidden meanwhile, it leaves alone what is open next: %s",
  async (how) => {
    await start();
    await openActions();
    await choose();
    await act(() => emit("launcher-hidden"));
    expect(dialog()).toBeNull();
    expect(callsOf("stop_choosing_hotkey")).toHaveLength(1);
    const before = end;
    await act(() => emit("launcher-shown"));
    await openActions();
    await before(how);
    await act(() => vi.advanceTimersByTimeAsync(2000));
    expect(items()).toHaveLength(5);
  },
);

test("hidden while the hotkey is shown, the next actions stay open", async () => {
  await start();
  await openActions();
  await choose();
  await end("chosen");
  await act(() => emit("launcher-hidden"));
  await act(() => emit("launcher-shown"));
  await openActions();
  await act(() => vi.advanceTimersByTimeAsync(2000));
  expect(items()).toHaveLength(5);
});

test("at each step the launcher stays as it is, with room below for what is shown", async () => {
  await start();
  // Its place is as high as the list, of two that can be done.
  const heights = { menu: 126, dialog: 82, used: 154, usedInTwoLines: 173 };
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    if (!/actions(-place)?\b/.test(this.className))
      return DOMRect.fromRect({ width: 750, height: 185 });
    const inUse = seen(used())?.includes("Safari") ? heights.used : heights.usedInTwoLines;
    const height = isListed() ? heights.menu : used() ? inUse : heights.dialog;
    const isPlace = this.className === "actions-place";
    const y = 185 + 8;
    return DOMRect.fromRect({ y, width: 268, height: isPlace ? heights.menu : height });
  });
  calls = [];
  await openActions();
  await choose();
  refuse(usedBySafari);
  refuse({ hotkey: "⌃ ⌥ Space", by: "switcher", app: null, replaceable: true });
  await end("chosen");
  await act(() => vi.advanceTimersByTimeAsync(1000));
  const room = (below: number) => ({ height: 185, below });
  expect(callsOf("resize_launcher")).toEqual([0, 135, 135, 163, 182, 182, 135, 0].map(room));
  vi.restoreAllMocks();
});

test("what Hako does can have a hotkey, which is asked for by the name of what it does", async () => {
  listed = { [bots]: "Bots" };
  actions = [];
  hotkeys = { [bots]: null };
  await start();
  await openActions();
  expect(items()).toEqual(["開く ↵", "ホットキーを設定…"]);

  await press({ key: "ArrowDown" });
  await press({ key: "Enter" });

  expect(callsOf("choose_hotkey").map(({ action }) => action)).toEqual(["bots"]);
  expect(seen(dialog())).toContain("Bots のホットキー");
});

test("is titled by what the hotkey is for, as where other keys are in use", async () => {
  listed = { "command:restart": "Hako を再起動" };
  actions = [];
  hotkeys = { "command:restart": null };
  await start();
  await openActions();
  await press({ key: "ArrowDown" });
  await press({ key: "Enter" });
  expect(seen(dialog())).toContain("Hako の再起動のホットキー");
});

test("the settings of a feature that has more of them come below its hotkey", async () => {
  listed = { [clips]: "クリップボード履歴" };
  actions = ["openSettings"];
  hotkeys = { [clips]: "⇧ ⌘ V" };
  await start();
  await openActions();
  expect(items()).toEqual(["開く ↵", "ホットキーを変更…", "設定を開く"]);
  expect(isApart()).toEqual([false, true, false]);

  await press({ key: "ArrowDown" });
  await press({ key: "ArrowDown" });
  await press({ key: "Enter" });

  expect(callsOf("act_on_item")).toEqual([{ id: clips, action: "openSettings" }]);
});

test("has nothing but what Enter does where there is no hotkey to choose", async () => {
  listed = { "update:update": "アップデート" };
  actions = [];
  hotkeys = {};
  mayHaveOne = false;
  await start();
  await openActions();
  expect(items()).toEqual(["開く ↵"]);
});

test.each(["せってい", "open settings"])("the settings are found by %s", async (text) => {
  listed = { [clips]: "クリップボード履歴" };
  actions = ["openSettings"];
  hotkeys = { [clips]: "⇧ ⌘ V" };
  await start();
  await openActions();
  fireEvent.change(actionsInput()!, { target: { value: text } });
  await settle();
  expect(items()).toContain("設定を開く ↵");
});

test("what Hako does takes its hotkey from another, but not from the launcher", async () => {
  listed = { [bots]: "Bots" };
  actions = [];
  hotkeys = { [bots]: null };
  await start();
  await openActions();
  await press({ key: "ArrowDown" });
  await press({ key: "Enter" });

  refuse({ hotkey: "⌥ Space", by: "launcher", app: null, replaceable: false });
  expect(seen(used())).toBe("⌥ Space はランチャーで使用中");
  refuse({ hotkey: "⇧ ⌘ V", by: "clipboardHistory", app: null, replaceable: true });
  expect(seen(used())).toContain("⇧ ⌘ V はクリップボード履歴で使用中");
  expect(seen(dialog())).toContain("置き換える");
});
