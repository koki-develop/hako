// What the page of the permissions asks of Rust, besides what other pages do too.
// The name of this command is written here and nowhere else in the page.

import { invoke } from "@tauri-apps/api/core";

// The user is done with the permissions: Rust closes the window.
export function permissionsFinished(): Promise<void> {
  return invoke("permissions_finished");
}
