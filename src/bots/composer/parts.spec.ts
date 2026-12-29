import { expect, test } from "vitest";

import type { Part } from "../backend";
import { endsOf, named, spoken, wordsOf } from "./parts";

const image = (id: string, path: string | null = null): Part => ({
  type: "image",
  value: { id, path, width: 30, height: 20 },
});
const file = (path: string): Part => ({ type: "file", value: { path } });

test("counts the images that are from no file, and calls the others as their file", () => {
  const parts: Part[] = [
    { type: "command", value: "/look" },
    { type: "text", value: " " },
    image("a"),
    image("b", "/x y/ui.png"),
    image("c"),
    file("/x/hako.log"),
    file("/x/検索のデザイン/"),
    file("/"),
  ];
  expect(wordsOf(parts)).toBe("/look 画像1ui.png画像2hako.log検索のデザイン/");
  const attached = named(parts).filter((part) => "name" in part);
  expect(attached.map(spoken)).toEqual([
    "画像1、画像",
    "ui.png、画像",
    "画像2、画像",
    "hako.log、ファイル",
    "検索のデザイン、フォルダ",
    "/、フォルダ",
  ]);
});

test("keeps the end of a long name, with what kind of file it is", () => {
  for (const [name, start, end] of [
    ["クラッシュレポート 2026-12-24.json", "クラッシュレポート 2026-1", "2-24.json"],
    ["a.png", "", "a.png"],
    [".zshrc", ".z", "shrc"],
    ["検索のデザイン", "検索の", "デザイン"],
    ["ログ.今日の分をまとめたもの", "ログ.今日の分をまと", "めたもの"],
    ["a👨‍👩‍👧b.png", "", "a👨‍👩‍👧b.png"],
    // As the Finder has them, where the marks are apart from their letters.
    ["\u30ab\u3099イド1.pdf", "", "\u30ab\u3099イド1.pdf"],
    ["の\u30bf\u3099ンプ1.log", "の", "\u30bf\u3099ンプ1.log"],
  ]) {
    expect(endsOf(name)).toEqual([start, end]);
  }
});
