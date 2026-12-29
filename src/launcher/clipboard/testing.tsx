// What the specs of the screens share: a stand-in for Rust with a history of the clipboard, and
// what a user does and sees.

import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { vi } from "vitest";

import { seen } from "../../shared/page/testing";
import { Screens } from "../Screens";
import { alone, itemOf } from "../testing";

// Images and files say themselves what a row and the whole show of them.
export type Copied = {
  id: number;
  text: string;
  copiedAt: number;
  app: string | null;
  row?: object;
  whole?: object;
  styled?: boolean;
};
const HOUR = 3_600_000;
export const NOW = new Date(2026, 11, 23, 14, 5).getTime();
export const HEIGHT = 385;
export const texts = [
  "金曜の定例は 15 時から\n場所は前と同じ",
  "git fetch origin main",
  "見積の件です",
];
export function copied(id: number, text: string, before = 0): Copied {
  return { id, text, copiedAt: NOW - before, app: "Safari" };
}

// What Rust was asked, and what it has. A test changes what it has.
export const rust = {
  calls: [] as { command: string; args: Record<string, unknown> }[],
  // The history. A test can hold the answers back with `hold`.
  history: [] as Copied[],
  state: "read" as "read" | "reading" | "failed",
  held: new Map<string, Promise<void>>(),
  failing: new Set<string>(),
  apps: [] as string[],
  // Where the files of a clip are now.
  places: new Map<number, ({ name: string; folder: string } | null)[]>(),
};

// Stands in for Rust, before each test.
export function standInForRust() {
  rust.calls = [];
  rust.history = texts.map((text, index) => copied(3 - index, text, index * HOUR));
  rust.state = "read";
  rust.held = new Map();
  rust.failing = new Set();
  rust.apps = ["Numbers", "カレンダー"];
  rust.places = new Map();
  vi.useFakeTimers({ toFake: ["Date", "setTimeout", "clearTimeout"], now: NOW });
  mockIPC(
    async (command, args) => {
      const given = args as { query: string; id: number };
      rust.calls.push({ command, args: args as Record<string, unknown> });
      // What Rust answers is how it was when it was asked.
      const answer = answerOf(command, given);
      await rust.held.get(command);
      if (rust.failing.has(command)) throw new Error(`${command} failed`);
      return answer;
    },
    { shouldMockEvents: true },
  );

  // jsdom lays nothing out: the history is as tall as it gets, and the items 60
  // and 40 more for each listed.
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const items = this.querySelectorAll(".hit-icon").length;
    const height = this.querySelector(".clipboard") ? HEIGHT : 60 + 40 * items;
    return DOMRect.fromRect({ width: 750, height });
  });
}

function answerOf(command: string, { query, id }: { query: string; id: number }) {
  switch (command) {
    case "search_items":
      return {
        hits: rust.apps
          .filter((name) => name.includes(query))
          .map((name) =>
            itemOf({ id: `app:/${name}`, name, icon: `icon://localhost/${name}`, ...alone }),
          ),
        complete: true,
        calculation: { state: "other" },
      };
    case "first_clips":
      return answerClips("");
    case "search_clips":
      return answerClips(query);
    case "read_clip":
      return answerWhole(id, query);
    case "find_files":
      return rust.places.get(id);
    case "delete_clip":
      if (!rust.failing.has(command)) rust.history = rust.history.filter((clip) => clip.id !== id);
      return null;
    case "delete_all_clips":
      rust.history = [];
      return null;
    case "take_clip":
      return null;
    case "item_actions":
      return [];
    case "hotkey_of_item":
      return null;
    case "read_uninstall":
      return { name: "Numbers", icon: "", stage: "asking", runs: false, measured: true, files: [] };
  }
}

function has(text: string, query: string): boolean {
  return query.split(/\s+/).every((word) => text.includes(word));
}

function answerClips(query: string) {
  if (rust.state !== "read") return { state: rust.state };
  const found = rust.history.filter(({ text }) => has(text, query));
  const clips = found.map(({ id, text, copiedAt, row }) => ({
    id,
    copiedAt,
    ...(row ?? { kind: "text", line: text.split("\n")[0] }),
  }));
  return { state: rust.state, clips, total: rust.history.length };
}

function answerWhole(id: number, query: string) {
  const clip = rust.history.find((kept) => kept.id === id);
  if (!clip) return null;
  const start = query === "" ? -1 : clip.text.indexOf(query);
  const marks = start < 0 ? [] : [{ start, end: start + query.length }];
  const { app, styled = false } = clip;
  return { app, styled, ...(clip.whole ?? { kind: "text", text: clip.text, marks }) };
}

export type Picture = { address: string | null; width: number; height: number };

export function picture(id: number | null, width = 1512, height = 982): Picture {
  return { address: id === null ? null : `clipboard://localhost/image/${id}`, width, height };
}

export function images(id: number, ...pictures: Picture[]): Copied {
  return {
    ...copied(id, ""),
    row: { kind: "images", picture: pictures[0], others: pictures.length - 1 },
    whole: { kind: "images", pictures },
  };
}

// Holds back the answers of a command until what it gives is called.
export function hold(command: string): () => Promise<void> {
  let release = () => {};
  rust.held.set(command, new Promise((resolve) => (release = resolve)));
  return async () => {
    rust.held.delete(command);
    await act(async () => release());
    await settle();
  };
}

export async function settle() {
  await pass(0);
}

export async function pass(milliseconds: number) {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(milliseconds);
  });
}

export async function tell(event: string, payload?: unknown) {
  await act(async () => {
    await emit(event, payload);
  });
  await settle();
}

export const turn = (to: "items" | "clipboard" | "uninstall", round: number, back = false) =>
  tell("launcher-turn", { to, round, back });

export async function start() {
  render(<Screens />);
  await settle();
}

// Opens the history as its hotkey does: the page turns to it, then it shows.
export async function openHistory() {
  await start();
  await turn("clipboard", 1);
  await tell("launcher-shown");
}

export function input(): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("combobox");
}

export async function type(text: string) {
  fireEvent.change(input(), { target: { value: text } });
  await settle();
}

export type Key = KeyboardEventInit & { keyCode?: number };

// Presses a key where the keyboard is, and says whether the page let the browser
// act on it.
export async function press(init: Key): Promise<boolean> {
  let left = true;
  await act(async () => {
    left = fireEvent.keyDown(document.activeElement ?? document.body, init);
  });
  await settle();
  return left;
}

export const COMMAND_K = { key: "k", metaKey: true };

export function rows(): (string | null)[] {
  return screen.queryAllByRole("option").map((row) => row.textContent);
}

export function selected(): string | null | undefined {
  return screen.queryByRole("option", { selected: true })?.textContent;
}

export function whole(): string | null | undefined {
  return screen.queryByRole("region", { name: "内容" })?.textContent;
}

export function actions(): (string | undefined)[] {
  return screen.queryAllByRole("menuitem").map(seen);
}

export function callsOf(command: string): Record<string, unknown>[] {
  return rust.calls.filter((call) => call.command === command).map((call) => call.args);
}

// What is shown in the place of the list.
export const said = () => document.querySelector(".nothing")?.textContent ?? "";

export const last = (command: string) => callsOf(command).slice(-1)[0];
