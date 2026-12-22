// What the page of every window asks of Rust. The names of these commands are
// written here and nowhere else in the pages.

import { invoke } from "@tauri-apps/api/core";

// Has Rust keep a failure in Hako's record. A failure to keep it is dropped:
// let out, it would be one more failure to keep.
export function recordError(message: string): void {
  invoke("record_page_error", { message }).catch(() => {});
}
