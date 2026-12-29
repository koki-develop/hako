import { expect, test } from "vitest";

import { inWords, keysOf } from "./hotkey";

test.each([
  ["⌥ Space", ["option"], "Space"],
  ["⌃ ⇧ K", ["control", "shift"], "K"],
  ["⌃ ⌥ ⇧ ⌘ テンキー 5", ["control", "option", "shift", "command"], "テンキー 5"],
  ["⌘ キー 10", ["command"], "キー 10"],
  ["F5", [], "F5"],
  // A layout can have one of the signs on a key.
  ["⌘ ⌃", ["command"], "⌃"],
])("takes %s apart", (hotkey, held, last) => {
  expect(keysOf(hotkey)).toEqual({ held, last });
});

test.each([
  ["⇧ ⌘ V", "シフト コマンド V"],
  ["⌃ ⌥ ←", "コントロール オプション 左矢印"],
  ["⌥ Space", "オプション スペース"],
  ["⌘ テンキー 5", "コマンド テンキー 5"],
  ["⌘ テンキー +", "コマンド テンキー プラス"],
  ["⌘ ,", "コマンド カンマ"],
  ["⇧ ↵", "シフト リターン"],
  ["esc", "エスケープ"],
  ["F5", "F5"],
])("says %s as %s", (hotkey, said) => {
  expect(inWords(hotkey)).toBe(said);
});

// Every name of Rust but those that are words or letters, and the signs on the keys of
// American and Japanese keyboards and of the number pad.
test("has a word for each sign", () => {
  const signs = [..."⌃⌥⇧⌘←→↓↑↖↘⇞⇟⌦↩↵⇥⌫⎋⌤⌧", ..."`-=[]\\;',./^@:_¥+*"];
  for (const sign of signs) expect(inWords(sign)).not.toBe(sign);
});
