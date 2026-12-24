import { act, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

import {
  callsOf,
  everyApp,
  everyName,
  hide,
  Hit,
  listed,
  notes,
  rust,
  searchInput,
  show,
  standInForRust,
  start,
  told,
  type,
} from "./testing";

beforeEach(standInForRust);

test("says so when nothing is found, until something is", async () => {
  rust.answer = (query) => (query === "zzz" ? [] : everyApp);
  await start();
  await show();
  expect(told()).toBe("");

  await type("zz");
  expect(told()).toBe("");

  await type("zzz");
  expect(told()).toBe("見つかりません");

  await type("zz");
  expect(told()).toBe("");
  expect(listed()).toEqual(everyName);
});

test("does not say that nothing is found when nothing is typed", async () => {
  rust.answer = () => [];
  await start();
  await show();

  expect(told()).toBe("");
});

test("says that nothing is found only once the input method is done composing", async () => {
  rust.answer = (query) => (query === "めm" || query === "メモリ" ? [] : [notes]);
  await start();
  await show();

  fireEvent.compositionStart(searchInput());
  await type("め");
  await type("めm");
  expect(told()).toBe("");
  expect(listed()).toEqual([]);

  await type("メモリ");
  expect(told()).toBe("");

  await act(async () => void fireEvent.compositionEnd(searchInput()));
  expect(told()).toBe("見つかりません");
});

// Escape clears what is composed, and the composition ends before the list for the text left
// has come.
test.each(["", "メモ"])(
  "does not say that nothing is found once composing is given up, back to %o",
  async (left) => {
    let give: (hits: Hit[]) => void = () => {};
    rust.answer = (query) => (query.endsWith("ぬ") ? [] : [notes]);
    await start();
    await show();
    await type(left);
    fireEvent.compositionStart(searchInput());
    await type(`${left}ぬ`);
    const sizes = callsOf("resize_launcher").length;

    rust.answer = () => new Promise((resolve) => (give = resolve));
    await type(left);
    await act(async () => void fireEvent.compositionEnd(searchInput()));
    expect(told()).toBe("");
    expect(callsOf("resize_launcher")).toHaveLength(sizes);

    await act(async () => give([notes]));
    expect(told()).toBe("");
    expect(listed()).toEqual(["メモ"]);
  },
);

// What Rust was asked to have macOS announce.
function announced(): unknown[] {
  return callsOf("announce").map(({ args }) => args.text);
}

async function pass(milliseconds: number) {
  await act(() => vi.advanceTimersByTimeAsync(milliseconds));
}

// VoiceOver says what was typed for a second after it.
describe("has macOS announce that nothing is found", () => {
  beforeEach(async () => {
    rust.answer = (query) => (/z|めm/.test(query) ? [] : [notes]);
    await start();
    await show();
    vi.useFakeTimers();
  });
  afterEach(() => void vi.useRealTimers());

  test("once, a moment after the last letter", async () => {
    await type("z");
    await pass(1000);
    await type("zz");
    await pass(1399);
    expect(announced()).toEqual([]);

    await pass(1);
    expect(announced()).toEqual(["見つかりません"]);
    await pass(10_000);
    expect(announced()).toHaveLength(1);

    await type("zzz");
    await pass(1400);
    expect(announced()).toHaveLength(2);
  });

  test.each([
    ["something is found", () => type("m")],
    ["the input is emptied", () => type("")],
    ["the launcher is hidden", () => hide()],
  ])("but not when %s meanwhile", async (_what, change) => {
    await type("z");
    await pass(1399);
    await change();
    await pass(10_000);
    expect(announced()).toEqual([]);
  });

  test("but not while the search for the next letter runs", async () => {
    await type("z");
    await pass(1399);
    rust.answer = () => new Promise(() => {});
    await type("");
    await pass(1399);
    expect(announced()).toEqual([]);
  });

  test("but not of what is being composed, until it is done", async () => {
    fireEvent.compositionStart(searchInput());
    await type("めm");
    await pass(10_000);
    expect(announced()).toEqual([]);

    await act(async () => void fireEvent.compositionEnd(searchInput()));
    await pass(1400);
    expect(announced()).toEqual(["見つかりません"]);
  });
});

test("keeps the window as it is when the next composition starts as one ends", async () => {
  rust.answer = (query) => (query === "" ? everyApp : []);
  await start();
  await show();
  fireEvent.compositionStart(searchInput());
  await type("メモリ");
  const sizes = callsOf("resize_launcher").length;

  fireEvent.compositionEnd(searchInput());
  fireEvent.compositionStart(searchInput());
  await type("メモリの");
  expect(told()).toBe("");
  expect(callsOf("resize_launcher")).toHaveLength(sizes);
});

test("tells assistive technology nothing of text that comes while the launcher is hidden", async () => {
  rust.answer = (query) => (query === "" ? everyApp : []);
  await start();
  await type("zzz");
  expect(told()).toBe("");
});

test("says nothing of the text the launcher was hidden with, even while it was composed", async () => {
  rust.answer = (query) => (query === "" ? everyApp : []);
  await start();
  await show();
  fireEvent.compositionStart(searchInput());
  await type("zzz");

  await hide();
  await show();
  expect(told()).toBe("");
  expect(listed()).toEqual(everyName);

  await type("zzz");
  expect(told()).toBe("見つかりません");
});

test("fits the window to the line that says nothing is found, as it comes and goes", async () => {
  rust.answer = (query) => (query === "" ? everyApp : []);
  await start();
  await show();
  fireEvent.compositionStart(searchInput());
  await type("zzz");
  await act(async () => void fireEvent.compositionEnd(searchInput()));
  await type("");

  expect(callsOf("resize_launcher").map((call) => call.args.height)).toEqual([220, 60, 100, 220]);
});
