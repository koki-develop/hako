// What the keys mean on every screen of the launcher.

import { signs } from "../modifiers";

// A key that does something while one modifier is held, ⌘ if it does not say which.
export type Shortcut = { key: string; held?: "nothing" | "shift" | "command" };

// Opens and closes the actions of a screen.
export const OPEN_ACTIONS: Shortcut = { key: "k" };

// Does what is selected.
export const ENTER: Shortcut = { key: "enter", held: "nothing" };

// Does the other thing that is done often with it.
export const WITH_COMMAND: Shortcut = { key: "enter" };

// Leaves what is open.
export const ESCAPE: Shortcut = { key: "escape", held: "nothing" };

// The keys as they are shown, the one that is held first.
export function shownKeys({ key, held = "command" }: Shortcut): string[] {
  const last = { enter: "↵", escape: "esc" }[key] ?? key.toUpperCase();
  return held === "nothing" ? [last] : [signs[held], last];
}

type Pressed = Pick<KeyboardEvent, "key" | "metaKey" | "shiftKey" | "altKey" | "ctrlKey">;

export function isPressed(event: Pressed, { key, held = "command" }: Shortcut): boolean {
  if (event.altKey || event.ctrlKey) return false;
  if (event.shiftKey !== (held === "shift") || event.metaKey !== (held === "command")) return false;
  return event.key.toLowerCase() === key;
}

// Whether a key does nothing until another is pressed with it.
export function isModifier({ key }: Pressed): boolean {
  return ["Shift", "Control", "Alt", "Meta", "CapsLock"].includes(key);
}
