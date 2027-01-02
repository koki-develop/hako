import type { Channel } from "@tauri-apps/api/core";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { seen } from "../shared/page/testing";
import type { Sight } from "./backend";
import { Translation } from "./Translation";

const NOTHING: Sight = {
  target: "english",
  shown: null,
  translating: null,
  heldUp: null,
  trouble: null,
};
const TEXT = "明日は延期します。";

let calls: { command: string; args: Record<string, unknown> }[];
let begin: { text: string; sight: Sight };
let target: Sight["target"];
let copies: boolean;
let tell: (told: unknown) => void;

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
  calls = [];
  begin = { text: "", sight: NOTHING };
  target = "english";
  copies = true;
  mockIPC((command, args) => {
    calls.push({ command, args: args as Record<string, unknown> });
    if (command === "follow_translation") {
      tell = (args as { told: Channel<unknown> }).told.onmessage;
      return begin;
    }
    if (command === "write_to_translate") return target;
    if (command === "copy_translation") return copies;
    return undefined;
  });
});

async function settle() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

async function show(text = "", sight: Partial<Sight> = {}) {
  begin = { text, sight: { ...NOTHING, ...sight } };
  render(<Translation />);
  await settle();
}

async function see(sight: Partial<Sight>) {
  await act(async () => tell({ type: "sight", value: { ...NOTHING, ...sight } }));
}

const whole = (of: string, text: string): Sight["shown"] => ({
  of,
  into: "english",
  text,
  isWhole: true,
  pays: null,
});
const box = () => screen.getByRole<HTMLTextAreaElement>("textbox", { name: "翻訳する文" });
const result = () => screen.getByRole("region", { name: "訳文" });
const button = () => screen.getByRole("button", { name: /^翻訳 / });
const asked = (command: string) => calls.filter((call) => call.command === command).length;
const press = (key: string, more = {}) => fireEvent.keyDown(box(), { key, ...more });

test("opens with what was written before, all of it selected", async () => {
  await show(TEXT, { shown: whole(TEXT, "It is late.") });
  expect(document.activeElement).toBe(box());
  expect([box().selectionStart, box().selectionEnd]).toEqual([0, TEXT.length]);
  expect(seen(result())).toBe("It is late.");
  expect(asked("window_ready")).toBe(1);
});

test("translates on ⌘Return, and not on Return or while Japanese is composed", async () => {
  await show();
  press("Enter", { metaKey: true });
  expect(asked("translate_text")).toBe(0);
  fireEvent.change(box(), { target: { value: TEXT } });
  await settle();
  press("Enter");
  press("Enter", { metaKey: true, isComposing: true });
  expect(asked("translate_text")).toBe(0);
  press("Enter", { metaKey: true });
  expect(asked("translate_text")).toBe(1);
});

test("the button is faint when a press would change nothing", async () => {
  const isFaint = () => button().getAttribute("aria-disabled") === "true";
  await show();
  expect(isFaint()).toBe(true);
  fireEvent.change(box(), { target: { value: TEXT } });
  await settle();
  expect(isFaint()).toBe(false);
  await see({ translating: TEXT });
  expect(isFaint()).toBe(true);
  await see({ shown: whole(TEXT, "It is late.") });
  expect(isFaint()).toBe(true);
  fireEvent.click(button());
  expect(asked("translate_text")).toBe(0);
  fireEvent.change(box(), { target: { value: `${TEXT}!` } });
  await settle();
  expect(isFaint()).toBe(false);
  await see({ trouble: { says: "翻訳に失敗しました。", goesOn: null } });
  expect(isFaint()).toBe(false);
});

test("shows the translation as it comes, and says it once all of it is there", async () => {
  await show(TEXT, { translating: TEXT });
  const shown = { ...whole(TEXT, "It is")!, isWhole: false };
  await see({ translating: TEXT, shown });
  await act(async () => tell({ type: "more", value: " late." }));
  expect(seen(result())).toBe("It is late.");
  expect(screen.queryByRole("button", { name: "訳文をコピー" })).toBeNull();
  const said = () => screen.getAllByRole("status").map((status) => status.textContent);
  expect(said()).not.toContain("It is late.");
  await see({ shown: whole(TEXT, "It is late.") });
  expect(said()).toContain("It is late.");
  expect(screen.getAllByText("It is late.").map(({ lang }) => lang)).toEqual(["en", "en"]);
});

test("a translation of what was there before is quiet", async () => {
  await show(TEXT, { shown: whole(TEXT, "It is late.") });
  expect(result().dataset.old).toBe("false");
  fireEvent.change(box(), { target: { value: "別の文" } });
  await settle();
  expect(result().dataset.old).toBe("true");
  expect(seen(result())).toBe("It is late.");
});

test("says what goes on only after a while, and how far a download is at once", async () => {
  vi.useFakeTimers();
  try {
    await show(TEXT, { translating: TEXT });
    expect(seen(result())).toBe("");
    act(() => vi.advanceTimersByTime(3000));
    expect(seen(result())).toBe("翻訳中");
    const says = "Claude Code をダウンロードしています";
    await see({ translating: TEXT, heldUp: { says, soFar: "98 / 330 MB" } });
    expect(seen(result())).toBe(`${says}98 / 330 MB`);
  } finally {
    vi.useRealTimers();
  }
});

test("has a button only by what the user can do something about", async () => {
  await show(TEXT, { trouble: { says: "翻訳に失敗しました。", goesOn: null } });
  expect(within(result()).queryByRole("button")).toBeNull();
  await see({ trouble: { says: "Claude へのサインインが必要です。", goesOn: "サインイン" } });
  expect(screen.getByRole("alert").textContent).toContain("Claude へのサインインが必要です。");
  fireEvent.click(screen.getByRole("button", { name: "サインイン" }));
  expect(asked("go_on_translating")).toBe(1);
});

test("the language goes by the text, and by what is chosen", async () => {
  await show();
  const language = () => screen.getByRole("button", { name: /^翻訳先/ });
  expect(seen(language())).toBe("英語");
  target = "japanese";
  fireEvent.change(box(), { target: { value: "See you." } });
  await settle();
  expect(seen(language())).toBe("日本語");
  fireEvent.click(language());
  const menu = screen.getByRole("menu", { name: "翻訳先" });
  const names = within(menu).getAllByRole("menuitemradio");
  expect(names.map(seen)).toEqual([
    "日本語",
    "英語",
    "韓国語",
    "中国語（簡体字）",
    "中国語（繁体字）",
    "スペイン語",
    "フランス語",
    "ドイツ語",
  ]);
  expect(names[0].getAttribute("aria-checked")).toBe("true");
  fireEvent.click(names[2]);
  expect(calls[calls.length - 1]).toEqual({
    command: "translate_into",
    args: { language: "korean" },
  });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(box());
});

test("Escape closes the menu first, then stops, and does nothing else", async () => {
  await show(TEXT, { translating: TEXT });
  fireEvent.click(screen.getByRole("button", { name: /^翻訳先/ }));
  fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
  expect(asked("stop_translating")).toBe(0);
  press("Escape");
  expect(asked("stop_translating")).toBe(1);
  await see({});
  press("Escape");
  expect(asked("stop_translating")).toBe(1);
});

test("⇧⌘C copies the translation, and the button says so", async () => {
  await show(TEXT, { shown: whole(TEXT, "It is late.") });
  press("c", { metaKey: true });
  expect(asked("copy_translation")).toBe(0);
  press("C", { metaKey: true, shiftKey: true });
  await settle();
  expect(asked("copy_translation")).toBe(1);
  expect(screen.getByRole("button", { name: "訳文をコピー" }).dataset.copied).toBe("true");
});

test("says under the translation that it was for extra money", async () => {
  const pays = "プランの上限に達しました。追加料金で続けています。";
  await show(TEXT, { shown: { ...whole(TEXT, "It is late.")!, pays } });
  expect(seen(result())).toBe(`It is late.${pays}`);
});
