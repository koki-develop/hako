// What the keys mean on every screen of the launcher.

// A key pressed with ⌘ that does something, and how it is shown.
export type Shortcut = { key: string; name: string };

// Opens and closes the actions of a screen.
export const OPEN_ACTIONS: Shortcut = { key: "k", name: "⌘K" };

type Pressed = Pick<KeyboardEvent, "key" | "metaKey" | "shiftKey" | "altKey" | "ctrlKey">;

export function isPressed(event: Pressed, { key }: Shortcut): boolean {
  if (event.shiftKey || event.altKey || event.ctrlKey) return false;
  return event.metaKey && event.key.toLowerCase() === key;
}
