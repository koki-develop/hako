import type { Action, InUse } from "./backend";

// What each action is called beside a hotkey it has.
const names: Record<Action, string> = {
  launcher: "ランチャー",
  clipboardHistory: "クリップボード履歴",
  leftHalf: "左半分",
  rightHalf: "右半分",
  topHalf: "上半分",
  bottomHalf: "下半分",
  maximized: "最大化",
};

// Says why the keys that were pressed did not become the hotkey, with the name of
// what has them apart from the text around it. A name in the letters of Japanese has
// no space beside it.
export function usedBy({ hotkey, by, app }: InUse): [string, string, string] {
  const name = isAction(by) ? names[by] : (app ?? "");
  const before = /^[\x21-\x7e]/.test(name) ? " " : "";
  const after = /[\x21-\x7e]$/.test(name) ? " " : "";
  return [`${hotkey} は${before}`, name, `${after}で使用中`];
}

function isAction(by: InUse["by"]): by is Action {
  return by in names;
}
