// What the page that asks before Hako quits asks of Rust, besides what other pages do too.
// The names of these commands are written here and nowhere else in the page.

import { invoke } from "@tauri-apps/api/core";

// A Bot that is at work, or has a worker that is.
export type Bot = { name: string; mark: number };

// Those that were at work as the user chose to quit.
export function readQuit(): Promise<Bot[]> {
  return invoke<Bot[]>("read_quit");
}

// Rust ends Hako, and with it all that is at work.
export function quitHako(): Promise<void> {
  return invoke("quit_hako");
}

// Rust closes the window, and all goes on.
export function leaveQuit(): Promise<void> {
  return invoke("leave_quit");
}
