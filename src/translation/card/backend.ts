// What only the card asks of Rust. The rest is in `../backend.ts`.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Size = {
  width: number;
  height: number;
  // How far what is open over the card goes past its top and its bottom.
  above: number;
  below: number;
  // Whether its menu is open, which can be within the card.
  hasMenu: boolean;
};

// The page has drawn what is this large, in pixels. The page itself is as large as the card can
// get, and its window shows as much of it. Answers with whether there is room on the display for a
// menu below the card.
export function cardSized(size: Size): Promise<boolean> {
  return invoke("translation_card_sized", { size });
}

// The user pressed Escape in the card, which has the keyboard.
export function closeCard(): Promise<void> {
  return invoke("close_translation_card");
}

// The user selected some of the translation, and the keys go to the app behind until this.
export function takeKeyboard(): Promise<void> {
  return invoke("translation_card_takes_keyboard");
}

// Rust has the keys while the card does not, and says so when they are to close its menu.
export function onCloseMenu(handler: () => void): Promise<UnlistenFn> {
  return listen("translation-card-close-menu", handler);
}
