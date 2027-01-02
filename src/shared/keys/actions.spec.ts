import { expect, test } from "vitest";

import type { Action, InUse } from "../page/backend";
import { usedBy } from "./actions";

function said(by: Pick<InUse, "by" | "app">): string {
  return usedBy({ hotkey: "⌥ S", replaceable: true, ...by }).join("");
}

test("an action is said by its name", () => {
  expect(said({ by: "launcher", app: null })).toBe("⌥ S はランチャーで使用中");
});

test.each<[Action, string]>([
  ["bots", "⌥ S は Bots で使用中"],
  ["settings", "⌥ S は Hako の設定で使用中"],
  ["log", "⌥ S はログの書き出しで使用中"],
  ["restart", "⌥ S は Hako の再起動で使用中"],
  ["checkForUpdates", "⌥ S はアップデートの確認で使用中"],
])("what Hako does is said by a noun: %s", (by, text) => {
  expect(said({ by, app: null })).toBe(text);
});

test.each([
  ["Slack", "⌥ S は Slack で使用中"],
  ["メモ", "⌥ S はメモで使用中"],
  ["LINE ミュージック", "⌥ S は LINE ミュージックで使用中"],
  ["計算機 2", "⌥ S は計算機 2 で使用中"],
])("an app is said by its name, set apart from Japanese only in other letters: %s", (app, text) => {
  expect(said({ by: `app:/Applications/${app}.app`, app })).toBe(text);
});
