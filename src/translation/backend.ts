// What the page of the window to translate in asks of Rust, and hears from it. The names of
// these commands are written here and nowhere else in the page.

import { Channel, invoke } from "@tauri-apps/api/core";

export type Language =
  | "japanese"
  | "english"
  | "korean"
  | "chineseSimplified"
  | "chineseTraditional"
  | "spanish"
  | "french"
  | "german";

export type Shown = {
  // What it is of.
  of: string;
  into: Language;
  text: string;
  isWhole: boolean;
  // What to say of the extra money that it was for.
  pays: string | null;
};

// What there is besides the text that the user writes.
export type Sight = {
  // What the text is translated into.
  target: Language;
  shown: Shown | null;
  // The text that is translated now.
  translating: string | null;
  // What it waits for first, and how far that is.
  heldUp: { says: string; soFar: string } | null;
  // Why it was not translated, and the words of a button that has it go on.
  trouble: { says: string; goesOn: string | null } | null;
};

type Told = { type: "sight"; value: Sight } | { type: "more"; value: string };

// Answers with what there is, and says each change after that.
export function followTranslation(
  onTold: (told: Told) => void,
): Promise<{ text: string; sight: Sight }> {
  return invoke("follow_translation", { told: new Channel(onTold) });
}

// Answers with what the text is translated into.
export function writeToTranslate(text: string): Promise<Language> {
  return invoke("write_to_translate", { text });
}

export function translateText(): Promise<void> {
  return invoke("translate_text");
}

export function stopTranslating(): Promise<void> {
  return invoke("stop_translating");
}

// What is translated already is translated anew.
export function translateInto(language: Language): Promise<void> {
  return invoke("translate_into", { language });
}

// The user pressed the button by what went wrong.
export function goOnTranslating(): Promise<void> {
  return invoke("go_on_translating");
}

// Answers with whether it is copied.
export function copyTranslation(): Promise<boolean> {
  return invoke("copy_translation");
}
