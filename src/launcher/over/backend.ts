// What the page of the clipboard history over the launcher asks of Rust and hears from
// it, besides what the history itself asks (`../backend.ts`). The names of these commands
// and events are written here and nowhere else in the page. Rust sends over-open,
// over-shown, over-closed and over-clips-changed to this window, but Tauri also gives them
// to a listen without a target in any other page: do not listen for these names there.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

// Says the page listens.
export function overReady(): Promise<void> {
  return invoke("over_ready");
}

// Rust asks the page for the history, with the number to say back once it has it.
export function onOverOpen(handler: (round: number) => void): Promise<UnlistenFn> {
  return listen<number>("over-open", (event) => handler(event.payload));
}

// Says the page has what the history shows first: its window shows once that is drawn.
export function overOpened(round: number): Promise<void> {
  return invoke("over_opened", { round });
}

// Rust says so once the history shows.
export function onOverShown(handler: () => void): Promise<UnlistenFn> {
  return listen("over-shown", handler);
}

// Closes the history, and leaves the launcher under it.
export function closeOver(): Promise<void> {
  return invoke("close_over");
}

// Rust says so each time the history closed, or is not to open any more.
export function onOverClosed(handler: () => void): Promise<UnlistenFn> {
  return listen("over-closed", handler);
}

// Rust says so when the history has changed, such as when it has been read.
export function onOverClipsChanged(handler: () => void): Promise<UnlistenFn> {
  return listen("over-clips-changed", handler);
}
