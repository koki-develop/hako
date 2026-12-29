// What a hotkey reads as, taken apart into its keys or put into words.

import { type Modifier, modifiers, signs } from "./modifiers";

export type Keys = { held: Modifier[]; last: string };

// The keys in what a hotkey reads as, such as "⌃ ⌥ Space". The name of the key
// pressed with the others can have a space in it, as "テンキー 1" does.
export function keysOf(hotkey: string): Keys {
  const parts = hotkey.split(" ");
  const held: Modifier[] = [];
  while (parts.length > 1) {
    const modifier = modifiers.find((one) => signs[one] === parts[0]);
    if (!modifier) break;
    held.push(modifier);
    parts.shift();
  }
  return { held, last: parts.join(" ") };
}

// The voice of VoiceOver passes over most signs without a word, and whether it says
// punctuation is up to the user. The keys that Rust names with a sign are in
// `src-tauri/src/base/hotkey/key.rs`. The others are those that American and Japanese keyboards
// and the number pad have, called as Apple does where that is what people say:
// https://support.apple.com/ja-jp/HT1343
const words: Record<string, string> = {
  [signs.control]: "コントロール",
  [signs.option]: "オプション",
  [signs.shift]: "シフト",
  [signs.command]: "コマンド",
  "←": "左矢印",
  "→": "右矢印",
  "↓": "下矢印",
  "↑": "上矢印",
  "↖": "ホーム",
  "↘": "エンド",
  "⇞": "ページアップ",
  "⇟": "ページダウン",
  "⌦": "前方削除",
  "↩": "リターン",
  "↵": "リターン",
  "⇥": "タブ",
  Space: "スペース",
  "⌫": "デリート",
  "⎋": "エスケープ",
  esc: "エスケープ",
  "⌤": "エンター",
  "⌧": "クリア",
  "`": "バッククォート",
  "-": "マイナス",
  "=": "イコール",
  "[": "左角かっこ",
  "]": "右角かっこ",
  "\\": "バックスラッシュ",
  ";": "セミコロン",
  "'": "アポストロフィ",
  ",": "カンマ",
  ".": "ピリオド",
  "/": "スラッシュ",
  "^": "キャレット",
  "@": "アットマーク",
  ":": "コロン",
  _: "アンダースコア",
  "¥": "円マーク",
  "+": "プラス",
  "*": "アスタリスク",
};

// The hotkey as it is said, such as "シフト コマンド V".
export function inWords(hotkey: string): string {
  return hotkey
    .split(" ")
    .map((part) => words[part] ?? part)
    .join(" ");
}
