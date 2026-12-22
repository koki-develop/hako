// What the page of the settings asks of Rust. The names of these commands are
// written here and nowhere else in the page.

import { invoke } from "@tauri-apps/api/core";

// Everything the user can choose, as Rust gives it. A hotkey is what it reads
// as, such as "⌥ Space".
export type Values = { launcherHotkey: string; launchAtLogin: boolean };

// What can be changed by naming it: a hotkey is chosen by pressing it.
export type Change = Partial<Omit<Values, "launcherHotkey">>;

export function readSettings(): Promise<Values> {
  return invoke<Values>("read_settings");
}

// Changes the settings named, and answers with all of them as they are then.
export function changeSettings(change: Change): Promise<Values> {
  return invoke<Values>("change_settings", { change });
}

// What a hotkey does.
export type Action = "launcher";

// How choosing a hotkey ended: what it is now, and the keys that were pressed
// and cannot be it.
export type Chosen = { hotkey: string; refused: string | null };

// Has the next keys the user presses become the hotkey of the action, and
// answers once that ended.
export function chooseHotkey(action: Action): Promise<Chosen> {
  return invoke<Chosen>("choose_hotkey", { action });
}

// Leaves the hotkey as it is when one is being chosen.
export function stopChoosingHotkey(): Promise<void> {
  return invoke("stop_choosing_hotkey");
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
