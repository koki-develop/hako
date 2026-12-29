import { expect, test } from "vitest";

import type { InUse } from "../page/backend";
import { usedBy } from "./actions";

function said(by: Pick<InUse, "by" | "app">): string {
  return usedBy({ hotkey: "⌥ S", replaceable: true, ...by }).join("");
}

test("an action is said by its name", () => {
  expect(said({ by: "launcher", app: null })).toBe("⌥ S はランチャーで使用中");
});

test.each([
  ["Slack", "⌥ S は Slack で使用中"],
  ["メモ", "⌥ S はメモで使用中"],
  ["LINE ミュージック", "⌥ S は LINE ミュージックで使用中"],
  ["計算機 2", "⌥ S は計算機 2 で使用中"],
])("an app is said by its name, set apart from Japanese only in other letters: %s", (app, text) => {
  expect(said({ by: `app:/Applications/${app}.app`, app })).toBe(text);
});
