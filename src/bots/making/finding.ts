import type { Note } from "../backend";

// Those that have each of the words that were typed, anywhere but in where they are from. They
// are all here, so Rust has no part in it, unlike in the other searches.
export function found(notes: Note[], typed: string): Note[] {
  const words = key(typed).split(/\s+/).filter(Boolean);
  return notes.filter((note) => {
    const { about, text, when } = note;
    // No word is found in the end of one and the start of the next.
    const said = key([about, text, when ?? "", folderOf(note)].join("\n"));
    const has = (word: string) => said.includes(word);
    return words.every(has);
  });
}

// Where it is in the folder of the notes, which is nothing right in it.
export function folderOf({ file }: Note): string {
  return file.slice(0, Math.max(file.lastIndexOf("/"), 0));
}

// The form both are compared in, as `key` in `search.rs`: full-width letters are plain ones,
// and katakana is hiragana, which an input method shows before it converts.
function key(text: string): string {
  return text
    .normalize("NFKC")
    .replace(/[ァ-ヶヽヾ]/g, (kana) => String.fromCharCode(kana.charCodeAt(0) - 0x60))
    .replace(/\u2010/g, "-")
    .toLowerCase();
}
