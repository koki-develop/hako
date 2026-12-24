import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { MarkPicker } from "./MarkPicker";

// In the order of the numbers that the Bots keep.
const NAMES = [
  "段ボール箱",
  "郵便ポスト",
  "宝箱",
  "鳥の巣箱",
  "壺",
  "テント",
  "プレゼント",
  "テレビ",
  "工具箱",
  "木箱",
  "鍋",
  "牛乳パック",
];

const onMark = vi.fn<(mark: number) => void>();
const onLeave = vi.fn<() => void>();

beforeEach(() => {
  cleanup();
  onMark.mockClear();
  onLeave.mockClear();
});

function show(mark = 1) {
  render(
    <>
      <MarkPicker mark={mark} onMark={onMark} onLeave={onLeave} />
      <input aria-label="名前" />
    </>,
  );
}

const button = () => screen.getByRole("button", { name: /^アイコン/ });
const menu = () => screen.queryByRole("menu", { name: "アイコン" });
const marks = () => screen.getAllByRole("menuitemradio");
const one = (name: string) => screen.getByRole("menuitemradio", { name });
const at = () => document.activeElement?.getAttribute("aria-label");
// A press of the pointer, and one with the keyboard.
function press() {
  fireEvent.mouseDown(button());
  fireEvent.click(button(), { detail: 1 });
}
function pressKey() {
  button().focus();
  fireEvent.click(button(), { detail: 0 });
}
const key = (key: string, more = {}) =>
  fireEvent.keyDown(document.activeElement!, { key, ...more });

test("says which mark is on, and shows all of them to choose from", () => {
  show();
  expect(button().getAttribute("aria-label")).toBe("アイコン 郵便ポスト");
  expect(button().getAttribute("aria-expanded")).toBe("false");
  expect(menu()).toBeNull();
  press();
  expect(button().getAttribute("aria-expanded")).toBe("true");
  expect(marks().map((mark) => mark.getAttribute("aria-label"))).toEqual(NAMES);
  const checked = screen.getAllByRole("menuitemradio", { checked: true });
  expect(checked).toEqual([one("郵便ポスト")]);
  expect(at()).toBe("郵便ポスト");
  // Each shows its own mark, and the button the one that is on.
  const drawn = marks().map((mark) => mark.querySelector(".bot-mark")!.innerHTML);
  expect(new Set(drawn).size).toBe(12);
  expect(button().querySelector(".bot-mark")!.innerHTML).toBe(drawn[1]);
});

test("has the mark of a number from before there were this many", () => {
  show(13);
  expect(button().getAttribute("aria-label")).toBe("アイコン 郵便ポスト");
  press();
  expect(one("郵便ポスト").getAttribute("aria-checked")).toBe("true");
});

test("chooses the one that is pressed, and gives the keyboard back", () => {
  show();
  const name = screen.getByRole("textbox", { name: "名前" });
  name.focus();
  press();
  fireEvent.click(one("壺"));
  expect(onMark.mock.calls).toEqual([[4]]);
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(name);
  expect(onLeave).not.toHaveBeenCalled();
});

test("goes through them with the arrow keys, six to a row", () => {
  show();
  pressKey();
  expect(one("郵便ポスト").hasAttribute("data-selected")).toBe(true);
  key("ArrowRight");
  expect(at()).toBe("宝箱");
  key("ArrowDown");
  expect(at()).toBe("工具箱");
  // There is no row below the last, and none above the first.
  key("ArrowDown");
  expect(at()).toBe("工具箱");
  key("ArrowLeft");
  key("ArrowLeft");
  expect(at()).toBe("プレゼント");
  // The row before goes on where this one begins.
  key("ArrowLeft");
  expect(at()).toBe("テント");
  key("ArrowUp");
  expect(at()).toBe("テント");
  key("ArrowRight");
  expect(at()).toBe("プレゼント");
  key("ArrowRight");
  key("ArrowUp");
  expect(at()).toBe("郵便ポスト");
  key("End");
  expect(at()).toBe("牛乳パック");
  key("ArrowRight");
  expect(at()).toBe("牛乳パック");
  key("Home");
  key("ArrowLeft");
  expect(at()).toBe("段ボール箱");
  // With another key held, it is a different shortcut.
  key("ArrowRight", { metaKey: true });
  expect(at()).toBe("段ボール箱");
  expect(onMark).not.toHaveBeenCalled();
});

test.each(["Enter", " "])("chooses the one the keyboard is on with %j", (chooses) => {
  show();
  pressKey();
  key("ArrowDown");
  key(chooses);
  expect(onMark.mock.calls).toEqual([[7]]);
  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(button());
});

test("starts from the one that is chosen with the first key, after a press of the pointer too", () => {
  show();
  press();
  expect(at()).toBe("郵便ポスト");
  key("ArrowRight");
  expect(at()).toBe("宝箱");
  // The pointer went over another and left.
  fireEvent.mouseMove(one("壺"));
  fireEvent.mouseLeave(menu()!);
  key("ArrowRight");
  expect(at()).toBe("宝箱");
});

test.each(["Escape", "Tab"])("closes with %s, and changes nothing", (closes) => {
  show();
  pressKey();
  key("ArrowRight");
  key(closes);
  expect(menu()).toBeNull();
  expect(onMark).not.toHaveBeenCalled();
  expect(button().getAttribute("aria-label")).toBe("アイコン 郵便ポスト");
});

test("closes with a press elsewhere or on the button, and changes nothing", () => {
  show();
  press();
  fireEvent.mouseDown(screen.getByRole("textbox", { name: "名前" }));
  expect(menu()).toBeNull();
  press();
  expect(menu()).toBeTruthy();
  press();
  expect(menu()).toBeNull();
  expect(onMark).not.toHaveBeenCalled();
});

test("gives the keyboard to where the user writes when nothing had it", () => {
  show();
  press();
  key("Escape");
  expect(onLeave).toHaveBeenCalledTimes(1);
});

test("gives the keyboard to where the user writes when what had it is gone", () => {
  show();
  const other = document.body.appendChild(document.createElement("button"));
  other.focus();
  press();
  other.remove();
  key("Escape");
  expect(onLeave).toHaveBeenCalledTimes(1);
});
