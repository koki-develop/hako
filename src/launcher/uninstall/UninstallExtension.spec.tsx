import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { heard, seen } from "../../shared/page/testing";
import type { ExtensionToGo } from "../backend";
import { Screens } from "../Screens";
import { alone, drawn, itemOf } from "../testing";

const NPM: ExtensionToGo = {
  title: "npm パッケージを検索",
  icon: "icon://localhost/npm",
};
const ID = "extension:npm";

let calls: { command: string; args: unknown }[];
// What Rust has the page ask about.
let toGo: ExtensionToGo | null;
// How uninstalling it ends.
let ends: Promise<void>;
// How long the user has looked, in milliseconds.
let looked: number;

beforeEach(() => {
  calls = [];
  toGo = NPM;
  ends = Promise.resolve();
  looked = 0;
  const now = performance.now.bind(performance);
  vi.spyOn(performance, "now").mockImplementation(() => now() + looked);
  mockIPC(
    (command, args) => {
      calls.push({ command, args });
      switch (command) {
        case "search_items":
          return {
            hits: [
              {
                ...itemOf({ id: ID, name: NPM.title, icon: NPM.icon, ...alone }),
                hasActions: true,
              },
            ],
            complete: true,
            calculation: { state: "other" },
          };
        case "item_actions":
          return [{ action: "uninstallExtension", permitted: true }];
        case "hotkey_of_item":
          return null;
        case "read_extension_uninstall":
          return toGo;
        case "uninstall_extension":
          return ends;
      }
    },
    { shouldMockEvents: true },
  );
  // jsdom lays nothing out: a title that says that it failed is as long as two lines.
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    return DOMRect.fromRect({
      width: 750,
      height: this.querySelector("[data-failed]") ? 130 : 112,
    });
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

async function press(init: KeyboardEventInit) {
  fireEvent.keyDown(document.activeElement ?? document.body, init);
  await settle();
}

async function start() {
  render(<Screens />);
  await settle();
  await tell("launcher-shown");
}

const turn = (to: string, round: number) =>
  tell("launcher-turn", { to, round, back: to !== "items" });

async function open() {
  await start();
  fireEvent.change(input(), { target: { value: "npm" } });
  await settle();
  await turn("uninstallExtension", 1);
}

function callsOf(command: string) {
  return calls.filter((call) => call.command === command).map((call) => call.args);
}

const input = () => screen.getByRole<HTMLInputElement>("combobox");
const title = () => screen.queryByRole("heading")?.textContent;
const buttons = () => screen.queryAllByRole("button").map(seen);
const danger = () =>
  screen
    .queryAllByRole("button")
    .filter((button) => button.hasAttribute("data-danger"))
    .map(seen)[0];

test("is asked for in the actions of an extension", async () => {
  await start();
  await press({ key: "k", metaKey: true });
  expect(screen.getAllByRole("menuitem").map(seen)).toEqual(["開く ↵", "アンインストール…"]);
  expect(drawn("danger")).toEqual(["アンインストール…"]);

  await press({ key: "ArrowDown" });
  await press({ key: "Enter" });
  expect(callsOf("act_on_item")).toEqual([{ id: ID, action: "uninstallExtension" }]);
});

test("asks before it does anything", async () => {
  await open();

  expect(callsOf("launcher_turned")).toEqual([{ round: 1, height: 112, below: 0 }]);
  expect(title()).toBe("「npm パッケージを検索」をアンインストールしますか？");
  expect(document.querySelector("img")?.getAttribute("src")).toBe(NPM.icon);
  expect(buttons()).toEqual(["キャンセル esc", "アンインストール ↵"]);
  expect(screen.queryAllByRole("button").map(heard)).toEqual([
    "キャンセル エスケープ",
    "アンインストール リターン",
  ]);
  expect(danger()).toBe("アンインストール ↵");
  expect(document.activeElement).toBe(screen.getByRole("group"));
  expect(screen.getByRole("group").getAttribute("aria-label")).toBe(title());
  expect(callsOf("uninstall_extension")).toEqual([]);
  // VoiceOver says it with the screen.
  expect(callsOf("announce")).toEqual([]);
});

test("uninstalls it once, and not by a key pressed as the question shows", async () => {
  await open();
  await press({ key: "Enter" });
  expect(callsOf("uninstall_extension")).toEqual([]);

  looked += 1_000;
  await press({ key: "Enter", repeat: true });
  expect(callsOf("uninstall_extension")).toEqual([]);
  await press({ key: "Enter" });
  await press({ key: "Enter" });
  fireEvent.click(screen.getByRole("button", { name: /アンインストール/ }));
  expect(callsOf("uninstall_extension")).toHaveLength(1);
  // Rust turns the page.
  expect(callsOf("leave_extension_uninstall")).toEqual([]);
});

test("goes back to the text typed on Escape and by the button", async () => {
  await open();
  await press({ key: "Escape" });
  fireEvent.click(screen.getByRole("button", { name: /キャンセル/ }));
  expect(callsOf("leave_extension_uninstall")).toHaveLength(2);
  expect(callsOf("uninstall_extension")).toEqual([]);

  await turn("items", 2);
  expect(input().value).toBe("npm");
  expect(document.activeElement).toBe(input());
  expect(title()).toBeUndefined();
});

test("says that it did not go, which Enter and Escape close", async () => {
  ends = Promise.reject(new Error("no"));
  ends.catch(() => {});
  await open();
  looked += 1_000;
  await press({ key: "Enter" });

  expect(title()).toBe("「npm パッケージを検索」をアンインストールできませんでした");
  expect(document.querySelector("[data-failed]")?.textContent).toBe(title());
  expect(buttons()).toEqual(["閉じる ↵"]);
  expect(danger()).toBeUndefined();
  expect(callsOf("resize_launcher").slice(-1)).toEqual([{ height: 130, below: 0 }]);

  expect(callsOf("announce")).toEqual([{ text: title() }]);

  // Pressed for something else, as it shows by itself.
  await press({ key: "Enter" });
  await press({ key: "Escape" });
  expect(callsOf("leave_extension_uninstall")).toEqual([]);
  looked += 1_000;
  await press({ key: "Enter" });
  await press({ key: "Escape" });
  expect(callsOf("leave_extension_uninstall")).toHaveLength(2);
  expect(callsOf("uninstall_extension")).toHaveLength(1);
});

test("does not turn to the question once Rust asks it no more", async () => {
  toGo = null;
  await open();
  expect(callsOf("launcher_turned")).toEqual([]);
  expect(input()).toBeDefined();
});
