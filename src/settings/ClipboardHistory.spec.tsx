import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import type { Period, Values } from "../shared/page/backend";
import { firstHotkeys } from "../shared/page/testing";
import Settings from "./Settings";

import "./style.css";

type Asked = { period: Period; mayDelete: boolean };

// What Rust has, and what it was asked for.
let kept: Values;
let asked: Asked[];
// How it answers: with how many clips would go. A test can hand back a promise to
// decide when the answer arrives.
let keepFor: (asked: Asked) => number | Promise<number>;
let read: () => Values | Promise<Values>;

beforeEach(() => {
  kept = {
    hotkeys: firstHotkeys,
    launchAtLogin: false,
    aiFeatures: false,
    keepClipsFor: "month",
    emojiTone: "none",
  };
  asked = [];
  keepFor = () => 0;
  read = () => kept;
  mockIPC(
    async (command, args) => {
      if (command === "read_settings") return read();
      if (command === "keep_clips_for") {
        const wanted = args as Asked;
        asked.push(wanted);
        const count = await keepFor(wanted);
        if (count === 0) kept = { ...kept, keepClipsFor: wanted.period };
        return count;
      }
    },
    { shouldMockEvents: true },
  );
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function start() {
  render(<Settings />);
  await settle();
  fireEvent.click(screen.getByRole("button", { name: "クリップボード履歴" }));
}

function period(): HTMLSelectElement {
  return screen.getByRole("combobox", { name: "保存期間" });
}

function shown(): string {
  return period().selectedOptions[0].textContent;
}

async function choose(name: string) {
  const option = screen.getByRole<HTMLOptionElement>("option", { name });
  fireEvent.change(period(), { target: { value: option.value } });
  await settle();
}

// The question, or null while there is none.
function question(): HTMLElement | null {
  return screen.queryByRole("alertdialog");
}

function button(name: string): HTMLElement {
  return screen.getByRole("button", { name });
}

async function press(name: string) {
  fireEvent.click(button(name));
  await settle();
}

// A promise and what settles it.
function later<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((yes) => {
    resolve = yes;
  });
  return { promise, resolve };
}

test("shows how long the history is kept, and offers the others", async () => {
  await start();
  expect(shown()).toBe("1か月");
  expect([...period().options].map((option) => option.textContent)).toEqual([
    "1日",
    "1週間",
    "1か月",
    "3か月",
  ]);
  const description = document.getElementById(period().getAttribute("aria-describedby")!)!;
  expect(description.textContent).toBe("期間を過ぎた履歴は自動で削除されます");
});

test("no period can be chosen when the settings cannot be read", async () => {
  read = () => Promise.reject(new Error("no"));
  await start();
  expect(period().disabled).toBe(true);
});

test("a period that deletes nothing is chosen without a question", async () => {
  await start();
  await choose("3か月");
  expect(question()).toBeNull();
  expect(shown()).toBe("3か月");
  expect(asked).toEqual([{ period: "threeMonths", mayDelete: false }]);
});

test("says what would be deleted before it is, and deletes it once the user wants it", async () => {
  keepFor = ({ mayDelete }) => (mayDelete ? 0 : 128);
  await start();
  await choose("1日");

  const id = question()!.getAttribute("aria-labelledby")!;
  expect(document.getElementById(id)!.textContent).toBe("1日以上前の履歴が 128 件あります");
  const description = question()!.getAttribute("aria-describedby")!;
  expect(document.getElementById(description)!.textContent).toBe(
    "これらを削除して、保存期間を1日に変更しますか？",
  );
  expect(shown()).toBe("1か月");

  await press("削除して変更");
  expect(question()).toBeNull();
  expect(shown()).toBe("1日");
  expect(asked).toEqual([
    { period: "day", mayDelete: false },
    { period: "day", mayDelete: true },
  ]);
});

test.each([
  ["キャンセル", () => press("キャンセル")],
  ["Esc", async () => void fireEvent.keyDown(document.activeElement!, { key: "Escape" })],
])("%s leaves everything as it was", async (_, close) => {
  keepFor = () => 1;
  await start();
  await choose("1週間");
  await close();
  expect(question()).toBeNull();
  expect(shown()).toBe("1か月");
  expect(asked).toHaveLength(1);
});

test("the keyboard is on no button at first, stays in the question, and goes back to the period", async () => {
  keepFor = () => 1;
  await start();
  period().focus();
  await choose("1日");
  expect(document.activeElement).toBe(question());

  const tab = (shiftKey = false) =>
    fireEvent.keyDown(document.activeElement!, { key: "Tab", shiftKey });
  tab();
  expect(document.activeElement).toBe(button("キャンセル"));
  tab();
  expect(document.activeElement).toBe(button("削除して変更"));
  tab();
  expect(document.activeElement).toBe(button("キャンセル"));
  tab(true);
  expect(document.activeElement).toBe(button("削除して変更"));

  await press("キャンセル");
  expect(document.activeElement).toBe(period());
});

test("the ring of the keyboard is around the period, but not once it is clicked", async () => {
  await start();
  const ring = () => {
    period().focus();
    return getComputedStyle(period()).outlineWidth;
  };
  fireEvent.keyDown(period(), { key: "Tab" });
  expect(ring()).toBe("3px");
  fireEvent.pointerDown(period());
  expect(ring()).not.toBe("3px");
});

test("a press beside the question leaves it, and the keyboard where it is", async () => {
  keepFor = () => 1;
  await start();
  await choose("1日");
  // It goes on to take the keyboard away unless the page keeps it from that.
  expect(fireEvent.mouseDown(question()!.parentElement!)).toBe(false);
  expect(question()).not.toBeNull();

  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(question()).toBeNull();
});

test("goes back to what the period is when it cannot be changed", async () => {
  await start();
  keepFor = () => Promise.reject(new Error("no"));
  await choose("3か月");
  expect(shown()).toBe("1か月");

  keepFor = ({ mayDelete }) => (mayDelete ? Promise.reject(new Error("no")) : 1);
  await choose("1日");
  await press("削除して変更");
  expect(question()).toBeNull();
  expect(shown()).toBe("1か月");
});

test("chosen again before Rust answered, the last one is kept", async () => {
  await start();
  const answer = later<number>();
  keepFor = () => answer.promise;
  await choose("3か月");
  await choose("1日");
  await choose("1週間");
  expect(shown()).toBe("1週間");

  keepFor = () => 0;
  answer.resolve(0);
  await settle();
  expect(shown()).toBe("1週間");
  expect(kept.keepClipsFor).toBe("week");
  expect(asked.map(({ period }) => period)).toEqual(["threeMonths", "week"]);
});

test("the settings read again while Rust deletes do not bring the old period back", async () => {
  await start();
  const answer = later<number>();
  keepFor = () => answer.promise;
  await choose("1日");
  fireEvent.focus(window);
  await settle();
  expect(shown()).toBe("1日");

  answer.resolve(0);
  await settle();
  expect(shown()).toBe("1日");
});

test("what was read of the settings before the change does not bring the old period back", async () => {
  await start();
  const before = kept;
  const answer = later<Values>();
  read = () => answer.promise;
  fireEvent.focus(window);
  read = () => kept;
  await choose("3か月");

  answer.resolve(before);
  await settle();
  expect(shown()).toBe("3か月");
});
