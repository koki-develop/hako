// What the pages of several windows ask of Rust. The names of these commands are
// written here and nowhere else in the pages.

import { invoke } from "@tauri-apps/api/core";

// Has Rust keep a failure in Hako's record. A failure to keep it is dropped:
// let out, it would be one more failure to keep.
export function recordError(message: string): void {
  invoke("record_page_error", { message }).catch(() => {});
}

// The page of a window besides the launcher has what to show, or knows that it
// cannot have it: Rust shows the window.
export function windowReady(): Promise<void> {
  return invoke("window_ready");
}

// What a hotkey does.
export type Action = "launcher";

// Everything the user can choose, as Rust gives it. A hotkey is what it reads
// as, such as "⌥ Space".
export type Values = { hotkeys: Record<Action, string>; launchAtLogin: boolean };

// What can be changed by naming it: a hotkey is chosen by pressing it.
export type Change = Partial<Omit<Values, "hotkeys">>;

export function readSettings(): Promise<Values> {
  return invoke<Values>("read_settings");
}

// Changes the settings named, and answers with all of them as they are then.
export function changeSettings(change: Change): Promise<Values> {
  return invoke<Values>("change_settings", { change });
}

// Has the next keys the user presses become the hotkey of the action, and
// answers with what it is once that ended, changed or not.
export function chooseHotkey(action: Action): Promise<string> {
  return invoke<string>("choose_hotkey", { action });
}

// Leaves the hotkey as it is when one is being chosen.
export function stopChoosingHotkey(): Promise<void> {
  return invoke("stop_choosing_hotkey");
}
