// What the page of the settings asks of Rust. The names of these commands are
// written here and nowhere else in the page.

import { invoke } from "@tauri-apps/api/core";

// Everything the user can choose, as Rust gives it.
export type Values = { launchAtLogin: boolean };

export function readSettings(): Promise<Values> {
  return invoke<Values>("read_settings");
}

// Changes the settings named, and answers with all of them as they are then.
export function changeSettings(change: Partial<Values>): Promise<Values> {
  return invoke<Values>("change_settings", { change });
}

// The page has what to show, or knows that it cannot have it: Rust shows the
// window.
export function settingsReady(): Promise<void> {
  return invoke("settings_ready");
}

export function openRepository(): Promise<void> {
  return invoke("open_repository");
}

// The version of Hako.
export { getVersion } from "@tauri-apps/api/app";
