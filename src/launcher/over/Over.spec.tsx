import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { menuRows, screenInput, typeInActions } from "../testing";
import { Over } from "./Over";

import style from "../clipboard/style.css?raw";

type Call = { command: string; args: Record<string, unknown> };
type Copied = { id: number; text: string; styled: boolean };

const NOW = new Date(2026, 11, 24, 21, 5).getTime();

let calls: Call[];
let history: Copied[];
// A test holds the answers to a command back until it lets them go.
let held: Map<string, Promise<void>>;

beforeEach(() => {
  calls = [];
  history = [
    { id: 3, text: "zod-to-json-schema", styled: true },
    { id: 2, text: "git fetch origin main", styled: false },
  ];
  held = new Map();
  vi.useFakeTimers({ toFake: ["Date"], now: NOW });
  mockIPC(
    async (command, args) => {
      const given = args as { query: string; id: number };
      calls.push({ command, args: args as Record<string, unknown> });
      const answer = answerOf(command, given);
      await held.get(command);
      return answer;
    },
    { shouldMockEvents: true },
  );
});

function answerOf(command: string, { query = "", id }: { query?: string; id: number }) {
  switch (command) {
    case "first_clips":
    case "search_clips": {
      const found = history.filter(({ text }) => text.includes(query));
      const clips = found.map(({ id, text }) => ({ id, copiedAt: NOW, kind: "text", line: text }));
      return { state: "read", clips, total: history.length };
    }
    case "read_clip": {
      const clip = history.find((kept) => kept.id === id);
      return clip
        ? { app: "Safari", styled: clip.styled, kind: "text", text: clip.text, marks: [] }
        : null;
    }
    default:
      return undefined;
  }
}

function callsOf(command: string): Call[] {
  return calls.filter((call) => call.command === command);
}

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

async function tell(event: string, payload?: unknown) {
  await act(async () => {
    await emit(event, payload);
  });
  await settle();
}

async function start() {
  render(<Over />);
  await settle();
}

// The history shows over the launcher, as the time `round`.
async function open(round = 7) {
  await start();
  await tell("over-open", round);
  await tell("over-shown");
}

function input(): HTMLInputElement {
  return screenInput();
}

function press(init: KeyboardEventInit): boolean {
  return fireEvent.keyDown(input(), init);
}

const rows = () => screen.queryAllByRole("option", { hidden: true }).map((row) => row.textContent);

test("says that it listens, with nothing of the history in it", async () => {
  await start();

  expect(callsOf("over_ready").length).toBeGreaterThan(0);
  expect(callsOf("first_clips")).toEqual([]);
  expect(document.querySelector(".clipboard")).toBeNull();
});

test("reads the history when it is asked for, and says once it has it", async () => {
  await start();

  await tell("over-open", 7);

  expect(callsOf("first_clips").map((call) => call.args)).toEqual([{ round: 7 }]);
  expect(rows()).toEqual(["zod-to-json-schema", "git fetch origin main"]);
  expect(callsOf("over_opened").map((call) => call.args)).toEqual([{ round: 7 }]);
});

test("keeps the history from assistive technology until it shows", async () => {
  await start();
  await tell("over-open", 7);
  expect(screen.queryAllByRole("option")).toEqual([]);

  await tell("over-shown");

  expect(screen.queryAllByRole("option")).toHaveLength(2);
  expect(document.activeElement).toBe(input());
});

test("pastes the selected clip on Enter", async () => {
  await open();

  press({ key: "Enter" });
  await settle();

  expect(callsOf("take_clip").map((call) => call.args)).toEqual([{ id: 3, how: "paste" }]);
});

test("offers no paste of the text alone, which Shift+Enter does not do either", async () => {
  await open();

  press({ key: "Enter", shiftKey: true });
  await settle();
  await act(async () => void press({ key: "k", metaKey: true }));

  const offered = menuRows().map((item) => item.textContent);
  expect(offered.some((name) => name?.startsWith("貼り付け"))).toBe(true);
  expect(offered.some((name) => name?.startsWith("書式なしで貼り付け"))).toBe(false);
  expect(callsOf("take_clip")).toEqual([]);

  await typeInActions("copy");
  fireEvent.keyDown(document.activeElement!, { key: "Enter" });
  await settle();
  expect(callsOf("take_clip").map(({ args }) => args.how)).toEqual(["copy"]);
  expect(input().value).toBe("");
});

test("asks once to close on Escape, however long it is held", async () => {
  await open();

  press({ key: "Escape" });
  press({ key: "Escape", repeat: true });
  press({ key: "Escape", repeat: true });

  expect(callsOf("close_over")).toHaveLength(1);
});

test("leaves nothing of the history in the page once it closed", async () => {
  await open();
  fireEvent.change(input(), { target: { value: "git" } });
  await settle();

  await tell("over-closed");

  expect(document.querySelector(".clipboard")).toBeNull();
  expect(document.body.textContent).toBe("");
});

test("starts anew the next time, with nothing typed", async () => {
  await open();
  fireEvent.change(input(), { target: { value: "git" } });
  await settle();
  await tell("over-closed");

  await tell("over-open", 8);

  expect(input().value).toBe("");
  expect(rows()).toHaveLength(2);
  expect(callsOf("over_opened").map((call) => call.args.round)).toEqual([7, 8]);
});

test("does not show what was asked for before it closed", async () => {
  await start();
  let release = () => {};
  held.set("first_clips", new Promise<void>((resolve) => (release = resolve)));
  await tell("over-open", 7);

  await tell("over-closed");
  release();
  await settle();

  expect(document.querySelector(".clipboard")).toBeNull();
  expect(callsOf("over_opened")).toEqual([]);
});

test("searches again when the history changes", async () => {
  await open();
  history.unshift({ id: 4, text: "npm view zod", styled: false });

  await tell("over-clips-changed");

  expect(rows()).toEqual(["npm view zod", "zod-to-json-schema", "git fetch origin main"]);
});

test("is a little lighter than the launcher under it in the dark", async () => {
  await open();

  expect(document.querySelector(".clipboard")?.getAttribute("data-into")).toBe("launcher");
  expect(style).toMatch(
    /prefers-color-scheme: dark\) \{[^@]*\.clipboard\[data-into="launcher"\] \{[^}]*\sbackground: rgb\(255 255 255 \/ 7%\);/,
  );
});
