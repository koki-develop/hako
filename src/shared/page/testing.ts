// What the specs share.

import type { Hotkeys } from "./backend";

// The hotkeys Hako comes with.
export const firstHotkeys: Hotkeys = {
  launcher: "⌥ Space",
  clipboardHistory: "⇧ ⌘ V",
  emoji: "⌃ ⌘ Space",
  leftHalf: "⌃ ⌥ ←",
  rightHalf: "⌃ ⌥ →",
  topHalf: "⌃ ⌥ ↑",
  bottomHalf: "⌃ ⌥ ↓",
  maximized: "⌃ ⌥ ↩",
  settings: null,
  log: null,
  restart: null,
  checkForUpdates: null,
};

// What is seen of the element, without the words that are only read.
export function seen(element: Element | null | undefined): string | undefined {
  return textWithout(".spoken-words", element);
}

// What is read of the element, without what is only seen.
export function heard(element: Element | null | undefined): string | undefined {
  return textWithout("[aria-hidden]", element);
}

function textWithout(left: string, element: Element | null | undefined): string | undefined {
  const copy = element?.cloneNode(true) as Element | undefined;
  for (const one of copy?.querySelectorAll(left) ?? []) one.remove();
  return copy?.textContent ?? undefined;
}
