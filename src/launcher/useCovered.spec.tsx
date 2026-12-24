import { beforeEach, expect, test } from "vitest";

import {
  caretLine,
  cover,
  hide,
  list,
  menu,
  pointedAt,
  pressCommandK,
  searchInput,
  show,
  standInForRust,
  start,
  uncover,
} from "./testing";

import style from "./style.css?raw";

beforeEach(standInForRust);

test("closes what can be done with an item as the history covers the launcher", async () => {
  await start();
  await show();
  await pressCommandK();
  expect(menu()).not.toBeNull();

  await cover();

  expect(menu()).toBeNull();
  expect(document.activeElement).toBe(searchInput());
});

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
