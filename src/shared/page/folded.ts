// The form in which what is typed and what it is looked for in are compared, as `key` in
// `search.rs`: full-width letters are plain ones, and katakana is hiragana, which an input method
// shows before it converts.
export function folded(text: string): string {
  return text
    .normalize("NFKC")
    .replace(/[ァ-ヶヽヾ]/g, (kana) => String.fromCharCode(kana.charCodeAt(0) - 0x60))
    .replace(/\u2010/g, "-")
    .toLowerCase();
}
