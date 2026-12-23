// What the page of the first start asks of Rust and hears from it, besides what
// other pages do too. The names of these commands and events are written here and
// nowhere else in the page.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

// The page shows another screen. The hotkey of the launcher works from when one
// asks for it.
export function welcomeShows(asksForHotkey: boolean): Promise<void> {
  return invoke("welcome_shows", { asksForHotkey });
}

// The page has shown that the hotkey was pressed: Rust closes the window and
// shows the launcher.
export function welcomeFinished(): Promise<void> {
  return invoke("welcome_finished");
}

// Rust says so when the hotkey was pressed while a screen asks for it.
export function onWelcomeFinish(handler: () => void): Promise<UnlistenFn> {
  return listen("welcome-finish", handler);
}
