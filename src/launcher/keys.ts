// What the keys mean on every screen of the launcher.

import type { Shortcut } from "../shared/keys/shortcuts";

// Opens and closes the actions of a screen.
export const OPEN_ACTIONS: Shortcut = { key: "k" };

// Does the other thing that is done often with it.
export const WITH_COMMAND: Shortcut = { key: "enter" };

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
