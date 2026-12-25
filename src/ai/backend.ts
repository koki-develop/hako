// What the page that has the user turn on the AI features asks of Rust, besides what other
// pages do too. The names of these commands are written here and nowhere else in the page.

import { invoke } from "@tauri-apps/api/core";

// Rust goes on with what the user was about to do, and closes the window, or this fails.
export function turnAiOn(): Promise<void> {
  return invoke("turn_ai_on");
}

// Rust closes the window, and they stay off.
export function leaveAi(): Promise<void> {
  return invoke("leave_ai");
}
