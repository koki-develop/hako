// What the page of the steps to a permission asks of Rust and hears from it. The
// names of these commands and events are written here and nowhere else in the
// page.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

// Which steps the user is to take in System Settings.
export type StepsTo = "add" | "addAgain" | "allowAllApps" | "allowReading" | "allowFinder";

// Nothing once nobody waits for a permission.
export function readSteps(): Promise<StepsTo | null> {
  return invoke<StepsTo | null>("read_steps");
}

// The page shows the steps, this many points tall: Rust makes the window as
// tall, and shows it.
export function stepsDrawn(height: number): Promise<void> {
  return invoke("steps_drawn", { height });
}

// The page has shown that the permission is given: Rust closes the window.
export function stepsFinished(): Promise<void> {
  return invoke("steps_finished");
}

// The steps are others now.
export function onStepsChanged(handler: () => void): Promise<UnlistenFn> {
  return listen("steps-changed", handler);
}

export function onStepsGiven(handler: () => void): Promise<UnlistenFn> {
  return listen("steps-given", handler);
}
