import type { Action, InUse } from "./backend";

// What each action is called beside a hotkey it has.
const names: Record<Action, string> = {
  launcher: "ランチャー",
  clipboardHistory: "クリップボード履歴",
};

// Says why the keys that were pressed did not become the hotkey.
export function usedBy({ hotkey, by }: InUse): string {
  return `${hotkey} は${names[by]}で使用中`;
}
