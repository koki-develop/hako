import { invoke } from "@tauri-apps/api/core";

export type Settings = { launchAtLogin: boolean };

export function readSettings(): Promise<Settings> {
  return invoke<Settings>("read_settings");
}

export function changeSettings(change: Partial<Settings>): Promise<Settings> {
  return invoke<Settings>("change_settings", { change });
}

export function settingsReady(): Promise<void> {
  return invoke("settings_ready");
}

export function openRepository(): Promise<void> {
  return invoke("open_repository");
}
