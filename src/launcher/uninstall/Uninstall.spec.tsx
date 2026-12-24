import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { heard, seen } from "../../testing";
import type { Uninstalling } from "../backend";
import { Screens } from "../Screens";

const MB = 1_000_000;
const APPS = ["Slack", "Zoom"].map((name) => ({
  id: `app:/Applications/${name}.app`,
  name,
  icon: `icon://localhost/${name}`,
}));
const SLACK: Uninstalling = {
  name: "Slack",
  icon: "icon://localhost/Slack",
  stage: "asking",
  runs: true,
  measured: true,
  files: [
    { name: "Slack.app", folder: "/Applications", size: 511 * MB },
    { name: "com.tinyspeck.slackmacgap", folder: "~/Library/Caches", size: 186 * MB },
    { name: "com.tinyspeck.slackmacgap.plist", folder: "~/Library/Preferences", size: 12_000 },
  ],
};

let calls: { command: string; args: Record<string, unknown> }[];
// What Rust has of the app that is to go.
let uninstalling: Uninstalling | null;
let held: Promise<void> | undefined;
// Whether the user lets Hako control the Finder.
let permitted: boolean;
// How long the user has looked, in milliseconds.
let looked: number;

beforeEach(() => {
  calls = [];
  uninstalling = SLACK;
  held = undefined;
  permitted = true;
  looked = 0;
  const now = performance.now.bind(performance);
  vi.spyOn(performance, "now").mockImplementation(() => now() + looked);
  mockIPC(
    async (command, args) => {
      const given = args as { query: string };
      calls.push({ command, args: args as Record<string, unknown> });
      switch (command) {
        case "search_items":
          return {
            hits: APPS.filter(({ name }) => name.includes(given.query)).map((app) => ({
              ...app,
              place: null,
              inside: false,
              lacksPermission: false,
              opens: true,
              hasActions: true,
              hotkey: null,
            })),
            complete: true,
            calculation: { state: "other" },
          };
        case "item_actions":
          return [
            { action: "quit", permitted: true },
            { action: "forceQuit", permitted: true },
            { action: "uninstall", permitted },
          ];
        case "read_uninstall": {
          const answer = uninstalling;
          await held;
          return answer;
        }
      }
    },
    { shouldMockEvents: true },
  );
  // jsdom lays nothing out: 112 for what is around the files, and 30 for each.
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const files = this.querySelectorAll(".leftover").length;
    return DOMRect.fromRect({ width: 750, height: 112 + 30 * files });
  });
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function tell(event: string, payload?: unknown) {
  await act(async () => void (await emit(event, payload)));
  await settle();
}

// Rust turns to it as a screen chosen in the items, which the user goes back to from it.
const turn = (to: string, round: number) =>
  tell("launcher-turn", { to, round, back: to === "uninstall" });

async function changeTo(next: Partial<Uninstalling>) {
  uninstalling = { ...SLACK, ...next };
  await tell("uninstall-changed");
  looked += 1_000;
}

// Presses a key where the keyboard is, and says whether the page let the browser
// act on it.
async function press(init: KeyboardEventInit): Promise<boolean> {
  const left = fireEvent.keyDown(document.activeElement ?? document.body, init);
  await settle();
  return left;
}

async function start() {
  render(<Screens />);
  await settle();
  await tell("launcher-shown");
}

// Asks for it as the actions of an app do, and looks at what comes.
async function open() {
  await ask();
  await turn("uninstall", 1);
  looked += 1_000;
}

async function ask() {
  await start();
  await press({ key: "k", metaKey: true });
  for (let step = 0; step < 3; step++) await press({ key: "ArrowDown" });
  await press({ key: "Enter" });
}

function callsOf(command: string) {
  return calls.filter((call) => call.command === command).map((call) => call.args);
}

// The actions that are drawn in a way.
function drawn(as: string): (string | null)[] {
  const names = document.querySelectorAll(`.action[data-${as}] .action-name`);
  return Array.from(names, (name) => name.textContent);
}

const group = () => screen.queryByRole("group");
const title = () => screen.queryByRole("heading")?.textContent;
const files = () => screen.queryAllByRole("listitem").map((file) => file.textContent);
const buttons = () => screen.queryAllByRole("button").map(seen);
const input = () => screen.getByRole<HTMLInputElement>("combobox");

test("draws the actions that end an app at once as such, and the one that uninstalls it apart", async () => {
  await start();
  await press({ key: "k", metaKey: true });

  expect(drawn("danger")).toEqual(["強制終了", "アンインストール…"]);
  expect(drawn("apart")).toContain("アンインストール…");
});

test("asks Rust for it from the actions, which stay until the page turns", async () => {
  await start();
  await press({ key: "k", metaKey: true });
  for (let step = 0; step < 3; step++) await press({ key: "ArrowDown" });
  expect(document.activeElement?.textContent).toBe("アンインストール…");

  await press({ key: "Enter" });

  expect(callsOf("act_on_item")).toEqual([{ id: APPS[0].id, action: "uninstall" }]);
  expect(screen.getAllByRole("menuitem")).toHaveLength(4);
});

test("calls nothing off when the actions close without it having been asked for", async () => {
  await start();
  await press({ key: "k", metaKey: true });
  await press({ key: "Escape" });

  expect(screen.queryByRole("menu")).toBeNull();
  expect(callsOf("leave_uninstall")).toEqual([]);
});

test("says that it needs a permission, which Rust leads to as it is chosen", async () => {
  permitted = false;
  await start();
  await press({ key: "k", metaKey: true });
  expect(screen.getAllByRole("menuitem").map(seen)).toEqual([
    "開く ↵",
    "終了",
    "強制終了",
    "アンインストール…許可が必要",
  ]);

  for (let step = 0; step < 3; step++) await press({ key: "ArrowDown" });
  await press({ key: "Enter" });

  expect(callsOf("act_on_item")).toEqual([{ id: APPS[0].id, action: "uninstall" }]);
});

test("shows what goes to the Trash, and how much that is, before it does anything", async () => {
  await open();

  expect(callsOf("launcher_turned")).toEqual([{ round: 1, height: 202, below: 0 }]);
  expect(title()).toBe("Slack を終了してアンインストールしますか？");
  expect(files()).toEqual([
    "Slack.app/Applications511 MB",
    "com.tinyspeck.slackmacgap~/Library/Caches186 MB",
    "com.tinyspeck.slackmacgap.plist~/Library/Preferences12 KB",
  ]);
  expect(document.body.textContent).toContain("3 項目697 MB");
  expect(buttons()).toEqual(["キャンセル esc", "ゴミ箱に入れる ↵"]);
  expect(screen.queryAllByRole("button").map(heard)).toEqual([
    "キャンセル エスケープ",
    "ゴミ箱に入れる リターン",
  ]);
  expect(document.activeElement).toBe(group());
  expect(group()?.getAttribute("aria-label")).toBe(title());
  expect(callsOf("uninstall")).toEqual([]);
});

test("does not speak of quitting an app that does not run", async () => {
  uninstalling = { ...SLACK, runs: false };
  await open();
  expect(title()).toBe("Slack をアンインストールしますか？");
});

test("fills in the sizes once Rust has them, and the total with them", async () => {
  const files = SLACK.files.map((file) => ({ ...file, size: null }));
  uninstalling = { ...SLACK, measured: false, files };
  await open();
  expect(document.body.textContent).not.toMatch(/MB|不明|項目/);
  await press({ key: "Enter" });
  expect(callsOf("uninstall")).toEqual([]);

  uninstalling = SLACK;
  await tell("uninstall-changed");
  expect(document.body.textContent).toContain("3 項目697 MB");
  // Pressed before the user saw them.
  await press({ key: "Enter" });
  expect(callsOf("uninstall")).toEqual([]);
  looked += 1_000;
  await press({ key: "Enter" });
  expect(callsOf("uninstall")).toEqual([{ byForce: false }]);
});

test("says which sizes cannot be told, and that the total is more", async () => {
  const [app, caches, settings] = SLACK.files;
  uninstalling = { ...SLACK, files: [app, { ...caches, size: null }, settings] };
  await open();
  expect(files()[1]).toBe("com.tinyspeck.slackmacgap~/Library/Caches不明");
  expect(document.body.textContent).toContain("3 項目511 MB 以上");
});

test("says that the total is more only when a size cannot be told", async () => {
  await open();

  expect(document.querySelector(".total")?.textContent).toBe("3 項目697 MB");
});

// What stands out on the screen.
const failed = () => document.querySelector("[data-failed]")?.textContent;
const app = () => document.querySelector("[data-app] .leftover-name")?.textContent;
const unknown = () =>
  Array.from(document.querySelectorAll("[data-unknown]"), (size) => size.textContent);
const main = () => screen.getAllByRole<HTMLButtonElement>("button").slice(-1)[0];

test("sets the app apart from its files, and a size that cannot be told from the others", async () => {
  const [slack, caches, settings] = SLACK.files;
  uninstalling = { ...SLACK, files: [slack, { ...caches, size: null }, settings] };
  await open();

  expect(document.querySelectorAll("[data-app]")).toHaveLength(1);
  expect(app()).toBe("Slack.app");
  expect(unknown()).toEqual(["不明"]);

  // The app is not among what stayed.
  await changeTo({ stage: "left", files: [caches, settings] });
  expect(document.querySelectorAll("[data-app]")).toHaveLength(0);
});

test("has its main button in red while that deletes, and off while there is nothing to do", async () => {
  uninstalling = { ...SLACK, measured: false };
  await open();
  const looks = async (next: Partial<Uninstalling>) => {
    await changeTo(next);
    return [main().hasAttribute("data-danger"), main().disabled, failed() !== undefined];
  };

  expect(main().disabled).toBe(true);
  expect(await looks({ stage: "asking" })).toEqual([true, false, false]);
  expect(await looks({ stage: "quitting" })).toEqual([false, true, false]);
  expect(await looks({ stage: "moving" })).toEqual([false, true, false]);
  expect(await looks({ stage: "stuck" })).toEqual([true, false, true]);
  expect(await looks({ stage: "left" })).toEqual([false, false, true]);
});

test("shows that there are files under the edge of the list, until it is scrolled to its end or shorter", async () => {
  const height = vi.spyOn(Element.prototype, "scrollHeight", "get").mockReturnValue(420);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(270);
  await open();
  const list = screen.getByRole("list");
  const hasMore = () => list.hasAttribute("data-more");
  expect(hasMore()).toBe(true);

  list.scrollTop = 145;
  fireEvent.scroll(list);
  expect(hasMore()).toBe(true);

  // Less than this is no file.
  list.scrollTop = 146;
  fireEvent.scroll(list);
  expect(hasMore()).toBe(false);

  list.scrollTop = 0;
  fireEvent.scroll(list);
  expect(hasMore()).toBe(true);
  height.mockReturnValue(270);
  await changeTo({ files: SLACK.files.slice(0, 1) });
  expect(hasMore()).toBe(false);
});

test("scrolls the files with the arrows, and leaves the keys it does nothing with", async () => {
  await open();
  const scrolled: unknown[] = [];
  screen.getByRole("list").scrollBy = (...by: unknown[]) => void scrolled.push(by);

  expect(await press({ key: "ArrowDown" })).toBe(false);
  expect(await press({ key: "ArrowUp" })).toBe(false);
  expect(scrolled).toEqual([
    [0, 30],
    [0, -30],
  ]);

  expect(await press({ key: "a" })).toBe(true);
  expect(await press({ key: "Enter" })).toBe(false);
  expect(await press({ key: "Escape" })).toBe(false);
});

test("takes a change that comes while it turns", async () => {
  let release = () => {};
  held = new Promise((resolve) => (release = resolve));
  await start();
  await turn("uninstall", 1);
  held = undefined;
  await changeTo({ runs: false });
  release();
  await settle();
  expect(title()).toBe("Slack をアンインストールしますか？");
});

test("shows how far it is now when what it was before is read late", async () => {
  await open();
  let release = () => {};
  held = new Promise((resolve) => (release = resolve));
  await changeTo({ stage: "quitting" });
  held = undefined;
  await changeTo({ stage: "moving" });

  release();
  await settle();

  expect(title()).toBe("Slack をゴミ箱に入れています…");
});

test("does not turn to it, and stays as it is, once Rust has nothing of it any more", async () => {
  uninstalling = null;
  await start();
  await turn("uninstall", 1);
  expect(callsOf("launcher_turned")).toEqual([]);
  expect(input()).toBeDefined();

  uninstalling = SLACK;
  await turn("uninstall", 2);
  uninstalling = null;
  await tell("uninstall-changed");
  expect(title()).toBe("Slack を終了してアンインストールしますか？");
});

test("goes on by Enter or its button, once", async () => {
  await open();
  await press({ key: "Enter", repeat: true });
  expect(callsOf("uninstall")).toEqual([]);

  await press({ key: "Enter" });
  await press({ key: "Enter" });
  fireEvent.click(screen.getByRole("button", { name: /ゴミ箱に入れる/ }));
  expect(callsOf("uninstall")).toEqual([{ byForce: false }]);
});

test("does nothing by a key pressed as it shows, or as it shows something else", async () => {
  await ask();
  await turn("uninstall", 1);
  await press({ key: "Enter" });
  fireEvent.click(screen.getByRole("button", { name: /ゴミ箱に入れる/ }));
  expect(callsOf("uninstall")).toEqual([]);

  await changeTo({ stage: "quitting" });
  uninstalling = { ...SLACK, stage: "stuck" };
  await tell("uninstall-changed");
  await press({ key: "Enter" });
  expect(callsOf("uninstall")).toEqual([]);
});

test("asks once while its files are looked for, and not any more once the list is closed", async () => {
  await ask();
  await press({ key: "Enter" });
  expect(callsOf("act_on_item")).toHaveLength(1);
  expect(callsOf("leave_uninstall")).toEqual([]);

  await press({ key: "Escape" });
  expect(callsOf("leave_uninstall")).toHaveLength(1);
  expect(screen.queryByRole("menu")).toBeNull();
});

test("waits for the app to quit, which can be called off", async () => {
  await open();
  await press({ key: "Enter" });
  await changeTo({ stage: "quitting" });
  expect(title()).toBe("Slack を終了しています…");
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "ゴミ箱に入れる" }).disabled).toBe(
    true,
  );
  await press({ key: "Enter" });
  expect(callsOf("uninstall")).toHaveLength(1);

  await press({ key: "Escape" });
  expect(callsOf("leave_uninstall")).toHaveLength(1);
});

test("offers no way to call it off once the files go", async () => {
  await open();
  await press({ key: "Enter" });
  await changeTo({ stage: "moving" });
  expect(title()).toBe("Slack をゴミ箱に入れています…");
  expect(buttons()).toEqual(["ゴミ箱に入れる"]);
});

test("offers to force an app to quit that does not", async () => {
  await open();
  await press({ key: "Enter" });
  await changeTo({ stage: "quitting" });
  await changeTo({ stage: "stuck" });
  expect(title()).toBe("Slack を終了できませんでした");
  expect(buttons()).toEqual(["キャンセル esc", "強制終了してゴミ箱に入れる ↵"]);

  await press({ key: "Enter" });
  expect(callsOf("uninstall")).toEqual([{ byForce: false }, { byForce: true }]);
});

test("says what stayed, which Enter and Escape close", async () => {
  uninstalling = { ...SLACK, stage: "left", files: SLACK.files.slice(1) };
  await start();
  await turn("uninstall", 1);
  expect(title()).toBe("Slack の 2 項目をゴミ箱に入れられませんでした");
  expect(files()).toHaveLength(2);
  expect(document.body.textContent).not.toContain("項目186");
  expect(buttons()).toEqual(["閉じる ↵"]);

  // Pressed for something else, as it shows by itself.
  await press({ key: "Enter" });
  await press({ key: "Escape" });
  expect(callsOf("hide_launcher")).toEqual([]);

  looked += 1_000;
  await press({ key: "Enter" });
  await press({ key: "Escape" });
  expect(callsOf("hide_launcher")).toHaveLength(2);
  expect(callsOf("uninstall")).toEqual([]);
});

test("fits the window to the files as they become fewer", async () => {
  await open();
  await changeTo({ files: SLACK.files.slice(0, 2) });
  expect(callsOf("resize_launcher").slice(-1)).toEqual([{ height: 172, below: 0 }]);
});

test("leaves the window as it is while the files are as many", async () => {
  await open();
  await changeTo({ stage: "quitting" });

  // The turn gives the window its height already.
  expect(callsOf("launcher_turned")).toMatchObject([{ height: 202 }]);
  expect(callsOf("resize_launcher")).not.toContainEqual({ height: 202, below: 0 });
});

test("goes back to the list as it was on Escape, with the actions closed", async () => {
  await start();
  fireEvent.change(input(), { target: { value: "Zoom" } });
  await settle();
  await press({ key: "k", metaKey: true });
  await turn("uninstall", 1);
  expect(screen.queryByRole("combobox")).toBeNull();

  await press({ key: "Escape" });
  expect(callsOf("leave_uninstall")).toHaveLength(1);
  await turn("items", 2);

  expect(group()).toBeNull();
  expect(input().value).toBe("Zoom");
  expect(screen.getAllByRole("option")).toEqual([screen.getByRole("option", { name: "Zoom" })]);
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(input());
});

test("keeps the keyboard when something else is pressed", async () => {
  await open();
  expect(fireEvent.mouseDown(screen.getByRole("heading"))).toBe(false);
  expect(fireEvent.keyDown(document.body, { key: "Tab" })).toBe(false);
});

test("has the keyboard once the launcher shows with it", async () => {
  await start();
  await turn("uninstall", 1);
  (document.activeElement as HTMLElement).blur();
  await tell("launcher-shown");
  expect(document.activeElement).toBe(group());
});
