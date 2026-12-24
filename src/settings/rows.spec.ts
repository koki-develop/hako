import { expect, test } from "vitest";

import { byName } from "./rows";

function rows(...names: string[]) {
  return names.map((name) => ({ name }));
}

// ガ as macOS file names write it, as カ and its mark.
const garageBand = "カ\u3099レージバンド";

test.each([
  ["Latin letters in either case, then kana, then kanji", ["Dia", "iMovie", "Zed", "メモ", "写真"]],
  ["hiragana and katakana as one", ["カレンダー", "きろく", "プレビュー"]],
  ["kana with its mark apart as with it", ["カート", garageBand, "カレンダー", "ギター"]],
  ["kanji by how they are read", ["音楽", "計算機", "写真", "地図", "天気", "連絡先"]],
  ["numbers by how much they are", ["1Password", "Final Cut 9", "Final Cut 10"]],
])("orders %s", (_, names) => {
  expect(byName(rows(...names).reverse())).toEqual(rows(...names));
});
