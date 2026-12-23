// What the keys mean on every screen of the launcher.

// A key that does something while one modifier is held, ⌘ if it does not say which,
// and how it is shown.
export type Shortcut = { key: string; held?: "nothing" | "shift"; name: string };

// Opens and closes the actions of a screen.
export const OPEN_ACTIONS: Shortcut = { key: "k", name: "⌘K" };

// Does what is selected.
export const ENTER: Shortcut = { key: "enter", held: "nothing", name: "↵" };

// Does the other thing that is done often with it.
export const WITH_COMMAND: Shortcut = { key: "enter", name: "⌘↵" };

type Pressed = Pick<KeyboardEvent, "key" | "metaKey" | "shiftKey" | "altKey" | "ctrlKey">;

export function isPressed(event: Pressed, { key, held }: Shortcut): boolean {
  if (event.altKey || event.ctrlKey) return false;
  if (event.shiftKey !== (held === "shift") || event.metaKey !== (held === undefined)) return false;
  return event.key.toLowerCase() === key;
}

// Whether a key does nothing until another is pressed with it.
export function isModifier({ key }: Pressed): boolean {
  return ["Shift", "Control", "Alt", "Meta", "CapsLock"].includes(key);
}
