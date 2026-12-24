// What the page of the notice asks of Rust. The names of these commands are written here and
// nowhere else in the page.

import { invoke } from "@tauri-apps/api/core";

// Says the page has what to show.
export function toastReady(): Promise<void> {
  return invoke("toast_ready");
}
