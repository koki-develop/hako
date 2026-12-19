// What the page asks of Rust and hears from it. The names of the commands and
// the events are written here and nowhere else in the page.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

// An app as Rust lists it. Its icon is the address the picture is asked for
// at, which Rust answers.
export type Hit = { name: string; path: string; icon: string };

// The apps the text finds, best first.
export function searchApps(query: string): Promise<Hit[]> {
  return invoke<Hit[]>("search_apps", { query });
}

// Opens the app at a path the launcher listed, and hides the launcher.
export function openApp(path: string): Promise<void> {
  return invoke("open_app", { path });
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

// Rust says so each time it has rebuilt the list of apps.
export function onAppsChanged(handler: () => void): Promise<UnlistenFn> {
  return listen("apps-changed", handler);
}
