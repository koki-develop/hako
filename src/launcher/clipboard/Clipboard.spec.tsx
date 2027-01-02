import { act, fireEvent, screen } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import { heard } from "../../shared/page/testing";
import { actionsInput, chosenAction, drawn, menuRows, screenRows, typeInActions } from "../testing";
import {
  actions,
  callsOf,
  COMMAND_K,
  copied,
  hold,
  input,
  last,
  openHistory,
  pass,
  press,
  rows,
  rust,
  said,
  selected,
  settle,
  standInForRust,
  start,
  tell,
  texts,
  turn,
  type,
  whole,
} from "./testing";

beforeEach(standInForRust);

const COPY = { key: "Enter", metaKey: true };
const PASTE = { key: "Enter" };
const PASTE_TEXT_ALONE = { key: "Enter", shiftKey: true };

const taken = () => callsOf("take_clip");

test("shows what Enter does with a clip, and does it on a click", async () => {
  await openHistory();
  const paste = () => screen.queryByRole("button", { name: /貼り付け/ });
  await press(COMMAND_K);
  expect(paste()).toBeNull();
  await press({ key: "Escape" });

  fireEvent.click(paste()!);
  await settle();

  expect(taken()).toEqual([{ id: 3, how: "paste" }]);
});

test("tells assistive technology which list the input has, and of none where nothing is listed", async () => {
  await start();
  await turn("clipboard", 1);
  expect(input().getAttribute("aria-expanded")).toBe("false");

  await tell("launcher-shown");
  expect(input().getAttribute("aria-expanded")).toBe("true");
  expect(input().getAttribute("aria-controls")).toBe(screen.getByRole("listbox").id);

  await type("ない");
  expect(input().getAttribute("aria-expanded")).toBe("false");
  expect(input().hasAttribute("aria-controls")).toBe(false);
});

const COMMAND_X = { key: "x", metaKey: true };

const deleted = () => callsOf("delete_clip").map(({ id }) => id);

// ---- The list

test("says so in few words when there is nothing to show", async () => {
  rust.history = [];
  await openHistory();
  expect(said()).toBe("履歴はありません");
  await press(COMMAND_K);
  await press(COMMAND_X);
  expect(actions()).toEqual([]);
  expect(deleted()).toEqual([]);
});

test("says so when nothing is found, or the history cannot be opened", async () => {
  await openHistory();
  await type("領収書");
  expect(said()).toBe("見つかりません");

  rust.state = "failed";
  await type("");
  expect(said()).toBe("履歴の読み込みに失敗しました");
});

const announced = () => callsOf("announce").map(({ text }) => text);

test("has macOS announce it a moment after the last letter, unless a clip is found meanwhile", async () => {
  await openHistory();
  await type("領収");
  await pass(1000);
  await type("領収書");
  await pass(1399);
  expect(announced()).toEqual([]);
  await pass(1);
  expect(announced()).toEqual(["見つかりません"]);

  await type("領収");
  await pass(1000);
  await type("");
  await pass(10_000);
  expect(announced()).toHaveLength(1);
});

test("has macOS announce an empty history once it is on the screen, and not once it is hidden", async () => {
  rust.history = [];
  await start();
  await turn("clipboard", 1);
  await pass(10_000);
  expect(announced()).toEqual([]);

  await tell("launcher-shown");
  await pass(1000);
  await tell("launcher-hidden");
  await pass(10_000);
  expect(announced()).toEqual([]);

  await turn("clipboard", 2);
  await tell("launcher-shown");
  await pass(1400);
  expect(announced()).toEqual(["履歴はありません"]);
});

test("has macOS announce that the history cannot be opened", async () => {
  rust.state = "failed";
  await openHistory();
  await pass(1400);
  expect(announced()).toEqual(["履歴の読み込みに失敗しました"]);
});

test("has macOS announce nothing while an input method composes, until it is done", async () => {
  await openHistory();
  fireEvent.compositionStart(input());
  await type("領収書");
  await pass(10_000);
  expect(announced()).toEqual([]);

  await act(async () => void fireEvent.compositionEnd(input()));
  await pass(1400);
  expect(announced()).toEqual(["見つかりません"]);
});

test("says the app it was copied from and when, or when alone once the app is gone", async () => {
  rust.history[1].app = null;
  await openHistory();
  expect(screen.getByText("Safari")).toBeDefined();
  expect(screen.getByText("14:05")).toBeDefined();

  await press({ key: "ArrowDown" });
  expect(screen.queryByText("Safari")).toBeNull();
  expect(screen.getByText("13:05")).toBeDefined();
});

test("moves the selection by the keys of the launcher, and shows the whole of each", async () => {
  await openHistory();

  await press({ key: "ArrowDown" });
  expect(whole()).toBe(texts[1]);
  await press({ key: "n", ctrlKey: true });
  await press({ key: "n", ctrlKey: true });
  expect(whole()).toBe(texts[2]);
  await press({ key: "p", ctrlKey: true });
  expect(whole()).toBe(texts[1]);
});

test("selects a row that is clicked, and does nothing else", async () => {
  await openHistory();

  fireEvent.click(screen.getByText("見積の件です"));
  await settle();

  expect(selected()).toBe("見積の件です");
  expect(callsOf("run_item")).toEqual([]);
  expect(callsOf("hide_launcher")).toEqual([]);
});

test("selects a row above the selected one that is clicked", async () => {
  await openHistory();
  await press({ key: "ArrowDown" });
  await press({ key: "ArrowDown" });

  fireEvent.click(screenRows()[1]);

  expect(selected()).toBe("git fetch origin main");
});

test("keeps the keys it does something with from the input", async () => {
  await openHistory();
  for (const key of [{ key: "ArrowDown" }, { key: "ArrowUp" }, PASTE, COPY, { key: "Escape" }]) {
    expect(await press(key)).toBe(false);
  }
  expect(await press({ ...COMMAND_K, repeat: true })).toBe(false);
  expect(actions()).toEqual([]);
  expect(await press(COMMAND_K)).toBe(false);
  expect(actions()).not.toEqual([]);
});

test("lights the row under the pointer until a key is pressed, and has the actions over the list", async () => {
  await openHistory();
  const lit = () => document.querySelector(".clipboard")?.hasAttribute("data-pointer");
  const place = () => document.querySelector(".clipboard")?.getAttribute("data-actions");
  fireEvent.mouseMove(document.body, { movementX: 1 });
  expect(lit()).toBe(true);

  await press({ key: "ArrowDown" });
  expect(lit()).toBe(false);

  expect(place()).toBeNull();
  await press(COMMAND_K);
  expect(place()).toBe("over");
});

// ---- Taking a clip out of it

test("takes the selected clip by Enter, with what is held saying how", async () => {
  await openHistory();
  await press({ key: "ArrowDown" });

  await press(PASTE);
  await press(PASTE_TEXT_ALONE);
  await press(COPY);

  expect(taken()).toEqual([
    { id: 2, how: "paste" },
    { id: 2, how: "pasteTextAlone" },
    { id: 2, how: "copy" },
  ]);
  // Rust hides the launcher once it has read the clip.
  expect(callsOf("run_item")).toEqual([]);
  expect(callsOf("hide_launcher")).toEqual([]);
  expect(rows()).toHaveLength(3);
});

test("takes a clip once however long a key is held", async () => {
  await openHistory();
  for (const key of [PASTE, PASTE_TEXT_ALONE, COPY]) {
    await press(key);
    await press({ ...key, repeat: true });
  }

  expect(taken()).toHaveLength(3);
});

test("takes nothing where nothing is selected", async () => {
  await openHistory();
  await type("領収書");
  await press(PASTE);

  expect(taken()).toEqual([]);
});

test("does nothing on Enter again while a clip is read, and can take one after", async () => {
  await openHistory();
  const release = hold("take_clip");
  await press(PASTE);
  await press(PASTE);
  await press({ key: "Shift", shiftKey: true });
  await press(PASTE_TEXT_ALONE);
  expect(taken()).toHaveLength(1);
  expect(callsOf("stop_taking")).toEqual([]);

  await release();
  await press(PASTE);
  expect(taken()).toHaveLength(2);
});

test("takes a clip no more once the user does something else while it is read", async () => {
  await openHistory();
  const ways = [
    () => press({ key: "ArrowDown" }),
    () => type("件"),
    async () => void fireEvent.click(screenRows()[0]),
    async () => void fireEvent.click(screen.getByRole("button", { name: /アクション/ })),
  ];
  const release = hold("take_clip");
  for (const [index, leave] of ways.entries()) {
    await press(PASTE);
    expect(taken()).toHaveLength(index + 1);
    await leave();
    expect(callsOf("stop_taking")).toHaveLength(index + 1);
  }

  // What was left does not hold up the next, nor end it.
  await press({ key: "Escape" });
  await press(PASTE);
  await release();
  expect(taken()).toHaveLength(ways.length + 1);
  expect(callsOf("stop_taking")).toHaveLength(ways.length);
});

test("stays as it is when nothing comes of taking a clip", async () => {
  await openHistory();
  rust.failing.add("take_clip");
  await press(PASTE);

  rust.failing.clear();
  await press(PASTE);
  expect(taken()).toHaveLength(2);
  expect(rows()).toHaveLength(3);
});

test("stays on the selected clip when something is copied", async () => {
  await openHistory();
  await pass(500);
  rust.history = [copied(4, "いまコピーした", -500), ...rust.history];

  await tell("clips-changed");

  expect(rows()).toHaveLength(4);
  expect(selected()).toBe("金曜の定例は 15 時から");
});

test("selects what was copied just before it was opened, once that is kept", async () => {
  await openHistory();
  await pass(500);
  rust.history = [copied(4, "直前にコピーした", 10), ...rust.history];

  await tell("clips-changed");

  expect(selected()).toBe("直前にコピーした");
  expect(whole()).toBe("直前にコピーした");
});

test.each<[string, () => unknown]>([
  ["a key is pressed", () => press({ key: "Shift" })],
  ["the list is scrolled", () => fireEvent.scroll(screen.getByRole("listbox").parentElement!)],
  ["a clip is clicked", () => fireEvent.click(screenRows()[0])],
  ["the whole is scrolled", () => fireEvent.wheel(screen.getByRole("region"))],
  ["the whole is pressed", () => fireEvent.pointerDown(screen.getByRole("region"))],
  [
    "the actions are opened",
    () => fireEvent.click(screen.getByRole("button", { name: /アクション/ })),
  ],
])("leaves the selection to the user once %s", async (_what, act) => {
  await openHistory();
  await act();
  rust.history = [copied(4, "直前にコピーした", 10), ...rust.history];

  await tell("clips-changed");

  expect(rows()).toHaveLength(4);
  expect(selected()).toBe("金曜の定例は 15 時から");
});

test("hides on Escape", async () => {
  await openHistory();
  await press({ key: "Escape" });

  expect(callsOf("hide_launcher")).toHaveLength(1);
});

test("leaves the keys to an input method while it composes", async () => {
  await openHistory();
  for (const key of [
    PASTE,
    PASTE_TEXT_ALONE,
    COPY,
    { key: "Escape" },
    { key: "ArrowDown" },
    COMMAND_K,
    COMMAND_X,
  ]) {
    expect(await press({ ...key, isComposing: true })).toBe(true);
    expect(await press({ ...key, keyCode: 229 })).toBe(true);
  }

  expect(callsOf("hide_launcher")).toEqual([]);
  expect(taken()).toEqual([]);
  expect(deleted()).toEqual([]);
  expect(actions()).toEqual([]);
  expect(selected()).toBe("金曜の定例は 15 時から");
});

function chosen(): string | undefined {
  return chosenAction();
}

// ---- The actions

test("opens the actions on Command+K, with the first chosen", async () => {
  await openHistory();
  await press(COMMAND_K);

  expect(actions()).toEqual(["貼り付け ↵", "コピー ⌘↵", "削除 ⌘X", "すべて削除…"]);
  expect(chosen()).toBe("貼り付け ↵");
});

// Opens the actions and goes down to one.
async function openActionsAt(name: string) {
  await press(COMMAND_K);
  const at = actions().findIndex((action) => action?.startsWith(name));
  for (let step = 0; step < at; step++) await press({ key: "ArrowDown" });
}

test("draws the actions that delete as such, and the first of them apart from the others", async () => {
  await openHistory();
  await openActionsAt("すべて削除…");
  expect(drawn("danger")).toEqual(["削除", "すべて削除…"]);
  expect(drawn("apart")).toEqual(["削除"]);

  await press({ key: "Enter" });
  expect(drawn("danger")).toEqual(["すべて削除"]);
});

test("offers to paste the text alone only of a text with styles", async () => {
  rust.history[1].styled = true;
  await openHistory();
  await press({ key: "ArrowDown" });
  await press(COMMAND_K);

  expect(actions()).toEqual([
    "貼り付け ↵",
    "書式なしで貼り付け ⇧↵",
    "コピー ⌘↵",
    "削除 ⌘X",
    "すべて削除…",
  ]);
  expect(menuRows().map(heard)).toEqual([
    "貼り付け リターン",
    "書式なしで貼り付け シフト リターン",
    "コピー コマンド リターン",
    "削除 コマンド X",
    "すべて削除…",
  ]);
});

test("takes the clip with the actions, by Enter on one, by its key or by a click", async () => {
  rust.history[0].styled = true;
  await openHistory();
  const ways: [() => Promise<unknown>, string][] = [
    [() => press(PASTE), "paste"],
    [() => press(PASTE_TEXT_ALONE), "pasteTextAlone"],
    [() => press(COPY), "copy"],
    [
      async () => {
        await press({ key: "ArrowDown" });
        await press(PASTE);
      },
      "pasteTextAlone",
    ],
    [async () => void fireEvent.click(screen.getByText("コピー")), "copy"],
  ];
  for (const [take, how] of ways) {
    await press(COMMAND_K);
    await take();
    await settle();
    expect(last("take_clip")).toEqual({ id: 3, how });
    expect(actions()).toEqual([]);
    expect(document.activeElement).toBe(input());
  }
  expect(callsOf("stop_taking")).toEqual([]);
});

test("deletes nothing by the keys that take a clip while deleting is chosen", async () => {
  await openHistory();
  for (const key of [PASTE_TEXT_ALONE, COPY]) {
    await openActionsAt("削除");
    await press(key);
    await press({ key: "Escape" });
  }

  expect(deleted()).toEqual([]);
  expect(taken()).toEqual([{ id: 3, how: "copy" }]);
});

test("deletes the selected clip with the actions, by Enter or a click", async () => {
  await openHistory();
  await press({ key: "ArrowDown" });
  await openActionsAt("削除");
  await press({ key: "Enter" });

  expect(deleted()).toEqual([2]);
  expect(rows()).toEqual(["金曜の定例は 15 時から", "見積の件です"]);
  expect(selected()).toBe("見積の件です");
  expect(actions()).toEqual([]);
  expect(document.activeElement).toBe(input());

  await press({ ...COMMAND_K, key: "K" });
  fireEvent.click(screen.getByText("削除"));
  await settle();
  expect(deleted()).toEqual([2, 1]);
});

test("chooses an action by the keys that move a selection, and stops at the ends", async () => {
  await openHistory();
  await press(COMMAND_K);

  await press({ key: "ArrowUp" });
  expect(chosen()).toBe("貼り付け ↵");
  await press({ key: "ArrowDown" });
  await press({ key: "ArrowDown" });
  await press({ key: "n", ctrlKey: true });
  await press({ key: "n", ctrlKey: true });
  expect(chosen()).toBe("すべて削除… ↵");
  await press({ key: "p", ctrlKey: true });
  expect(chosen()).toBe("削除 ↵");
  expect(selected()).toBe("金曜の定例は 15 時から");
});

test("closes the actions alone on Command+K, Escape or a press elsewhere", async () => {
  await openHistory();
  const ways = [
    () => press(COMMAND_K),
    () => press({ key: "Escape" }),
    async () => void fireEvent.mouseDown(screen.getByRole("region")),
  ];
  for (const close of ways) {
    await press(COMMAND_K);
    expect(actions()).toHaveLength(4);
    await close();
    await settle();
    expect(actions()).toEqual([]);
    expect(document.activeElement).toBe(input());
  }

  expect(callsOf("hide_launcher")).toEqual([]);
  expect(rows()).toHaveLength(3);
});

test("only closes the actions on a press on another clip", async () => {
  await openHistory();
  const second = screenRows()[1];
  for (const [open, clip] of [
    [true, "金曜の定例は 15 時から"],
    [false, "git fetch origin main"],
  ] as const) {
    if (open) await press(COMMAND_K);
    fireEvent.mouseDown(second);
    fireEvent.click(second);
    await settle();
    expect(actions()).toEqual([]);
    expect(selected()).toBe(clip);
  }
});

test("opens and closes the actions with their button", async () => {
  await openHistory();
  const button = screen.getByRole("button", { name: /アクション/ });
  for (const count of [4, 0]) {
    fireEvent.mouseDown(button);
    fireEvent.click(button);
    await settle();
    expect(actions()).toHaveLength(count);
  }
});

test("does a key held down once", async () => {
  await openHistory();
  await press(COMMAND_K);
  await press({ ...COMMAND_K, repeat: true });
  expect(actions()).toHaveLength(4);
  await press({ key: "Enter", repeat: true });
  await press({ ...COPY, repeat: true });
  expect(taken()).toEqual([]);

  await press({ key: "Escape" });
  await press(COMMAND_X);
  await press({ ...COMMAND_X, repeat: true });
  expect(deleted()).toEqual([3]);
});

test("what is typed is for the actions while they are open", async () => {
  await openHistory();
  await press(COMMAND_K);

  expect(document.activeElement).not.toBe(input());
  expect(await press({ key: "Tab" })).toBe(false);
  await typeInActions("copy");
  expect(actions()).toEqual(["コピー ↵"]);
  expect(input().value).toBe("");
  await press({ key: "Enter" });
  expect(callsOf("take_clip")).toEqual([{ id: rust.history[0].id, how: "copy" }]);
});

test("deleting all asks after it was found too, and what is typed then goes nowhere", async () => {
  await openHistory();
  await press(COMMAND_K);
  await typeInActions("all");
  expect(actions()[0]).toBe("すべて削除… ↵");
  await press({ key: "Enter" });
  expect(actionsInput()).toBeUndefined();
  await press({ key: "x", metaKey: true });
  await press({ key: "Enter" });
  expect(input().value).toBe("");
  expect(callsOf("delete_clip")).toEqual([]);

  // The list is a new one then.
  await press({ key: "Escape" });
  expect(actions()).toHaveLength(4);
  expect(chosen()).toBe("貼り付け ↵");
  expect(actionsInput()?.value).toBe("");
});

test("keeps the keyboard in the input of the history on Tab", async () => {
  await openHistory();

  expect(document.activeElement).toBe(input());
  expect(await press({ key: "Tab" })).toBe(false);
  expect(await press({ key: "Tab", shiftKey: true })).toBe(false);
});

test("deletes the clip the actions opened for, whatever the list becomes", async () => {
  await openHistory();
  const release = hold("search_clips");
  fireEvent.change(input(), { target: { value: "件" } });
  await press(COMMAND_K);
  await release();
  expect(selected()).toBe("見積の件です");

  await press(COMMAND_X);

  expect(deleted()).toEqual([3]);
  expect(actions()).toEqual([]);
});

// ---- Deleting

test("deletes on Command+X, and selects what takes its place", async () => {
  await openHistory();

  expect(await press(COMMAND_X)).toBe(false);
  expect(selected()).toBe("git fetch origin main");
  await press({ key: "ArrowDown" });
  await press({ ...COMMAND_X, key: "X" });
  expect(selected()).toBe("git fetch origin main");
  expect(deleted()).toEqual([3, 1]);
});

test("deletes one clip however often the key is pressed before it is gone", async () => {
  await openHistory();
  const release = hold("delete_clip");
  await press(COMMAND_X);
  await press(COMMAND_X);

  await release();

  expect(deleted()).toEqual([3]);
  await press(COMMAND_X);
  expect(deleted()).toEqual([3, 2]);
});

test("keeps what is typed while something is deleted, and lists what it finds", async () => {
  await openHistory();
  await type("git");
  const release = hold("delete_clip");
  await press(COMMAND_X);
  await type("件");

  await release();

  expect(input().value).toBe("件");
  expect(rows()).toEqual(["見積の件です"]);
});

test("keeps what is typed while everything is deleted", async () => {
  await openHistory();
  await type("git");
  await openActionsAt("すべて削除…");
  await press({ key: "Enter" });
  await press({ key: "ArrowDown" });
  const release = hold("delete_all_clips");
  await press({ key: "Enter" });
  await type("件");

  await release();

  expect(input().value).toBe("件");
  expect(said()).toBe("履歴はありません");
});

test("leaves the row there when it could not be deleted, and can try again", async () => {
  await openHistory();
  rust.failing.add("delete_clip");
  await press(COMMAND_X);
  expect(rows()).toHaveLength(3);
  expect(selected()).toBe("金曜の定例は 15 時から");

  rust.failing.clear();
  await press(COMMAND_X);
  expect(rows()).toHaveLength(2);
});

test("cuts text selected in the input, and deletes nothing", async () => {
  await openHistory();
  await type("件");
  input().setSelectionRange(0, 1);

  expect(await press(COMMAND_X)).toBe(true);
  expect(deleted()).toEqual([]);
});

test("does not list again what was deleted when an earlier search answers late", async () => {
  await openHistory();
  const release = hold("search_clips");
  fireEvent.change(input(), { target: { value: " " } });
  await press(COMMAND_X);

  await release();

  expect(rows()).not.toContain("金曜の定例は 15 時から");
});

test("asks before it deletes everything, with how many there are in all", async () => {
  await openHistory();
  await type("件");
  await openActionsAt("すべて削除…");
  await press({ key: "Enter" });

  expect(screen.getByRole("menu", { name: "3 件の履歴をすべて削除しますか？" })).toBeDefined();
  expect(actions()).toEqual(["すべて削除", "キャンセル"]);

  // Nothing is chosen yet, and the key that deletes one deletes nothing.
  await press({ key: "Enter" });
  await press(COPY);
  await press(COMMAND_X);
  expect(callsOf("delete_all_clips")).toEqual([]);
  expect(taken()).toEqual([]);
  expect(deleted()).toEqual([]);

  await press({ key: "ArrowDown" });
  await press({ key: "Enter" });
  expect(callsOf("delete_all_clips")).toHaveLength(1);
  expect(input().value).toBe("");
  expect(said()).toBe("履歴はありません");
});

test("goes back to the actions from the question on Escape or by its answer", async () => {
  await openHistory();
  const ways = [
    () => press({ key: "Escape" }),
    async () => {
      await press({ key: "ArrowUp" });
      expect(chosen()).toBe("キャンセル");
      await press({ key: "Enter" });
    },
  ];
  for (const goBack of ways) {
    await openActionsAt("すべて削除…");
    await press({ key: "Enter" });
    await goBack();
    expect(actions()).toEqual(["貼り付け ↵", "コピー ⌘↵", "削除 ⌘X", "すべて削除…"]);
    expect(chosen()).toBe("貼り付け ↵");
    await press({ key: "Escape" });
  }
  expect(callsOf("delete_all_clips")).toEqual([]);
});
