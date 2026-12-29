// A key that does something, and how it is shown beside what it does.

import { signs } from "./modifiers";

// A key that does something while one modifier is held, ⌘ if it does not say which.
export type Shortcut = { key: string; held?: "nothing" | "shift" | "command" };

// Does what is selected, or what is asked.
export const ENTER: Shortcut = { key: "enter", held: "nothing" };

// Leaves what is open.
export const ESCAPE: Shortcut = { key: "escape", held: "nothing" };

// The keys as they are shown, the one that is held first.
export function shownKeys({ key, held = "command" }: Shortcut): string[] {
  const last = { enter: "↵", escape: "esc" }[key] ?? key.toUpperCase();
  return held === "nothing" ? [last] : [signs[held], last];
}
