import type { Action, AppId, InUse } from "../page/backend";
import { inWords } from "./hotkey";

// What each action is called beside a hotkey it has.
const names: Record<Action, string> = {
  launcher: "ランチャー",
  clipboardHistory: "クリップボード履歴",
  emoji: "絵文字と記号",
  switcher: "ウィンドウの切り替え",
  leftHalf: "左半分",
  rightHalf: "右半分",
  topHalf: "上半分",
  bottomHalf: "下半分",
  maximized: "最大化",
  bots: "Bots",
  settings: "Hako の設定",
  log: "ログの書き出し",
  restart: "Hako の再起動",
  checkForUpdates: "アップデートの確認",
};

// Says why the keys that were pressed did not become the hotkey, with the name of
// what has them apart from the text around it. A name in the letters of Japanese has
// no space beside it.
export function usedBy(inUse: InUse): [string, string, string] {
  return sentence(`${inUse.hotkey} `, inUse);
}

// The same as it is read.
export function usedByInWords(inUse: InUse): string {
  const hotkey = inWords(inUse.hotkey);
  return sentence(hotkey + spaceAfter(hotkey), inUse).join("");
}

function sentence(hotkey: string, { by, app }: InUse): [string, string, string] {
  const name = isAction(by) ? names[by] : (app ?? "");
  const before = /^[\x21-\x7e]/.test(name) ? " " : "";
  return [`${hotkey}は${before}`, name, `${spaceAfter(name)}で使用中`];
}

// What asks for the hotkey to be pressed, as it is read.
export function pressInWords(hotkey: string): string {
  const words = inWords(hotkey);
  return `${words}${spaceAfter(words)}を押してください。`;
}

// The title of choosing the hotkey of an action, or of an app by its name, which is apart from the
// rest.
export function hotkeyOf(of: Action | AppId, item: string): [string, string] {
  const name = isAction(of) ? names[of] : item;
  return [name, `${spaceAfter(name)}のホットキー`];
}

function spaceAfter(name: string): string {
  return /[\x21-\x7e]$/.test(name) ? " " : "";
}

function isAction(by: InUse["by"]): by is Action {
  return by in names;
}
