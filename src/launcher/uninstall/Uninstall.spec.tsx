import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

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

async function press(init: KeyboardEventInit) {
  fireEvent.keyDown(document.activeElement ?? document.body, init);
  await settle();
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

const group = () => screen.queryByRole("group");
const title = () => screen.queryByRole("heading")?.textContent;
const files = () => screen.queryAllByRole("listitem").map((file) => file.textContent);
const buttons = () => screen.queryAllByRole("button").map((button) => button.textContent);
const input = () => screen.getByRole<HTMLInputElement>("combobox");

test("asks Rust for it from the actions, which stay until the page turns", async () => {
  await start();
  await press({ key: "k", metaKey: true });
  for (let step = 0; step < 3; step++) await press({ key: "ArrowDown" });
  expect(document.activeElement?.textContent).toBe("アンインストール…");

  await press({ key: "Enter" });

  expect(callsOf("act_on_item")).toEqual([{ id: APPS[0].id, action: "uninstall" }]);
  expect(screen.getAllByRole("menuitem")).toHaveLength(4);
});

test("says that it needs a permission, which Rust leads to as it is chosen", async () => {
  permitted = false;
  await start();
  await press({ key: "k", metaKey: true });
  expect(screen.getAllByRole("menuitem").map((item) => item.textContent)).toEqual([
    "開く↵",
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
  expect(buttons()).toEqual(["キャンセルesc", "ゴミ箱に入れる↵"]);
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
  expect(buttons()).toEqual(["キャンセルesc", "強制終了してゴミ箱に入れる↵"]);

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
  expect(buttons()).toEqual(["閉じる↵"]);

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
