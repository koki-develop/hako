import { expect, test } from "vitest";

import type { Action } from "./ActionRow";
import { matching } from "./matching";

const action = (name: string, ...also: string[]): Action => ({ name, also, run: () => {} });
const app = [
  action("開く", "ひらく", "Open"),
  action("終了", "しゅうりょう", "Quit"),
  action("強制終了", "きょうせいしゅうりょう", "Force Quit"),
  action("ホットキーを設定…", "ほっときーをせってい", "Set Hotkey"),
  action("アンインストール…", "Uninstall"),
];
const found = (typed: string, actions = app) =>
  matching(actions, typed).map((at) => actions[at].name);

test.each([
  "uninstall",
  "un",
  "UNINSTALL",
  "ｕｎ",
  "アンイン",
  "アンインストール…",
  "あんいん",
  "ｱﾝｲﾝ",
  "unstl",
])("%s finds what uninstalls first", (typed) => expect(found(typed)[0]).toBe("アンインストール…"));

test("the closest comes first, and the order of the list decides among those as close", () => {
  expect(found("quit")).toEqual(["終了", "強制終了"]);
  expect(found("しゅうりょう")).toEqual(["終了", "強制終了"]);
  expect(found("終了")).toEqual(["終了", "強制終了"]);
  const all = [
    action("letters", "c-o-p-y"),
    action("inside", "xcopy"),
    action("word", "The Copy"),
    action("start", "Copying"),
    action("whole", "Copy"),
    action("whole too", "copy"),
  ];
  expect(found("copy", all)).toEqual(["whole", "whole too", "start", "word", "inside", "letters"]);
});

test("the dots at the end of a name are no part of it", () => {
  const all = [action("削除する"), action("削除…")];
  expect(found("削除", all)).toEqual(["削除…", "削除する"]);
});

test.each(["force quit", "quit force", "quit　f"])("%s finds what has all of the words", (typed) =>
  expect(found(typed)).toEqual(["強制終了"]),
);

test("words of different names find nothing together", () => {
  expect(found("終了 quit")).toEqual([]);
});

test.each(["", " ", "　"])("nothing typed finds all of them as they are listed: %j", (typed) =>
  expect(found(typed)).toEqual(app.map(({ name }) => name)),
);

test("what no name has finds nothing", () => {
  expect(found("rename")).toEqual([]);
  expect(found("ほっt")).toEqual([]);
});
