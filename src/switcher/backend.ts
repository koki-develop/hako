// What the page of the switcher asks of Rust and hears from it. The names of these commands and
// events are written here and nowhere else in the page.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

// A window in the list, and where its tile is in the rows, in points. Its picture is the address
// to ask for it at, or nothing until macOS has taken one.
export type Tile = {
  id: number;
  title: string;
  app: string;
  icon: string;
  picture: string | null;
  left: number;
  top: number;
  width: number;
  pictureWidth: number;
  pictureHeight: number;
};

// The windows of one press of the hotkey, whose number the page says back.
export type List = {
  round: number;
  // How tall the room for a picture is, in the middle of which each is.
  roomHeight: number;
  tiles: Tile[];
} & Choice;

// The chosen window, and how far the rows are scrolled for it to be seen.
export type Choice = { chosen: number; scrolled: number };

export type Heard =
  | ({ kind: "draw" } & List)
  | ({ kind: "choose"; round: number } & Choice)
  | { kind: "picture"; id: number; picture: string }
  // The list is over, and is out of sight.
  | { kind: "over" };

export function onSwitcher(handler: (heard: Heard) => void): Promise<UnlistenFn> {
  return listen<Heard>("switcher", (event) => handler(event.payload));
}

// Says the page listens.
export function switcherReady(): Promise<void> {
  return invoke("switcher_ready");
}

// Says the page has drawn the list, out of sight.
export function switcherDrawn(round: number): Promise<void> {
  return invoke("switcher_drawn", { round });
}

export function switchTo(id: number): Promise<void> {
  return invoke("switch_to", { id });
}
