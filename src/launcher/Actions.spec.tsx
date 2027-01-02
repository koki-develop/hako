import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { ENTER } from "../shared/keys/shortcuts";
import { heard, seen } from "../shared/page/testing";
import type { Action } from "./ActionRow";
import { Actions } from "./Actions";
import { ActionsPlace } from "./ActionsPlace";
import { actionsInput, chosenAction, drawn, menuItems, menuRows, typeInActions } from "./testing";

// What the list of actions shows and does by itself. What each screen lists in it is in the specs
// of the screens, and which ones a text finds in matching.spec.ts.

const run = () => {};
const DELETE = { key: "x" };
const HOTKEY: Action = { name: "ホットキーを設定…", also: ["Set Hotkey"], apart: true, run };

function show(actions: Action[], on: { onClose?: () => void; onResize?: () => void } = {}) {
  const shown = (pending: boolean) => (
    <ActionsPlace pending={pending}>
      <Actions actions={pending ? [] : actions} pending={pending} onClose={run} {...on} />
    </ActionsPlace>
  );
  const { rerender } = render(shown(false));
  return { rerender: () => rerender(shown(false)) };
}

function press(init: KeyboardEventInit & { keyCode?: number }): boolean {
  return fireEvent.keyDown(document.activeElement!, init);
}

// What an input method has in the input while it composes, and then as it is done.
async function compose(...texts: string[]) {
  fireEvent.compositionStart(actionsInput()!);
  for (const text of texts) await typeInActions(text);
}
const finish = () => fireEvent.compositionEnd(actionsInput()!);

afterEach(() => vi.restoreAllMocks());

test("has the keyboard in its input, which points at the selected action", () => {
  show([{ name: "開く", shortcut: ENTER, run }, HOTKEY]);
  expect(document.activeElement).toBe(actionsInput());
  expect(actionsInput()?.getAttribute("aria-label")).toBe("アクションを検索");
  expect(chosenAction()).toBe("開く ↵");
  expect(screen.getByRole("listbox", { name: "アクション" }).id).toBe(
    actionsInput()?.getAttribute("aria-controls"),
  );
  expect(drawn("selected")).toEqual(["開く"]);

  press({ key: "ArrowDown" });
  expect(drawn("selected")).toEqual(["ホットキーを設定…"]);
  expect(chosenAction()).toBe("ホットキーを設定… ↵");
  expect(menuRows().map((row) => row.ariaSelected)).toEqual(["false", "true"]);
});

test("shows Enter on the selected action, and the other keys on the others", () => {
  show([
    { name: "貼り付け", shortcut: ENTER, run },
    { name: "削除", shortcut: DELETE, run },
    { name: "アンインストール…", permitted: false, run },
  ]);
  expect(menuItems()).toEqual(["貼り付け ↵", "削除 ⌘X", "アンインストール…権限が必要"]);
  press({ key: "ArrowDown" });
  expect(menuItems()).toEqual(["貼り付け", "削除 ↵", "アンインストール…権限が必要"]);
  expect(menuRows().map(heard)[1]).toBe("削除 リターン");
  press({ key: "ArrowDown" });
  expect(menuItems()).toEqual(["貼り付け", "削除 ⌘X", "アンインストール…権限が必要"]);
});

test("draws what cannot be taken back as such, unless it lacks a permission and only leads to it", () => {
  show([
    { name: "開く", run },
    { name: "強制終了", danger: true, run },
    { name: "削除", danger: true, permitted: true, run },
    { name: "アンインストール…", danger: true, permitted: false, run },
  ]);

  expect(drawn("danger")).toEqual(["強制終了", "削除"]);
  expect(drawn("forbidden")).toEqual(["アンインストール…"]);
});

test("draws a line above an action that is apart, but not above the first, and none once filtered", async () => {
  show([HOTKEY, { name: "終了", run }, { ...HOTKEY, name: "アンインストール…" }]);
  expect(drawn("apart")).toEqual(["アンインストール…"]);

  await typeInActions("hotkey");
  expect(menuItems()).toEqual(["ホットキーを設定… ↵", "アンインストール…"]);
  expect(drawn("apart")).toEqual([]);
});

test("what is typed selects the first that it finds, which Enter does", async () => {
  const quit = vi.fn();
  const force = vi.fn();
  show([
    { name: "開く", run },
    { name: "強制終了", also: ["Force Quit"], run: force },
    { name: "終了", also: ["Quit"], run: quit },
  ]);
  press({ key: "ArrowDown" });
  await typeInActions("quit");
  expect(menuItems()).toEqual(["終了 ↵", "強制終了"]);

  press({ key: "Enter" });
  press({ key: "Enter", repeat: true });
  expect(quit).toHaveBeenCalledTimes(1);

  press({ key: "ArrowDown" });
  await typeInActions("");
  expect(chosenAction()).toBe("開く ↵");
  expect(menuItems()).toHaveLength(3);
  expect(force).not.toHaveBeenCalled();
});

test("says that nothing is found, where Enter does nothing and the other keys do what they do", async () => {
  vi.useFakeTimers();
  const del = vi.fn();
  const open = vi.fn();
  show([
    { name: "開く", shortcut: ENTER, run: open },
    { name: "削除", shortcut: DELETE, run: del },
  ]);
  await typeInActions("rename");
  expect(document.querySelector(".actions")?.textContent).toBe("見つかりません");
  expect(actionsInput()?.getAttribute("aria-expanded")).toBe("false");
  expect(actionsInput()?.hasAttribute("aria-activedescendant")).toBe(false);

  expect(press({ key: "Enter" })).toBe(false);
  press({ key: "ArrowDown" });
  expect(open).not.toHaveBeenCalled();
  press({ key: "x", metaKey: true });
  expect(del).toHaveBeenCalledTimes(1);
  vi.useRealTimers();
});

test("text selected in the input is cut, and what has that key is not done", async () => {
  const del = vi.fn();
  show([{ name: "削除", shortcut: DELETE, run: del }]);
  await typeInActions("削");
  actionsInput()!.setSelectionRange(0, 1);
  expect(press({ key: "x", metaKey: true })).toBe(true);
  expect(del).not.toHaveBeenCalled();

  actionsInput()!.setSelectionRange(1, 1);
  expect(press({ key: "x", metaKey: true })).toBe(false);
  expect(del).toHaveBeenCalledTimes(1);
});

test("keeps the keys it does something with, and leaves the others to the input", () => {
  const act = vi.fn();
  show([
    { name: "開く", run: act },
    { name: "削除", shortcut: DELETE, run: act },
  ]);

  for (const key of [
    { key: "ArrowDown" },
    { key: "ArrowUp" },
    { key: "Escape" },
    { key: "Enter" },
    { key: "x", metaKey: true },
    { key: "k", metaKey: true },
  ]) {
    expect(press(key)).toBe(false);
  }
  expect(act).toHaveBeenCalledTimes(2);
  for (const key of [{ key: "c", metaKey: true }, { key: "a" }, { key: "ArrowLeft" }])
    expect(press(key)).toBe(true);
});

test("Escape closes it at once, also with text typed, and not as it is held", async () => {
  const onClose = vi.fn();
  show([{ name: "開く", run }], { onClose });
  await typeInActions("o");
  press({ key: "Escape", repeat: true });
  expect(onClose).not.toHaveBeenCalled();
  press({ key: "Escape" });
  expect(onClose).toHaveBeenCalledTimes(1);
});

test("what is composed finds too, and keeps what was found while it finds nothing", async () => {
  show([
    { name: "開く", also: ["ひらく"], run },
    { ...HOTKEY, also: ["ほっときーをせってい"] },
  ]);
  await compose("h");
  expect(menuItems()).toHaveLength(2);
  for (const text of ["ほ", "ほt", "ほっ", "ほっt", "ほっと"]) {
    await typeInActions(text);
    expect(menuItems()).toEqual(["ホットキーを設定… ↵"]);
  }

  await typeInActions("ほっとk");
  finish();
  expect(menuItems()).toEqual([]);
  expect(screen.getByText("見つかりません")).toBeDefined();
});

test("the keys are those of the input method while it composes, the one that ends it too", async () => {
  const act = vi.fn();
  const onClose = vi.fn();
  show(
    [
      { name: "終了", also: ["しゅうりょう"], run: act },
      { name: "強制終了", also: ["きょうせいしゅうりょう"], run: act },
    ],
    { onClose },
  );
  await compose("しゅう");
  for (const key of ["Enter", "Escape", "ArrowDown"])
    expect(press({ key, isComposing: true })).toBe(true);
  finish();
  // As WebKit tells of the key that ended it.
  expect(press({ key: "Enter", keyCode: 229 })).toBe(true);
  expect(chosenAction()).toBe("終了 ↵");
  expect(act).not.toHaveBeenCalled();
  expect(onClose).not.toHaveBeenCalled();

  press({ key: "Enter" });
  expect(act).toHaveBeenCalledTimes(1);
});

test("two actions of the same name are two", async () => {
  const second = vi.fn();
  show([
    { name: "コピー", run },
    { name: "コピー", run: second },
    { name: "開く", run },
  ]);
  await typeInActions("コピー");
  expect(new Set(menuRows().map(({ id }) => id)).size).toBe(2);
  press({ key: "ArrowDown" });
  press({ key: "Enter" });
  expect(second).toHaveBeenCalledTimes(1);
  await typeInActions("");
  expect(menuItems()).toEqual(["コピー ↵", "コピー", "開く"]);
});

test("tells each time there are others in sight, and not as another is selected", async () => {
  const onResize = vi.fn();
  show(
    [
      { name: "開く", run },
      { ...HOTKEY, also: ["Set Hotkey", "く"] },
    ],
    { onResize },
  );
  onResize.mockClear();
  press({ key: "ArrowDown" });
  expect(onResize).not.toHaveBeenCalled();
  await typeInActions("hot");
  expect(onResize).toHaveBeenCalledTimes(1);
  await typeInActions("hotk");
  expect(onResize).toHaveBeenCalledTimes(1);
  await typeInActions("zzz");
  expect(onResize).toHaveBeenCalledTimes(2);
  await typeInActions("");
  expect(onResize).toHaveBeenCalledTimes(3);
  // Both have it, and the line between them goes.
  await typeInActions("く");
  await typeInActions("");
  expect(onResize).toHaveBeenCalledTimes(5);
});

test("its place is as high as all of them, also when text was typed before they were known", async () => {
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (
    this: HTMLElement,
  ) {
    return 51 + 32 * this.querySelectorAll(".action").length;
  });
  const both = [{ name: "開く", run }, HOTKEY];
  const shown = (pending: boolean) => (
    <ActionsPlace pending={pending}>
      <Actions actions={pending ? [] : both} pending={pending} onClose={run} />
    </ActionsPlace>
  );
  const { rerender } = render(shown(true));
  const input = actionsInput();
  expect(document.activeElement).toBe(input);
  await typeInActions("hot");
  expect(menuItems()).toEqual([]);

  await act(async () => rerender(shown(false)));
  expect(actionsInput()).toBe(input);
  expect(menuItems()).toEqual(["ホットキーを設定… ↵"]);
  const place = () => document.querySelector<HTMLElement>(".actions-place")!.style.minHeight;
  expect(place()).toBe("115px");
  await typeInActions("");
  expect(menuItems()).toHaveLength(2);
  expect(place()).toBe("115px");
});

test("scrolls to the selected one, clear of the end that fades out, when there are more than fit", async () => {
  // jsdom lays nothing out: 32 for each, and 6 around them, of which 204 show.
  const place = (name: string, value: (of: HTMLElement) => number) =>
    vi.spyOn(HTMLElement.prototype, name as "offsetTop", "get").mockImplementation(function (
      this: HTMLElement,
    ) {
      return value(this);
    });
  place("offsetHeight", () => 32);
  place("offsetTop", (of) => 6 + 32 * [...(of.parentElement?.children ?? [])].indexOf(of));
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(204);
  vi.spyOn(Element.prototype, "scrollHeight", "get").mockReturnValue(300);
  show(Array.from({ length: 9 }, (_, index) => ({ name: `${index}`, run })));
  const list = screen.getByRole("listbox");
  expect(list.dataset.more).toBe("");
  const scrolled = [list.scrollTop];
  for (const key of ["ArrowDown", "ArrowUp"].flatMap((key) => Array<string>(8).fill(key))) {
    press({ key });
    scrolled.push(list.scrollTop);
  }
  // A page scrolls no further than to its end, at 96.
  expect(scrolled.slice(0, 9)).toEqual([0, 0, 0, 0, 0, 26, 58, 90, 122]);
  expect(scrolled[16]).toBe(0);

  list.scrollTop = 96;
  fireEvent.scroll(list);
  expect(list.dataset.more).toBeUndefined();
  await typeInActions("0");
  expect(list.scrollTop).toBe(0);
});

test("its sign for Enter is seen, and said in words", () => {
  show([{ name: "開く", run }]);
  expect(menuRows().map(seen)).toEqual(["開く ↵"]);
  expect(menuRows().map(heard)).toEqual(["開く リターン"]);
});
