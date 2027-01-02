export type Language =
  | "japanese"
  | "english"
  | "korean"
  | "chineseSimplified"
  | "chineseTraditional"
  | "spanish"
  | "french"
  | "german";

// Each in the order of the menu, with its tag for the `lang` of a text: the two kinds of Chinese and
// Japanese have shapes of their own for one kanji, and VoiceOver a voice for each language.
export const LANGUAGES: Record<Language, { name: string; tag: string }> = {
  japanese: { name: "日本語", tag: "ja" },
  english: { name: "英語", tag: "en" },
  korean: { name: "韓国語", tag: "ko" },
  chineseSimplified: { name: "中国語（簡体字）", tag: "zh-Hans" },
  chineseTraditional: { name: "中国語（繁体字）", tag: "zh-Hant" },
  spanish: { name: "スペイン語", tag: "es" },
  french: { name: "フランス語", tag: "fr" },
  german: { name: "ドイツ語", tag: "de" },
};
