import type { Channel } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { seen } from "../../shared/page/testing";
import type { Sight } from "../backend";
import type { Offer } from "./backend";
import { Card } from "./Card";

const TEXT = "See you tomorrow, then. It is going to be late for all of us.";
const ON_ITS_WAY: Sight = {
  target: "japanese",
  shown: null,
  translating: TEXT,
  heldUp: null,
  trouble: null,
};
const shown = (text: string, isWhole: boolean): Sight["shown"] => ({
  of: TEXT,
  into: "japanese",
  text,
  isWhole,
  pays: null,
});

let calls: { command: string; args: Record<string, unknown> }[];
let tell: (told: unknown) => void;
let offer: (offer: Offer) => void;
const watched = new Set<Element>();

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe(el: Element) {
        watched.add(el);
      }
      disconnect() {}
    },
  );
  // Nothing is laid out here.
  vi.spyOn(HTMLElement.prototype, "offsetParent", "get").mockImplementation(function (
    this: HTMLElement,
  ) {
    return this.parentElement;
  });
  calls = [];
});

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function show(sight: Partial<Sight> = {}, offered: Offer = "nothing") {
  mockIPC(
    (command, args) => {
      calls.push({ command, args: args as Record<string, unknown> });
      if (command === "follow_translation") {
        tell = (args as { told: Channel<unknown> }).told.onmessage;
        return { text: TEXT, sight: { ...ON_ITS_WAY, ...sight } };
      }
      if (command === "follow_offer") {
        offer = (args as { told: Channel<Offer> }).told.onmessage;
        return offered;
      }
      if (command === "translation_card_sized") return true;
      if (command === "copy_translation") return true;
      return undefined;
    },
    { shouldMockEvents: true },
  );
  render(<Card />);
  await settle();
}

const asked = (command: string) => calls.filter((call) => call.command === command).length;
const copy = () => screen.getByRole("button", { name: "訳文をコピー" });

test("shows lines in the place of the translation until its first words are there", async () => {
  await show();
  expect(screen.getByRole("status", { name: "翻訳中" })).toBeTruthy();
  expect(asked("translation_card_sized")).toBe(1);
  await act(async () =>
    tell({
      type: "sight",
      value: { ...ON_ITS_WAY, shown: shown("では、", false) },
    }),
  );
  expect(screen.queryByRole("status", { name: "翻訳中" })).toBeNull();
  await act(async () => tell({ type: "more", value: "また明日。" }));
  expect(seen(screen.getByRole("region", { name: "訳文" }))).toBe("では、また明日。");
});

test("copies the translation once all of it is there", async () => {
  await show({ shown: shown("では、", false) });
  expect(copy().getAttribute("aria-disabled")).toBe("true");
  fireEvent.click(copy());
  expect(asked("copy_translation")).toBe(0);
  await act(async () =>
    tell({
      type: "sight",
      value: { ...ON_ITS_WAY, translating: null, shown: shown("では、また明日。", true) },
    }),
  );
  fireEvent.click(copy());
  expect(asked("copy_translation")).toBe(1);
});

test("puts the translation in the place of the text once all of it is there", async () => {
  await show();
  const replace = () => screen.queryByRole("button", { name: /^置き換える/ });
  expect(replace()).toBeNull();
  await act(async () => offer("replace"));
  expect(replace()?.getAttribute("aria-disabled")).toBe("true");
  const whole = { ...ON_ITS_WAY, translating: null, shown: shown("では、また明日。", true) };
  await act(async () => tell({ type: "sight", value: whole }));
  expect(replace()?.getAttribute("aria-disabled")).toBe("false");
  expect(seen(replace()!)).toBe("置き換える ↵");
  fireEvent.click(replace()!);
  fireEvent.keyDown(screen.getByRole("region", { name: "訳文" }), { key: "Enter" });
  expect(asked("replace_with_translation")).toBe(2);
  // The button itself is pressed with it.
  fireEvent.keyDown(copy(), { key: "Enter" });
  expect(asked("replace_with_translation")).toBe(2);
});

test("has only a button to take it back left once it is replaced", async () => {
  await show({ translating: null, shown: shown("では、また明日。", true) }, "replace");
  await act(async () => offer("undo"));
  expect(screen.queryByRole("region", { name: "訳文" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: /^取り消す/ }));
  expect(asked("take_back_translation")).toBe(1);
});

test("keeps the translation when it did not get in the place of the text", async () => {
  await show({ translating: null, shown: shown("では、また明日。", true) }, "replace");
  await act(async () => offer("failed"));
  expect(screen.getByText("置き換えに失敗しました。")).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^置き換える/ })).toBeNull();
  fireEvent.click(copy());
  expect(asked("copy_translation")).toBe(1);
});

test("says why there is no translation, with a button where that helps", async () => {
  await show({ translating: null, trouble: { says: "翻訳に失敗しました。", goesOn: "再試行" } });
  expect(screen.getByRole("alert").textContent).toBe("翻訳に失敗しました。");
  fireEvent.click(screen.getByRole("button", { name: "再試行" }));
  expect(asked("go_on_translating")).toBe(1);
});

test("its window goes on fitting the card once the user pressed the button", async () => {
  await show({ translating: null, trouble: { says: "翻訳に失敗しました。", goesOn: "再試行" } });
  expect(watched).toContain(screen.getByRole("alert").closest(".card"));
  await act(async () => tell({ type: "sight", value: ON_ITS_WAY }));
  expect(watched).toContain(screen.getByRole("region", { name: "訳文" }).closest(".card"));
});

test("has the keys go to it once some of the translation is selected", async () => {
  await show({ translating: null, shown: shown("では、また明日。", true) });
  fireEvent.mouseUp(screen.getByText("では、また明日。"));
  expect(asked("translation_card_takes_keyboard")).toBe(0);
  getSelection()!.selectAllChildren(screen.getByText("では、また明日。"));
  fireEvent.mouseUp(screen.getByText("では、また明日。"));
  expect(asked("translation_card_takes_keyboard")).toBe(1);
  getSelection()!.removeAllRanges();
});

test("says that its menu is open, also within the card", async () => {
  await show({ translating: null, shown: shown("では、また明日。", true) });
  const sizes = () => calls.filter(({ command }) => command === "translation_card_sized");
  const last = () => sizes().reverse()[0].args;
  expect(last()).toMatchObject({ size: { hasMenu: false } });
  fireEvent.click(screen.getByRole("button", { name: /^翻訳先/ }));
  await settle();
  expect(last()).toMatchObject({ size: { hasMenu: true } });
});

test("Escape closes the menu first, and then the card", async () => {
  await show({ translating: null, shown: shown("では、また明日。", true) });
  fireEvent.click(screen.getByRole("button", { name: /^翻訳先/ }));
  const menu = () => screen.queryByRole("menu");
  fireEvent.keyDown(menu()!.querySelector("[aria-checked=true]")!, { key: "Escape" });
  await settle();
  expect(menu()).toBeNull();
  expect(asked("close_translation_card")).toBe(0);
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(asked("close_translation_card")).toBe(1);
});

// The card shows beside an app that has the keyboard, and Hako takes Escape there.
test("closes its menu when Hako says so", async () => {
  await show({ translating: null, shown: shown("では、また明日。", true) });
  fireEvent.click(screen.getByRole("button", { name: /^翻訳先/ }));
  expect(screen.queryByRole("menu")).not.toBeNull();
  await act(async () => emit("translation-card-close-menu"));
  await settle();
  expect(screen.queryByRole("menu")).toBeNull();
});
