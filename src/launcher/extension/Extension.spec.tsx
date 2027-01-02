import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { heard } from "../../shared/page/testing";
import type { Came, ExtensionAction, ExtensionRow } from "../backend";
import { Screens } from "../Screens";
import { menu, menuRows, screenRows, typeInActions } from "../testing";

type Call = { command: string; args: Record<string, unknown> };

const TITLE = "npm パッケージを検索";
const PAUSE = 300;

let calls: Call[];
// What the script answers to what is typed, and what an action runs. A promise is waited for.
let answers: (text: string, run: string[] | null) => Came | Promise<Came>;
let acts: (run: string[]) => Came | Promise<Came>;
let extension: { name: string; title: string } | null;

const open = (address: string): ExtensionAction => ({ name: "開く", does: { open: address } });
const copy = (text: string): ExtensionAction => ({ name: "名前をコピー", does: { copy: text } });
const run = (...script: string[]): ExtensionAction => ({
  name: "バージョン",
  does: { run: script },
});

function row(title: string, ...actions: ExtensionAction[]): ExtensionRow {
  return { title, subtitle: null, detail: null, actions };
}

function list(...rows: ExtensionRow[]): Came {
  return { came: "screen", screen: { type: "list", rows } };
}

// An answer that comes once `come` is called.
function later(came: Came): { answer: Promise<Came>; come: () => Promise<void> } {
  let release = () => {};
  const answer = new Promise<Came>((resolve) => (release = () => resolve(came)));
  return {
    answer,
    come: async () => {
      await act(async () => release());
      await pass(0);
    },
  };
}

beforeEach(() => {
  calls = [];
  extension = { name: "npm", title: TITLE };
  answers = (text) => (text === "" ? { came: "nothing" } : list(row(text), row(`${text}-2`)));
  acts = () => ({ came: "nothing" });
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  mockIPC(
    async (command, args) => {
      const given = args as { text: string; run: string[] };
      calls.push({ command, args: args as Record<string, unknown> });
      switch (command) {
        case "search_items":
          return {
            hits: [
              {
                id: "extension:npm",
                name: TITLE,
                icon: "icon://localhost/npm",
                place: null,
                inside: false,
                lacks: null,
                opens: true,
                hasActions: false,
                hotkey: null,
              },
            ],
            complete: true,
            calculation: { state: "other" },
          };
        case "read_extension":
          return extension;
        case "search_extension":
          return answers(given.text, given.run);
        case "run_extension_action":
          return acts(given.run);
      }
    },
    { shouldMockEvents: true },
  );
  // jsdom lays nothing out: 60 for the input, 40 for each row, and 38 for the keys.
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const shown = this.querySelector(".extension:not([hidden])") ?? this;
    const rows = shown.querySelectorAll(".hit, .nothing-found").length;
    return DOMRect.fromRect({ width: 750, height: rows === 0 ? 60 : 98 + 40 * rows });
  });
});

async function pass(milliseconds: number) {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(milliseconds);
  });
}

async function tell(event: string, payload?: unknown) {
  await act(async () => {
    await emit(event, payload);
  });
  await pass(0);
}

const turnTo = (to: string, round: number) =>
  tell("launcher-turn", { to, round, back: to === "extension" });

// The launcher with "np" typed in it, turned to the extension that was found.
async function opened() {
  render(<Screens />);
  await pass(0);
  await tell("launcher-shown");
  fireEvent.change(input(), { target: { value: "np" } });
  await pass(0);
  await turnTo("extension", 1);
  await pass(100);
}

function input(): HTMLInputElement {
  const inputs = [...document.querySelectorAll<HTMLInputElement>(".launcher:not([hidden]) input")];
  expect(inputs).toHaveLength(1);
  return inputs[0];
}

async function type(text: string) {
  fireEvent.change(input(), { target: { value: text } });
  await pass(PAUSE);
}

async function press(key: string, held: object = {}) {
  fireEvent.keyDown(document.activeElement ?? input(), { key, ...held });
  await pass(0);
}

const rows = () => screenRows().map((option) => heard(option)?.trim());
const selected = () => heard(screenRows().find((row) => row.ariaSelected === "true"))?.trim();
const said = () => document.querySelector(".extension:not([hidden]) .nothing-found")?.textContent;
const isBusy = () => document.querySelector(".busy") !== null;
const argsOf = (command: string) =>
  calls.filter((call) => call.command === command).map(({ args }) => args);
const lastOf = (command: string) => argsOf(command).slice(-1)[0];
const footer = () => [...document.querySelectorAll(".launcher:not([hidden]) .footer-key")];

test("turns to it with its title in the input, and runs its script with nothing typed", async () => {
  await opened();
  expect(input().placeholder).toBe(TITLE);
  expect(input().value).toBe("");
  expect(document.activeElement).toBe(input());
  expect(argsOf("search_extension")).toEqual([{ name: "npm", run: null, text: "", round: [1, 1] }]);
  expect(argsOf("launcher_turned")).toEqual([{ round: 1, height: 60, below: 0 }]);
  expect(rows()).toEqual([]);
  expect(said()).toBeUndefined();
});

test("turns with the first list when that comes soon", async () => {
  answers = () => list(row("a"), row("b"));
  await opened();
  expect(rows()).toEqual(["a", "b"]);
  expect(argsOf("launcher_turned")).toEqual([{ round: 1, height: 178, below: 0 }]);
  expect(lastOf("resize_launcher")).not.toEqual({ height: 60, below: 0 });
});

test("turns without it when that takes longer, and lists it then", async () => {
  const { answer, come } = later(list(row("a")));
  answers = () => answer;
  await opened();
  expect(input().placeholder).toBe(TITLE);
  expect(rows()).toEqual([]);
  await come();
  expect(rows()).toEqual(["a"]);
  expect(lastOf("resize_launcher")).toEqual({ height: 138, below: 0 });
});

test("does not turn when no extension is open any more", async () => {
  extension = null;
  await opened();
  expect(input().placeholder).toBe("検索");
  expect(argsOf("launcher_turned")).toEqual([]);
});

test("runs the script once nothing more is typed for a moment", async () => {
  await opened();
  fireEvent.change(input(), { target: { value: "z" } });
  await pass(PAUSE - 1);
  fireEvent.change(input(), { target: { value: "zo" } });
  await pass(PAUSE - 1);
  expect(argsOf("search_extension")).toHaveLength(1);
  await pass(1);
  expect(lastOf("search_extension")).toMatchObject({ text: "zo" });
  expect(rows()).toEqual(["zo", "zo-2"]);
  expect(selected()).toBe("zo");
});

test("keeps the list before while an answer is waited for, and drops one that comes late", async () => {
  await opened();
  await type("a");
  const slow = later(list(row("slow")));
  answers = (text) => (text === "ab" ? slow.answer : list(row(text)));
  await type("ab");
  expect(rows()).toEqual(["a", "a-2"]);

  fireEvent.change(input(), { target: { value: "abc" } });
  expect(argsOf("stop_extension_search")).toHaveLength(1);
  await slow.come();
  expect(rows()).toEqual(["a", "a-2"]);
  await pass(PAUSE);
  expect(rows()).toEqual(["abc"]);

  const rounds = [...argsOf("search_extension"), ...argsOf("stop_extension_search")];
  const numbers = rounds.map(({ round }) => (round as number[])[1]);
  expect(new Set(numbers).size).toBe(numbers.length);
});

test("says that it is busy only once a script takes long, however long the user types", async () => {
  await opened();
  const slow = later(list(row("a")));
  answers = () => slow.answer;
  for (let typed = "a"; typed.length < 9; typed += "a") {
    fireEvent.change(input(), { target: { value: typed } });
    await pass(200);
    expect(isBusy()).toBe(false);
  }
  await pass(100);
  await pass(999);
  expect(isBusy()).toBe(false);
  await pass(1);
  expect(isBusy()).toBe(true);
  await slow.come();
  expect(isBusy()).toBe(false);
});

test("shows what a script says as it fails in the place of the list, and searches on", async () => {
  await opened();
  await type("a");
  answers = () => ({ came: "failed", said: "npm につながりません" });
  await type("b");
  expect(rows()).toEqual([]);
  expect(said()).toBe("npm につながりません");
  expect(footer()).toEqual([]);

  answers = () => ({ came: "timedOut" });
  await type("c");
  expect(said()).toBe("タイムアウトしました");

  answers = (text) => list(row(text));
  await type("d");
  expect(said()).toBeUndefined();
  expect(rows()).toEqual(["d"]);
});

test("says that nothing is found, but not of a kana that is being typed", async () => {
  await opened();
  answers = () => list();
  fireEvent.compositionStart(input());
  await type("めm");
  expect(said()).toBeUndefined();
  fireEvent.compositionEnd(input());
  await pass(0);
  expect(said()).toBe("見つかりません");

  // That of before stays while the next is typed, and says nothing more once it is done.
  const sizes = argsOf("resize_launcher").length;
  fireEvent.compositionStart(input());
  fireEvent.change(input(), { target: { value: "めもm" } });
  await pass(0);
  expect(said()).toBe("見つかりません");
  fireEvent.compositionEnd(input());
  await pass(0);
  expect(argsOf("resize_launcher")).toHaveLength(sizes);
});

test("leaves the keys to an input method that composes", async () => {
  answers = () => list(row("a", open("https://a.example/")));
  await opened();
  await press("Enter", { isComposing: true });
  await press("Escape", { keyCode: 229 });
  expect(argsOf("open_from_extension")).toEqual([]);
  expect(argsOf("leave_extension")).toEqual([]);
});

test("opens the address of the selected row on Enter, and of the one clicked", async () => {
  answers = () => list(row("a", open("https://a.example/")), row("b", open("https://b.example/")));
  await opened();
  expect(footer().map(heard)).toEqual([expect.stringMatching(/^開く/)]);
  await press("ArrowDown");
  await press("Enter");
  await press("Enter", { repeat: true });
  fireEvent.click(screenRows()[0]);
  expect(argsOf("open_from_extension")).toEqual([
    { name: "npm", address: "https://b.example/" },
    { name: "npm", address: "https://a.example/" },
  ]);
});

test("does nothing with a row that has no action", async () => {
  answers = () => list(row("a"));
  await opened();
  expect(footer()).toEqual([]);
  await press("Enter");
  await press("k", { metaKey: true });
  fireEvent.click(screen.getByRole("option"));
  expect(menu()).toBeNull();
  expect(calls.map(({ command }) => command)).not.toContain("open_from_extension");
});

test("lists the actions of a row on Command+K, the first with Enter", async () => {
  answers = () => list(row("a", open("https://a.example/"), copy("a")));
  await opened();
  await press("k", { metaKey: true });
  const items = menuRows();
  expect(items.map((item) => item.querySelector(".action-name")?.textContent)).toEqual([
    "開く",
    "名前をコピー",
  ]);
  expect(items[0].querySelector(".action-key")).not.toBeNull();
  expect(items[1].querySelector(".action-key")).toBeNull();

  await press("Escape");
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(input());
  await press("k", { metaKey: true });
  await press("ArrowDown");
  await press("Enter");
  expect(argsOf("take_answer")).toEqual([{ answer: "a", how: "copy" }]);
});

test("its actions are found by the names the extension gives them", async () => {
  answers = () => list(row("a", open("https://a.example/"), copy("a")));
  await opened();
  await press("k", { metaKey: true });
  await typeInActions("名前");
  expect(menuRows()).toHaveLength(1);
  await press("Enter");
  expect(argsOf("take_answer")).toEqual([{ answer: "a", how: "copy" }]);
  expect(argsOf("open_from_extension")).toEqual([]);
  expect(input().value).toBe("");
});

test("runs what an action says once, however often Enter is pressed", async () => {
  const versions = later({ came: "nothing" });
  answers = () => list(row("a", run("./versions.sh", "a")));
  acts = () => versions.answer;
  await opened();
  await press("Enter");
  await press("Enter");
  await pass(1000);
  expect(isBusy()).toBe(true);
  await versions.come();
  await press("Enter");
  expect(argsOf("run_extension_action")).toEqual([{ name: "npm", run: ["./versions.sh", "a"] }]);
  expect(argsOf("hide_after_extension")).toEqual([{ turn: 1 }]);
});

test("goes back from the list an action opened to the one before, as it was", async () => {
  await opened();
  answers = (text, script) =>
    script
      ? list(row(`${script[1]} ${text}`))
      : list(row(text), row(`${text}-2`, run("./versions.sh", "zod")));
  acts = () => list(row("4.0.0"), row("3.9.0"));
  await type("zod");
  await press("ArrowDown");
  await press("Enter");
  expect(rows()).toEqual(["4.0.0", "3.9.0"]);
  expect(input().value).toBe("");
  expect(document.activeElement).toBe(input());

  await type("3");
  expect(lastOf("search_extension")).toMatchObject({
    run: ["./versions.sh", "zod"],
    text: "3",
  });
  expect(rows()).toEqual(["zod 3"]);

  await press("Escape");
  expect(input().value).toBe("zod");
  expect(document.activeElement).toBe(input());
  expect(selected()).toBe("zod-2");
  expect(argsOf("leave_extension")).toEqual([]);
  expect(lastOf("resize_launcher")).toEqual({ height: 178, below: 0 });

  await press("Escape", { repeat: true });
  expect(argsOf("leave_extension")).toEqual([]);
  await press("Escape");
  expect(argsOf("leave_extension")).toHaveLength(1);
});

test("stops the search of a list the user goes back from", async () => {
  answers = () => list(row("a", run("./more.sh")));
  acts = () => list(row("b"));
  await opened();
  await press("Enter");
  const slow = later(list(row("slow")));
  answers = () => slow.answer;
  await type("x");
  fireEvent.click(document.querySelector(".extension:not([hidden]) .back")!);
  await pass(0);
  expect(argsOf("stop_extension_search")).toHaveLength(1);
  await slow.come();
  expect(rows()).toEqual(["a"]);
});

test("shows nothing of an action the user went back from", async () => {
  const slow = later(list(row("late")));
  answers = () => list(row("a", run("./more.sh")));
  acts = (script) => (script[0] === "./more.sh" ? list(row("b", run("./slow.sh"))) : slow.answer);
  await opened();
  await press("Enter");
  expect(rows()).toEqual(["b"]);
  await press("Enter");
  await press("Escape");
  expect(rows()).toEqual(["a"]);
  await slow.come();
  expect(rows()).toEqual(["a"]);
});

test("lists what was typed and had no answer once the user is back from another list", async () => {
  answers = () => list(row("a", run("./more.sh")));
  acts = () => list(row("b"));
  await opened();
  const slow = later(list(row("late")));
  answers = (_, script) => (script ? list(row("c")) : slow.answer);
  await type("ab");
  await press("Enter");
  expect(rows()).toEqual(["b"]);
  expect(argsOf("stop_extension_search")).toHaveLength(1);
  await type("x");
  expect(rows()).toEqual(["c"]);

  answers = (text) => list(row(text));
  await press("Escape");
  expect(input().value).toBe("ab");
  expect(rows()).toEqual(["ab"]);
});

test.each([
  ["goes back", () => press("Escape")],
  ["types on", () => type("x")],
  ["opens the clipboard history", () => tell("launcher-covered")],
])("neither hides nor shows what an action came to once the user %s", async (_, goOn) => {
  for (const came of [{ came: "nothing" }, { came: "failed", said: "x" }, list(row("late"))]) {
    const slow = later(came as Came);
    answers = () => list(row("a", run("./more.sh")));
    acts = (script) => (script[0] === "./more.sh" ? list(row("b", run("./slow.sh"))) : slow.answer);
    await opened();
    await press("Enter");
    answers = () => list(row("c"));
    await press("Enter");
    await goOn();
    const before = document.body.textContent;
    await slow.come();
    expect(document.body.textContent).toBe(before);
    expect(argsOf("hide_after_extension")).toEqual([]);
    cleanup();
  }
});

test("runs one script at a time, whichever list the user is in, and still opens a page", async () => {
  const slow = later(list(row("late")));
  answers = () => list(row("a", run("./more.sh")), row("b", open("https://b.example/")));
  acts = (script) => (script[0] === "./more.sh" ? list(row("c", run("./slow.sh"))) : slow.answer);
  await opened();
  await press("Enter");
  await press("Enter");
  await press("Escape");
  await press("Enter");
  expect(argsOf("run_extension_action")).toHaveLength(2);
  await press("ArrowDown");
  await press("Enter");
  expect(argsOf("open_from_extension")).toHaveLength(1);

  await slow.come();
  await press("ArrowUp");
  await press("Enter");
  expect(rows()).toEqual(["c"]);
});

test("closes the actions as another list opens, and selects the row that was clicked", async () => {
  const slow = later(list(row("late")));
  const actions = [run("./more.sh"), copy("a")];
  answers = () => list(row("a", ...actions), row("b", ...actions));
  acts = () => slow.answer;
  await opened();
  fireEvent.click(screenRows()[1]);
  await press("k", { metaKey: true });
  expect(menu()).not.toBeNull();
  await slow.come();
  await press("Escape");
  expect(selected()).toBe("b");
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(input());
});

test("says that an action failed where a search does", async () => {
  answers = () => list(row("a", run("./more.sh")));
  acts = () => ({ came: "failed", said: null });
  await opened();
  await press("Enter");
  expect(rows()).toEqual([]);
  expect(said()).toBe("エラーが発生しました");
  expect(isBusy()).toBe(false);
});

test("is under the clipboard history as the items are, and searches for what is pasted", async () => {
  answers = (text) => list(row(text || "a", open("https://a.example/"), copy("a")));
  await opened();
  await press("k", { metaKey: true });
  await tell("launcher-covered");
  const covered = () => document.querySelector(".extension")?.hasAttribute("data-covered");
  expect(covered()).toBe(true);
  expect(menu()).toBeNull();
  expect(document.querySelector(".extension .caret-line")).not.toBeNull();
  expect(input().hasAttribute("aria-activedescendant")).toBe(false);

  // What an answer says is there, and the window as large, before the history closes.
  answers = () => list();
  await type("none");
  expect(said()).toBe("見つかりません");
  expect(lastOf("resize_launcher")).toEqual({ height: 138, below: 0 });

  answers = (text) => list(row(text));
  await type("zod");
  await tell("launcher-uncovered");
  expect(covered()).toBe(false);
  expect(rows()).toEqual(["zod"]);
  expect(document.activeElement).toBe(input());
});

test("goes back to the text typed in the launcher, and leaves nothing of it in the page", async () => {
  answers = () => list(row("secret", run("./more.sh")));
  acts = () => list(row("secret of an action"));
  await opened();
  await press("Enter");
  await turnTo("items", 2);
  expect(input().value).toBe("np");
  expect(document.body.textContent).not.toContain("secret");
  expect(document.querySelector(".extension")).toBeNull();
});
