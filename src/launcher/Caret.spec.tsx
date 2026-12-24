import { beforeEach, expect, test } from "vitest";

import {
  caretLine,
  cover,
  searchInput,
  show,
  standInForRust,
  start,
  type,
  uncover,
} from "./testing";

beforeEach(standInForRust);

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
