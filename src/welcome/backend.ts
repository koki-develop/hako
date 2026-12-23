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
