// What the pages of several windows ask of Rust. The names of these commands are
// written here and nowhere else in the pages.

import { Channel, invoke } from "@tauri-apps/api/core";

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
export type Action = "launcher" | "clipboardHistory";

// What the hotkeys read as, such as "⌥ Space", or null for an action without one.
export type Hotkeys = Record<Action, string | null>;

// Everything the user can choose, as Rust gives it.
export type Values = { hotkeys: Hotkeys; launchAtLogin: boolean };

// What can be changed by naming it: a hotkey is chosen by pressing it.
export type Change = Partial<Omit<Values, "hotkeys">>;

export function readSettings(): Promise<Values> {
  return invoke<Values>("read_settings");
}

// Changes the settings named, and answers with all of them as they are then.
export function changeSettings(change: Change): Promise<Values> {
  return invoke<Values>("change_settings", { change });
}

// Keys that did not become the hotkey, as another action has them.
export type InUse = {
  hotkey: string;
  by: Action;
  // Whether they can be taken from that action.
  replaceable: boolean;
};

// Has the next keys the user presses become the hotkey of the action, and
// answers with all the hotkeys once that ended, changed or not. It goes on when
// the keys are in use.
export function chooseHotkey(action: Action, onInUse: (inUse: InUse) => void): Promise<Hotkeys> {
  return invoke<Hotkeys>("choose_hotkey", { action, inUse: new Channel(onInUse) });
}

// Leaves the hotkey as it is when one is being chosen.
export function stopChoosingHotkey(): Promise<void> {
  return invoke("stop_choosing_hotkey");
}

// Has the keys that are in use become the hotkey being chosen, and leaves the
// action that had them without one.
export function replaceHotkey(): Promise<void> {
  return invoke("replace_hotkey");
}

// Leaves the action whose hotkey is being chosen without one.
export function removeHotkey(): Promise<void> {
  return invoke("remove_hotkey");
}

// Something macOS lets Hako do only once the user allows it.
export type Permission = "controlApps" | "readClipboard";

export type PermissionState = {
  permission: Permission;
  // What this macOS calls it in System Settings.
  nameInSettings: string;
  given: boolean;
};

export function readPermissions(): Promise<PermissionState[]> {
  return invoke<PermissionState[]>("read_permissions");
}

// The user pressed the switch of the permission: Rust leads them to where they
// give it or take it back.
export function pressPermission(permission: Permission): Promise<void> {
  return invoke("press_permission", { permission });
}

// The page no longer shows the permissions: Rust closes the steps to one.
export function leavePermissions(): Promise<void> {
  return invoke("leave_permissions");
}
