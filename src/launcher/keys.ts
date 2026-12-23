// What the keys mean on every screen of the launcher.

import type { KeyboardEvent } from "react";

// How many rows a key moves the selection by. The down arrow moves it down one
// row and the up arrow up one, and so do ctrl+n and ctrl+p, as in Emacs and the
// macOS text fields. Any other modifier makes it a different shortcut. Caps Lock
// reports a letter in upper case, and changes nothing here.
export function selectionStep(event: KeyboardEvent): number {
  if (event.shiftKey || event.altKey || event.metaKey) return 0;
  const key = event.ctrlKey ? `ctrl+${event.key.toLowerCase()}` : event.key;
  if (key === "ArrowDown" || key === "ctrl+n") return 1;
  if (key === "ArrowUp" || key === "ctrl+p") return -1;
  return 0;
}

// Whether a key belongs to an input method, which composes with it. WebKit
// reports the key that ends a composition with keyCode 229 and isComposing false.
export function isComposing(event: globalThis.KeyboardEvent): boolean {
  return event.isComposing || event.keyCode === 229;
}

// A key that does something while one modifier is held, ⌘ if it does not say which,
// and how it is shown.
export type Shortcut = { key: string; held?: "nothing" | "shift"; name: string };

// Opens and closes the actions of a screen.
export const OPEN_ACTIONS: Shortcut = { key: "k", name: "⌘K" };

// Does what is selected.
export const ENTER: Shortcut = { key: "enter", held: "nothing", name: "↵" };

// Does the other thing that is done often with it.
export const WITH_COMMAND: Shortcut = { key: "enter", name: "⌘↵" };

export function isPressed(event: KeyboardEvent, { key, held }: Shortcut): boolean {
  if (event.altKey || event.ctrlKey) return false;
  if (event.shiftKey !== (held === "shift") || event.metaKey !== (held === undefined)) return false;
  return event.key.toLowerCase() === key;
}

// Whether a key does nothing until another is pressed with it.
export function isModifier({ key }: KeyboardEvent): boolean {
  return ["Shift", "Control", "Alt", "Meta", "CapsLock"].includes(key);
}
