import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import { type Action, Actions } from "./Actions";
import { OPEN_ACTIONS } from "./keys";

// What the list of actions shows and does by itself. What each screen lists in it is in the specs
// of the screens.

const run = () => {};

function show(actions: Action[], question?: string) {
  render(<Actions actions={actions} question={question} onBack={run} onClose={run} />);
}

function press(init: KeyboardEventInit): boolean {
  return fireEvent.keyDown(document.activeElement!, init);
}

// The names of the actions that are drawn in a way.
function drawn(as: string): (string | null | undefined)[] {
  return Array.from(document.querySelectorAll(`.action[data-${as}]`)).map(
    (action) => action.querySelector(".action-name")?.textContent,
  );
}

test("draws the action that is selected apart from the others", () => {
  show([
    { name: "開く", run },
    { name: "終了", run },
  ]);
  expect(drawn("selected")).toEqual(["開く"]);

  press({ key: "ArrowDown" });
  expect(drawn("selected")).toEqual(["終了"]);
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

test("draws a line above an action that is apart, but not above the first", () => {
  show([
    { name: "ホットキーを設定…", apart: true, run },
    { name: "終了", run },
    { name: "アンインストール…", apart: true, run },
  ]);

  expect(drawn("apart")).toEqual(["アンインストール…"]);
});

test("shows a question above the actions only when it asks one", () => {
  show([{ name: "開く", run }]);
  expect(document.querySelector(".actions-question")).toBeNull();

  show([{ name: "すべて削除", run }], "すべて削除しますか？");
  expect(document.querySelector(".actions-question")?.textContent).toBe("すべて削除しますか？");
});

test("keeps the keys it does something with, and leaves the others to the page", () => {
  const act = vi.fn();
  show([
    { name: "開く", run: act },
    { name: "削除", shortcut: { ...OPEN_ACTIONS, key: "x" }, run: act },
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
  expect(press({ key: "c", metaKey: true })).toBe(true);
  expect(screen.getAllByRole("menuitem")).toHaveLength(2);
});

test("scrolls to the selected one, no further than shows it, when there are more than fit", () => {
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
  show(Array.from({ length: 9 }, (_, index) => ({ name: `${index}`, run })));
  const menu = screen.getByRole("menu");
  const scrolled = [menu.scrollTop];
  for (const key of ["ArrowDown", "ArrowUp"].flatMap((key) => Array<string>(8).fill(key))) {
    press({ key });
    scrolled.push(menu.scrollTop);
  }

  expect(scrolled.slice(0, 9)).toEqual([0, 0, 0, 0, 0, 0, 32, 64, 96]);
  expect(scrolled.slice(9)).toEqual([96, 96, 96, 96, 96, 64, 32, 0]);
});
