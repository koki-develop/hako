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
export function isComposing(event: KeyboardEvent): boolean {
  return event.nativeEvent.isComposing || event.keyCode === 229;
}

// A key pressed with ⌘ that does something, and how it is shown.
export type Shortcut = { key: string; name: string };

// Opens and closes the actions of a screen.
export const OPEN_ACTIONS: Shortcut = { key: "k", name: "⌘K" };

export function isPressed(event: KeyboardEvent, { key }: Shortcut): boolean {
  if (event.shiftKey || event.altKey || event.ctrlKey) return false;
  return event.metaKey && event.key.toLowerCase() === key;
}
