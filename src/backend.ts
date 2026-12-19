// What the page asks of Rust and hears from it. The names of the commands and
// the events are written here and nowhere else in the page.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

// An item as Rust lists it: an app, for now. Its id tells it apart from every
// other item, whatever its kind, and the page passes it back as it came,
// reading nothing in it. Its icon is the address the picture is asked for at,
// which Rust answers.
export type Hit = { id: string; name: string; icon: string };

// The items the text finds, best first.
export function searchItems(query: string): Promise<Hit[]> {
  return invoke<Hit[]>("search_items", { query });
}

// Runs the item with an id the launcher listed: opening an app also hides the
// launcher.
export function runItem(id: string): Promise<void> {
  return invoke("run_item", { id });
}

// Has Rust keep a failure in Hako's record. A failure to keep it is dropped:
// let out, it would be one more failure to keep.
export function recordError(message: string): void {
  invoke("record_page_error", { message }).catch(() => {});
}

export function hideLauncher(): Promise<void> {
  return invoke("hide_launcher");
}

// Makes the window as tall as the page, in points.
export function resizeLauncher(height: number): Promise<void> {
  return invoke("resize_launcher", { height });
}

// Rust says so each time it shows the launcher.
export function onLauncherShown(handler: () => void): Promise<UnlistenFn> {
  return listen("launcher-shown", handler);
}

// Rust says so each time it hides the launcher, however it was hidden.
export function onLauncherHidden(handler: () => void): Promise<UnlistenFn> {
  return listen("launcher-hidden", handler);
}

// Rust says so each time the items of a kind have changed, such as when it has
// rebuilt the list of apps.
export function onItemsChanged(handler: () => void): Promise<UnlistenFn> {
  return listen("items-changed", handler);
}
