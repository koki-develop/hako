// What the page of the settings asks of Rust, besides what other pages do too.
// The names of these commands are written here and nowhere else in the page.

import { invoke } from "@tauri-apps/api/core";

import type { AppId, Period } from "../backend";

export function openRepository(): Promise<void> {
  return invoke("open_repository");
}

// Makes a file of the log and shows it in the Finder. Rust tells the user when it cannot.
export function showLogFile(): Promise<void> {
  return invoke("show_log_file");
}

// The version of Hako.
export { getVersion } from "@tauri-apps/api/app";

// An app as the settings list it, with what its hotkey reads as when it has one.
export type AppRow = {
  id: AppId;
  name: string;
  // The address of its icon, or null for an app that is gone and still has a hotkey.
  icon: string | null;
  hotkey: string | null;
};

// The apps `query` finds, and whether they have been looked for at all yet. With
// nothing typed, those with a hotkey come first.
export function searchAppHotkeys(query: string): Promise<{ rows: AppRow[]; complete: boolean }> {
  return invoke("search_app_hotkeys", { query });
}

// Leaves an app without a hotkey, though none is being chosen for it.
export function removeAppHotkey(id: AppId): Promise<void> {
  return invoke("remove_app_hotkey", { id });
}

// Has Rust look for the apps anew. It says when they have changed.
export function refreshItems(): Promise<void> {
  return invoke("refresh_items");
}

// Has the clipboard history keep what is copied for the period, and deletes what is
// older. When there is any and `mayDelete` does not say that the user wants it
// gone, nothing is changed: it answers with how many clips there are.
export function keepClipsFor(period: Period, mayDelete: boolean): Promise<number> {
  return invoke<number>("keep_clips_for", { period, mayDelete });
}
