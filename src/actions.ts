import type { Action, InUse } from "./backend";

// What each action is called beside a hotkey it has.
const names: Record<Action, string> = {
  launcher: "ランチャー",
  clipboardHistory: "クリップボード履歴",
  switcher: "ウィンドウの切り替え",
};

// Says why the keys that were pressed did not become the hotkey, with the name of
// what has them apart from the text around it. A name in the letters of Japanese has
// no space beside it.
export function usedBy({ hotkey, by, app }: InUse): [string, string, string] {
  const name = isAction(by) ? names[by] : (app ?? "");
  const before = /^[\x21-\x7e]/.test(name) ? " " : "";
  return [`${hotkey} は${before}`, name, `${spaceAfter(name)}で使用中`];
}

// The title of choosing the hotkey of an app, with its name apart from the rest.
export function hotkeyOf(app: string): [string, string] {
  return [app, `${spaceAfter(app)}のホットキー`];
}

function spaceAfter(name: string): string {
  return /[\x21-\x7e]$/.test(name) ? " " : "";
}

function isAction(by: InUse["by"]): by is Action {
  return by in names;
}
