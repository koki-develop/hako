import { emit } from "@tauri-apps/api/event";
import { act } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import {
  hide,
  list,
  menu,
  pointedAt,
  pressCommandK,
  searchInput,
  show,
  standInForRust,
  start,
  type,
} from "./testing";

import style from "./style.css?raw";

beforeEach(standInForRust);

async function cover() {
  await act(async () => {
    await emit("launcher-covered");
  });
}

test("closes what can be done with an item as the history covers the launcher", async () => {
  await start();
  await show();
  await pressCommandK();
  expect(menu()).not.toBeNull();

  await cover();

  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(searchInput());
});

async function uncover() {
  await act(async () => {
    await emit("launcher-uncovered");
  });
}

const isCovered = () => document.querySelector(".launcher")?.hasAttribute("data-covered");

test("is fainter under the history, where nothing in its list is pressed or read", async () => {
  await start();
  await show();
  expect(pointedAt()).toBe("Numbers");

  await cover();

  expect(isCovered()).toBe(true);
  expect(list().getAttribute("aria-hidden")).toBe("true");
  expect(searchInput().hasAttribute("aria-activedescendant")).toBe(false);
  // What is typed stays as dark as it was.
  expect(style).toMatch(
    /\.launcher\[data-covered\] > :not\(\.search\) \{[^}]*\sopacity: 0\.5;[^}]*\spointer-events: none;/,
  );
  expect(style).toMatch(
    /\.launcher\[data-covered\] \.hit\[aria-selected="true"\] \{[^}]*\sbackground: none;/,
  );

  await uncover();

  expect(isCovered()).toBe(false);
  expect(pointedAt()).toBe("Numbers");
});

const caretLine = () => document.querySelector<HTMLElement>(".caret-line");

test("draws the cursor of the input itself under the history, where it was", async () => {
  await start();
  await show();
  await type("npm zod");
  searchInput().setSelectionRange(4, 4);

  await cover();

  const [before, cursor, after] = Array.from(caretLine()?.children ?? []);
  expect(caretLine()?.hidden).toBe(false);
  expect(before.textContent).toBe("npm ");
  expect(cursor.tagName).toBe("I");
  expect(after.textContent).toBe("zod");
  expect(caretLine()?.getAttribute("aria-hidden")).toBe("true");

  await uncover();

  expect(caretLine()).toBeNull();
});

test("draws the cursor after what an input method finished as the history covered it", async () => {
  await start();
  await show();
  await type("にほ");
  await cover();

  await type("日本");

  const [before] = Array.from(caretLine()?.children ?? []);
  expect(before.textContent).toBe("日本");
});

test("draws no cursor of its own while text is selected in the input", async () => {
  await start();
  await show();
  await type("npm zod");
  searchInput().setSelectionRange(0, 3);

  await cover();

  expect(caretLine()?.hidden).toBe(true);
});

test("is as it always is when it shows again after it hid under the history", async () => {
  await start();
  await show();
  await cover();

  await hide();
  await show();

  expect(isCovered()).toBe(false);
  expect(caretLine()).toBeNull();
  expect(pointedAt()).toBe("Numbers");
});
