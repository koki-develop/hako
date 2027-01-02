// What the page of the settings asks of Rust, besides what other pages do too.
// The names of these commands are written here and nowhere else in the page.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { AppId, Period } from "../shared/page/backend";

// The page that the window is to show, by its key among the categories, once. Rust has one when
// the launcher asked for the settings of a feature.
export function takeSettingsPage(): Promise<string | null> {
  return invoke("take_settings_page");
}

// Rust says so when there is one while the window is open.
export function onSettingsPage(handler: () => void): Promise<UnlistenFn> {
  return listen("settings-page", handler);
}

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

// The apps `query` finds, the one with the closest name first, and whether they have
// been looked for at all yet.
export function searchAppHotkeys(query: string): Promise<{ rows: AppRow[]; complete: boolean }> {
  return invoke("search_app_hotkeys", { query });
}

// Has Rust look for the apps anew. It says when they have changed.
export function refreshItems(): Promise<void> {
  return invoke("refresh_items");
}

// Opens the window where the user turns on the AI features, or leaves them off.
export function askForAi(): Promise<void> {
  return invoke("ask_for_ai");
}

// Turns the AI features off. While one is at work and `mayStop` does not say that the user
// wants it stopped, they stay on: it answers with what is so.
export function turnAiOff(mayStop: boolean): Promise<string | null> {
  return invoke<string | null>("turn_ai_off", { mayStop });
}

// Has the clipboard history keep what is copied for the period, and deletes what is
// older. When there is any and `mayDelete` does not say that the user wants it
// gone, nothing is changed: it answers with how many clips there are.
export function keepClipsFor(period: Period, mayDelete: boolean): Promise<number> {
  return invoke<number>("keep_clips_for", { period, mayDelete });
}
