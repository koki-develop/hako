// What the pages of several windows ask of Rust. The names of these commands are
// written here and nowhere else in the pages.

import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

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

// Rust says so each time the items of a kind have changed, such as when it has
// rebuilt the list of apps, and each time a hotkey has.
export function onItemsChanged(handler: () => void): Promise<UnlistenFn> {
  return listen("items-changed", handler);
}

// What a hotkey does, besides bringing an app to the front.
export type Action =
  | "launcher"
  | "clipboardHistory"
  | "emoji"
  | "switcher"
  | "translateSelection"
  | "leftHalf"
  | "rightHalf"
  | "topHalf"
  | "bottomHalf"
  | "maximized";

// An app a hotkey brings to the front, by the id of its item in the launcher.
export type AppId = `app:${string}`;

// What the hotkeys read as, such as "⌥ Space", or null for an action without one.
// macOS before 26 has no way to switch between windows, so its action is not there, and a
// Hako without the AI features has none of theirs.
export type Hotkeys = Record<Exclude<Action, "switcher" | "translateSelection">, string | null> & {
  switcher?: string | null;
  translateSelection?: string | null;
};

// How long the clipboard history keeps what was copied.
export type Period = "day" | "week" | "month" | "threeMonths";

// The color of the skin of the emoji that have one, or none for the yellow ones.
export type Tone = "none" | "light" | "mediumLight" | "medium" | "mediumDark" | "dark";

// The models that can translate.
export type Model = "opus" | "sonnet" | "haiku";

// Everything the user can choose, as Rust gives it. The AI features are null in a Hako that
// has none.
export type Values = {
  hotkeys: Hotkeys;
  launchAtLogin: boolean;
  aiFeatures: boolean | null;
  keepClipsFor: Period;
  emojiTone: Tone;
  // Not in a Hako without AI features.
  translationModel?: Model;
};

// What can be changed by naming it: a hotkey is chosen by pressing it, and what a
// shorter period deletes is asked about first, as is turning the AI features on or off.
export type Change = Partial<Pick<Values, "launchAtLogin" | "emojiTone" | "translationModel">>;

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
  by: Action | AppId;
  // What the app is called that has them, if one has.
  app: string | null;
  // Whether they can be taken from that action.
  replaceable: boolean;
};

// How choosing a hotkey ended: with the one the user asked for, stopped with the
// user still there, with the user gone on to something else, or with keys that
// macOS did not take.
export type How = "chosen" | "stopped" | "left" | "refused";

// Has the next keys the user presses become the hotkey of the action, and
// answers with how that ended and the hotkeys as they are then. It goes on when
// the keys are in use.
export function chooseHotkey(
  action: Action | AppId,
  onInUse: (inUse: InUse) => void,
): Promise<{ how: How; hotkeys: Hotkeys }> {
  return invoke("choose_hotkey", { action, inUse: new Channel(onInUse) });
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

// Leaves the action without a hotkey, though none is being chosen for it, and
// answers with the hotkeys as they are then.
export function removeHotkeyOf(action: Action | AppId): Promise<Hotkeys> {
  return invoke<Hotkeys>("remove_hotkey_of", { action });
}

// Something macOS lets Hako do only once the user allows it.
export type Permission = "controlApps" | "readClipboard" | "controlFinder" | "seeScreen";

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
