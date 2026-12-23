// What the page of the settings asks of Rust, besides what other pages do too.
// The names of these commands are written here and nowhere else in the page.

import { invoke } from "@tauri-apps/api/core";

export function openRepository(): Promise<void> {
  return invoke("open_repository");
}

// The version of Hako.
export { getVersion } from "@tauri-apps/api/app";
