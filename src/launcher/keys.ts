// What the keys mean on every screen of the launcher.

import type { KeyboardEvent } from "react";

// A key pressed with ⌘ that does something, and how it is shown.
export type Shortcut = { key: string; name: string };

// Opens and closes the actions of a screen.
export const OPEN_ACTIONS: Shortcut = { key: "k", name: "⌘K" };

export function isPressed(event: KeyboardEvent, { key }: Shortcut): boolean {
  if (event.shiftKey || event.altKey || event.ctrlKey) return false;
  return event.metaKey && event.key.toLowerCase() === key;
}
