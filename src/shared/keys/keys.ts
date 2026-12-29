// What the keys mean in an input with a list under it, whichever window it is in.

type Keys = Pick<KeyboardEvent, "key" | "shiftKey" | "altKey" | "metaKey" | "ctrlKey">;

// How many rows a key moves the selection by. The down arrow moves it down one
// row and the up arrow up one, and so do ctrl+n and ctrl+p, as in Emacs and the
// macOS text fields. Any other modifier makes it a different shortcut. Caps Lock
// reports a letter in upper case, and changes nothing here.
export function selectionStep(event: Keys): number {
  if (event.shiftKey || event.altKey || event.metaKey) return 0;
  const key = event.ctrlKey ? `ctrl+${event.key.toLowerCase()}` : event.key;
  if (key === "ArrowDown" || key === "ctrl+n") return 1;
  if (key === "ArrowUp" || key === "ctrl+p") return -1;
  return 0;
}

// How many places a key moves the selection to the side by, where there are columns: the
// right arrow one on and the left arrow one back. Any modifier makes it a different
// shortcut.
export function sideStep(event: Keys): number {
  if (event.shiftKey || event.altKey || event.metaKey || event.ctrlKey) return 0;
  if (event.key === "ArrowRight") return 1;
  if (event.key === "ArrowLeft") return -1;
  return 0;
}

// Whether a key belongs to an input method, which composes with it. WebKit
// reports the key that ends a composition with keyCode 229 and isComposing false.
export function isComposing(event: KeyboardEvent): boolean {
  return event.isComposing || event.keyCode === 229;
}
