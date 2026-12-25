// What the page that installs an extension asks of Rust, besides what other pages do too.
// The names of these commands are written here and nowhere else in the page.

import { invoke } from "@tauri-apps/api/core";

// The extension in the file the user opened. One that `replaces` takes the place of the one
// that is called like it.
export type Found = { name: string; title: string; icon: string; replaces: boolean };

// The file the user opened, and the extension in it, or null when it cannot be installed.
export type Question = { file: string; extension: Found | null };

// Gives null when nothing is asked any more.
export function readInstall(): Promise<Question | null> {
  return invoke<Question | null>("read_install");
}

// The page is this many points tall: Rust makes the window as tall.
export function fitInstall(height: number): Promise<void> {
  return invoke("fit_install", { height });
}

// Rust closes the window once the extension is installed, or this fails.
export function installExtension(): Promise<void> {
  return invoke("install_extension");
}

// Rust closes the window, and what was asked about is not installed.
export function leaveInstall(): Promise<void> {
  return invoke("leave_install");
}
