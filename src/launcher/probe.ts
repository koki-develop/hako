// PROBE, not for merge: which way of saying a hotkey Hako was started with.
import { invoke } from "@tauri-apps/api/core";

export const probe = { way: 1 };
void invoke<number>("probe_way").then((way) => (probe.way = way ?? 1));

const read: Record<string, [string, string]> = {
  "⌃": ["コントロール", "Control"],
  "⌥": ["オプション", "Alt"],
  "⇧": ["シフト", "Shift"],
  "⌘": ["コマンド", "Meta"],
  "←": ["左矢印", "ArrowLeft"],
  "↩": ["リターン", "Enter"],
  "⇥": ["タブ", "Tab"],
};
export const words = (hotkey: string) =>
  hotkey
    .split(" ")
    .map((key) => read[key]?.[0] ?? key)
    .join(" ");
export const shortcuts = (hotkey: string) =>
  hotkey
    .split(" ")
    .map((key) => read[key]?.[1] ?? key)
    .join("+");
