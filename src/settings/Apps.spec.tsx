import type { Channel } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type { AppId, Hotkeys, How, InUse } from "../shared/page/backend";
import { firstHotkeys, heard, seen } from "../shared/page/testing";
import Apps from "./Apps";
import type { AppRow } from "./backend";

import "../shared/style/values.css";
import "../shared/style/pointer.css";
import "./style.css";

let calls: { command: string; args: Record<string, unknown> }[];
// What Rust has for what is typed. A test can hand back a promise to decide when it
// answers.
let find: (query: string) => AppRow[] | Promise<AppRow[]>;
let complete: boolean;
// Ends choosing.
let end: (how?: How) => Promise<void>;
// As Rust answers when it could not start.
let fail: () => Promise<void>;
let refuse: (inUse: InUse) => void;
let hotkeysChosen: ReturnType<typeof vi.fn<(hotkeys: Hotkeys) => void>>;
let scrolledTo: (string | null)[];

beforeEach(() => {
  calls = [];
  find = () => [app("Safari"), app("Slack", "⌥ S"), app("Zoom")];
  complete = true;
  hotkeysChosen = vi.fn();
  scrolledTo = [];
  // jsdom scrolls nothing.
  Element.prototype.scrollIntoView = function (this: Element) {
    scrolledTo.push(this.querySelector(".app-name")!.textContent);
  };
  mockIPC(
    async (command, args) => {
      calls.push({ command, args: args as Record<string, unknown> });
      if (command === "search_app_hotkeys") {
        return { rows: await find((args as { query: string }).query), complete };
      }
      if (command === "remove_hotkey_of") return firstHotkeys;
      if (command !== "choose_hotkey") return;
      const { inUse } = args as { inUse: Channel<InUse> };
      refuse = (told) => act(() => inUse.onmessage(told));
      return new Promise((resolve, reject) => {
        fail = async () => {
          reject(new Error("the app is not there"));
          await settle();
        };
        end = async (how = "chosen") => {
          resolve({ how, hotkeys: firstHotkeys });
          await settle();
        };
      });
    },
    { shouldMockEvents: true },
  );
});

function idOf(name: string): AppId {
  return `app:/Applications/${name}.app`;
}

function app(name: string, hotkey: string | null = null): AppRow {
  return { id: idOf(name), name, icon: `icon://localhost/${name}`, hotkey };
}

function gone(name: string, hotkey: string): AppRow {
  return { ...app(name, hotkey), icon: null };
}

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function start() {
  const page = render(
    <Apps
      name="アプリ"
      values={null}
      change={async () => true}
      hotkeysChosen={hotkeysChosen}
      readAgain={async () => {}}
    />,
  );
  await settle();
  return page;
}

function search(): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("searchbox", { name: "検索" });
}

async function type(text: string) {
  fireEvent.change(search(), { target: { value: text } });
  await settle();
}

function rows(): HTMLElement[] {
  return [...document.querySelectorAll<HTMLElement>(".row")];
}

// The rows as they are seen, from the top.
function listed(): (string | undefined)[] {
  return rows().map((row) => seen(row.querySelector(".app-line")));
}

function row(name: string): HTMLElement {
  return rows().find((one) => one.textContent!.startsWith(name))!;
}

function button(name: string): HTMLElement {
  return within(row(name)).getByRole("button", { name: new RegExp(`^${name}`) });
}

function selected(): string[] {
  return rows()
    .filter((one) => one.dataset.selected === "true")
    .map((one) => one.querySelector(".app-name")!.textContent!);
}

// What assistive technology reads as selected while the keyboard is in the search.
function pointedAt(): Element | null {
  return document.getElementById(search().getAttribute("aria-activedescendant")!);
}

// As a click does, which the page hears of first.
function press(pressed: Element) {
  fireEvent.pointerDown(pressed);
  fireEvent.click(pressed);
}

function callsOf(command: string): Record<string, unknown>[] {
  return calls.filter((call) => call.command === command).map((call) => call.args);
}

function waiting(): string[] {
  return rows()
    .filter((one) => one.textContent!.includes("キーを入力"))
    .map((one) => one.querySelector(".app-name")!.textContent!);
}

test("lists every app under what the rows are for, and looks for new ones as it opens", async () => {
  await start();
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("ホットキー");
  expect(listed()).toEqual(["Safariなし", "Slack⌥ S", "Zoomなし"]);
  expect(callsOf("refresh_items")).toHaveLength(1);
  expect(document.activeElement).toBe(search());
});

test("the name of a row says its hotkey in words", async () => {
  await start();
  expect(button("Slack")).toBe(screen.getByRole("button", { name: "Slack オプション S" }));
  expect(button("Zoom")).toBe(screen.getByRole("button", { name: "Zoom なし" }));
});

test("says nothing before the apps have been looked for", async () => {
  complete = false;
  find = () => [];
  await start();
  expect(rows()).toEqual([]);
  expect(screen.queryByText("見つかりません")).toBeNull();

  complete = true;
  find = () => [app("Slack")];
  await act(() => emit("items-changed"));
  await settle();
  expect(listed()).toEqual(["Slackなし"]);
});

test("a row pressed waits for the keys, and shows the hotkey they became", async () => {
  await start();
  press(button("Safari"));
  expect(waiting()).toEqual(["Safari"]);
  expect(callsOf("choose_hotkey").map((args) => args.action)).toEqual([idOf("Safari")]);
  expect(document.activeElement).toBe(button("Safari"));

  find = () => [app("Slack", "⌥ S"), app("Zoom"), app("Safari", "⌥ F")];
  await end();
  expect(listed()).toEqual(["Safari⌥ F", "Slack⌥ S", "Zoomなし"]);
  expect(hotkeysChosen).toHaveBeenCalledWith(firstHotkeys);
  expect(document.activeElement).toBe(button("Safari"));
});

test("the hotkey there was does not show again between the two", async () => {
  await start();
  press(button("Safari"));
  let answer!: (rows: AppRow[]) => void;
  find = () => new Promise((resolve) => (answer = resolve));
  await end();
  expect(waiting()).toEqual(["Safari"]);
  answer([app("Safari", "⌥ F")]);
  await settle();
  expect(listed()).toEqual(["Safari⌥ F"]);
});

// Rust says that the items changed as the hotkey does, before or after its answer.
test.each(["before", "after"])(
  "nor does it when the apps are listed again just %s choosing ends",
  async (when) => {
    await start();
    press(button("Safari"));
    const answers: ((rows: AppRow[]) => void)[] = [];
    find = () => new Promise((resolve) => answers.push(resolve));
    const change = async () => {
      await act(() => emit("items-changed"));
      await settle();
    };
    if (when === "before") await change();
    await end();
    if (when === "after") await change();
    expect(answers).toHaveLength(2);

    answers[0]([app("Safari", "⌥ F")]);
    await settle();
    expect(waiting()).toEqual(["Safari"]);
    answers[1]([app("Safari", "⌥ F")]);
    await settle();
    expect(listed()).toEqual(["Safari⌥ F"]);
  },
);

test("the row that waits goes on when it is pressed again, anywhere on it", async () => {
  await start();
  press(button("Safari"));
  scrolledTo = [];
  refuse({ hotkey: "⌥ S", by: idOf("Slack"), app: "Slack", replaceable: true });
  // The row is taller now.
  expect(scrolledTo).toHaveLength(1);
  press(button("Safari"));
  press(screen.getByRole("alert"));
  expect(waiting()).toEqual(["Safari"]);
  expect(callsOf("stop_choosing_hotkey")).toHaveLength(0);
  expect(callsOf("choose_hotkey")).toHaveLength(1);
});

test("another row pressed waits in the place of the one that did", async () => {
  await start();
  press(button("Safari"));
  const first = end;
  fireEvent.pointerDown(button("Zoom"));
  expect(callsOf("stop_choosing_hotkey")).toHaveLength(1);
  await first("left");
  fireEvent.click(button("Zoom"));
  expect(waiting()).toEqual(["Zoom"]);
});

test("keys another app has are said with its name, and can be taken from it", async () => {
  await start();
  press(button("Safari"));
  refuse({ hotkey: "⌥ S", by: idOf("Slack"), app: "Slack", replaceable: true });
  expect(seen(screen.getByRole("alert"))).toBe("⌥ S は Slack で使用中");
  expect(heard(screen.getByRole("alert"))).toBe("オプション S は Slack で使用中");
  press(screen.getByRole("button", { name: "置き換える" }));
  expect(callsOf("replace_hotkey")).toHaveLength(1);

  find = () => [app("Zoom"), app("Slack"), app("Safari", "⌥ S")];
  await end();
  expect(listed()).toEqual(["Safari⌥ S", "Slackなし", "Zoomなし"]);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("keys the launcher has cannot be taken", async () => {
  await start();
  press(button("Safari"));
  refuse({ hotkey: "⌥ Space", by: "launcher", app: null, replaceable: false });
  expect(seen(screen.getByRole("alert"))).toBe("⌥ Space はランチャーで使用中");
  expect(heard(screen.getByRole("alert"))).toBe("オプション スペースはランチャーで使用中");
  expect(screen.queryByRole("button", { name: "置き換える" })).toBeNull();
});

test("a hotkey is removed while its row waits, and only one there is", async () => {
  await start();
  press(button("Safari"));
  expect(within(row("Safari")).queryByRole("button", { name: "ホットキーを解除" })).toBeNull();
  await end("stopped");

  press(button("Slack"));
  press(screen.getByRole("button", { name: "ホットキーを解除" }));
  expect(callsOf("remove_hotkey")).toHaveLength(1);
  find = () => [app("Zoom"), app("Slack"), app("Safari")];
  await end();
  expect(listed()).toEqual(["Safariなし", "Slackなし", "Zoomなし"]);
  // The second click of a double click on the button.
  fireEvent.click(button("Slack"), { detail: 2 });
  expect(waiting()).toEqual([]);
});

test("a hotkey is removed without its row waiting", async () => {
  await start();
  find = () => [app("Safari"), app("Slack"), app("Zoom")];
  press(within(row("Slack")).getByRole("button", { name: "ホットキーを解除" }));
  await settle();
  expect(callsOf("remove_hotkey_of")).toEqual([{ action: idOf("Slack") }]);
  expect(callsOf("choose_hotkey")).toHaveLength(0);
  expect(listed()).toEqual(["Safariなし", "Slackなし", "Zoomなし"]);
  expect(hotkeysChosen).toHaveBeenCalledWith(firstHotkeys);
  expect(document.activeElement).toBe(button("Slack"));
});

test("an app that is gone says so, and can only lose its hotkey, with which its row goes", async () => {
  find = () => [app("Safari"), app("Slack", "⌥ S"), gone("Zoom", "⌥ Z")];
  await start();
  expect(seen(row("Zoom"))).toBe("Zoom見つかりません⌥ Z");
  expect(heard(row("Zoom"))).toBe("Zoom見つかりませんオプション Z");
  expect(within(row("Zoom")).queryByRole("img")).toBeNull();
  press(row("Zoom").querySelector(".app-line")!);
  expect(callsOf("choose_hotkey")).toHaveLength(0);

  find = () => [app("Safari"), app("Slack", "⌥ S")];
  press(within(row("Zoom")).getByRole("button", { name: "ホットキーを解除" }));
  await settle();
  expect(callsOf("remove_hotkey_of")).toEqual([{ action: idOf("Zoom") }]);
  expect(listed()).toEqual(["Safariなし", "Slack⌥ S"]);
  expect(document.activeElement).toBe(search());
});

test("a double click on the button of an app that is gone leaves the hotkey of the next", async () => {
  find = () => [gone("Figma", "⌥ F"), app("Slack", "⌥ S")];
  await start();
  find = () => [app("Slack", "⌥ S")];
  press(within(row("Figma")).getByRole("button", { name: "ホットキーを解除" }));
  await settle();
  // The row of the next app is where the first click was.
  fireEvent.click(within(row("Slack")).getByRole("button", { name: "ホットキーを解除" }), {
    detail: 2,
  });
  expect(callsOf("remove_hotkey_of")).toEqual([{ action: idOf("Figma") }]);
});

test("apps that come and go while it is open leave the list by name, and scroll nothing", async () => {
  await start();
  scrolledTo = [];
  find = () => [gone("Zoom", "⌥ Z"), app("Slack", "⌥ S"), app("Arc"), app("Shortcuts")];
  await act(() => emit("items-changed"));
  await settle();
  expect(listed()).toEqual(["Arcなし", "Shortcutsなし", "Slack⌥ S", "Zoom見つかりません⌥ Z"]);
  expect(scrolledTo).toEqual([]);
});

test("hotkeys that changed in another window show once this one has the keyboard", async () => {
  await start();
  find = () => [app("Zoom", "⌥ Z"), app("Slack"), app("Safari")];
  fireEvent.focus(window);
  await settle();
  expect(listed()).toEqual(["Safariなし", "Slackなし", "Zoom⌥ Z"]);
});

test("what is typed lists apps by name too, the one Rust gives first selected and in sight", async () => {
  await start();
  expect(selected()).toEqual([]);
  scrolledTo = [];
  find = (query) => (query === "note" ? [app("メモ"), app("Keynote")] : []);
  await type("note");
  expect(listed()).toEqual(["Keynoteなし", "メモなし"]);
  expect(selected()).toEqual(["メモ"]);
  expect(scrolledTo).toEqual(["メモ"]);
  expect(pointedAt()).toBe(button("メモ"));
  expect(search().getAttribute("aria-controls")).toBe(
    screen.getByRole("group", { name: "アプリ" }).id,
  );

  await type("noteq");
  expect(rows()).toEqual([]);
  expect(screen.getByRole("status").textContent).toBe("見つかりません");
  expect(screen.queryByRole("heading", { level: 2 })).toBeNull();
});

test("the row selected stays so while its app is there, and the next is in sight once it goes", async () => {
  await start();
  find = () => [app("Keynote")];
  await type("note");
  scrolledTo = [];
  find = () => [app("メモ"), app("Keynote")];
  await act(() => emit("items-changed"));
  await settle();
  expect(selected()).toEqual(["Keynote"]);
  expect(scrolledTo).toEqual([]);

  find = () => [app("メモ")];
  await act(() => emit("items-changed"));
  await settle();
  expect(selected()).toEqual(["メモ"]);
  expect(scrolledTo).toEqual(["メモ"]);
});

test("an answer to what was typed before is dropped", async () => {
  await start();
  const answers = new Map<string, (rows: AppRow[]) => void>();
  find = (query) => new Promise((resolve) => answers.set(query, resolve));
  await type("z");
  await type("zo");
  answers.get("zo")!([app("Zoom")]);
  await settle();
  answers.get("z")!([app("Zed"), app("Zoom")]);
  await settle();
  expect(listed()).toEqual(["Zoomなし"]);
});

test("the arrows select a row and stop at the ends, and something typed starts over", async () => {
  await start();
  await type("s");
  scrolledTo = [];
  const pressed = ["ArrowDown", "ArrowDown", "ArrowDown", "ArrowUp"];
  const went = pressed.map((key) => {
    fireEvent.keyDown(search(), { key });
    return selected();
  });
  expect(went).toEqual([["Slack"], ["Zoom"], ["Zoom"], ["Slack"]]);
  expect(scrolledTo).toEqual(["Slack", "Zoom", "Slack"]);
  await type("sa");
  expect(selected()).toEqual(["Safari"]);
});

test("Return in the search chooses the hotkey of the selected row, and goes back for the next", async () => {
  await start();
  await type("s");
  fireEvent.keyDown(search(), { key: "ArrowDown" });
  fireEvent.keyDown(search(), { key: "Enter" });
  expect(waiting()).toEqual(["Slack"]);
  expect(document.activeElement).toBe(button("Slack"));
  await end();
  expect(document.activeElement).toBe(search());
  expect([search().selectionStart, search().selectionEnd]).toEqual([0, 1]);
});

test.each<[How, boolean]>([
  ["stopped", true],
  ["refused", true],
  ["left", false],
])("chosen from the search and %s, it goes back there: %s", async (how, back) => {
  await start();
  await type("s");
  fireEvent.keyDown(search(), { key: "Enter" });
  await end(how);
  expect(document.activeElement === search()).toBe(back);
});

test("when choosing cannot start, the keyboard goes back to the search it was in", async () => {
  await start();
  await type("s");
  fireEvent.keyDown(search(), { key: "Enter" });
  await fail();
  expect(waiting()).toEqual([]);
  expect(document.activeElement).toBe(search());
  press(button("Safari"));
  await end();
  expect(document.activeElement).toBe(button("Safari"));
});

test("an app is pointed at by an id without spaces, one that is gone too", async () => {
  find = () => [app("Google Chrome"), gone("Old Zoom", "⌥ Z")];
  await start();
  await type("o");
  expect(pointedAt()).toBe(button("Google Chrome"));
  expect(pointedAt()!.id).not.toMatch(/\s/);
  fireEvent.keyDown(search(), { key: "ArrowDown" });
  expect(pointedAt()).toBe(screen.getByRole("group", { name: "Old Zoom" }));
});

test("chosen by pressing the row, the keyboard stays on it", async () => {
  await start();
  await type("s");
  fireEvent.keyDown(search(), { key: "Enter" });
  await end("left");
  press(button("Slack"));
  await end();
  expect(document.activeElement).toBe(button("Slack"));
});

test("with nothing typed, or while an input method composes, the keys choose nothing", async () => {
  await start();
  for (const query of ["", "  "]) {
    if (query) await type(query);
    for (const key of ["ArrowDown", "Enter"]) fireEvent.keyDown(search(), { key });
    expect(selected()).toEqual([]);
  }
  await type("すらっく");
  fireEvent.keyDown(search(), { key: "Enter", isComposing: true });
  fireEvent.keyDown(search(), { key: "Enter", keyCode: 229 });
  expect(callsOf("choose_hotkey")).toHaveLength(0);
});

test("Return on an app that is gone does nothing", async () => {
  find = () => [gone("Zoom", "⌥ Z")];
  await start();
  await type("zo");
  expect(selected()).toEqual(["Zoom"]);
  fireEvent.keyDown(search(), { key: "Enter" });
  expect(callsOf("choose_hotkey")).toHaveLength(0);
});

test("what was typed is cleared with Escape and with the button, which is there only then", async () => {
  await start();
  const clear = () => screen.queryByRole("button", { name: "検索を消去" });
  expect(clear()).toBeNull();
  await type("zo");
  fireEvent.keyDown(search(), { key: "Escape" });
  await settle();
  expect(search().value).toBe("");

  await type("zo");
  press(clear()!);
  await settle();
  expect(search().value).toBe("");
  expect(document.activeElement).toBe(search());
  expect(callsOf("search_app_hotkeys").pop()).toEqual({ query: "" });
});

test("leaving the page while a row waits stops it", async () => {
  const { unmount } = await start();
  press(button("Safari"));
  unmount();
  expect(callsOf("stop_choosing_hotkey")).toHaveLength(1);
});

test("the pointer stays an arrow over all of a row, and is a hand over the button in it", async () => {
  await start();
  const buttons = [...row("Slack").querySelectorAll("button")];
  expect(buttons.map((button) => button.className)).toEqual(["app-line", "cross"]);
  expect(buttons.map((button) => getComputedStyle(button).cursor)).toEqual(["default", "pointer"]);
  await type("S");
  const clear = screen.getByRole("button", { name: "検索を消去" });
  expect(getComputedStyle(clear).cursor).toBe("pointer");
});
