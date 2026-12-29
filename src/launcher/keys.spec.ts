import { expect, test } from "vitest";

import { ENTER, type Shortcut } from "../shared/keys/shortcuts";
import { isPressed, OPEN_ACTIONS, WITH_COMMAND } from "./keys";

function pressed(key: string, ...held: ("meta" | "shift" | "alt" | "ctrl")[]) {
  const holds = (modifier: (typeof held)[number]) => held.includes(modifier);
  return {
    key,
    metaKey: holds("meta"),
    shiftKey: holds("shift"),
    altKey: holds("alt"),
    ctrlKey: holds("ctrl"),
  };
}

test("tells Enter alone from Enter with Shift and with Command", () => {
  const withShift: Shortcut = { ...ENTER, held: "shift" };
  const by = [pressed("Enter"), pressed("Enter", "shift"), pressed("Enter", "meta")];

  expect(by.map((event) => isPressed(event, ENTER))).toEqual([true, false, false]);
  expect(by.map((event) => isPressed(event, withShift))).toEqual([false, true, false]);
  expect(by.map((event) => isPressed(event, WITH_COMMAND))).toEqual([false, false, true]);
});

test("takes a letter in either case, as Caps Lock changes it", () => {
  expect(isPressed(pressed("k", "meta"), OPEN_ACTIONS)).toBe(true);
  expect(isPressed(pressed("K", "meta"), OPEN_ACTIONS)).toBe(true);
});

test("is another key with Option, Control or Shift held too", () => {
  for (const held of ["alt", "ctrl", "shift"] as const) {
    expect(isPressed(pressed("k", "meta", held), OPEN_ACTIONS)).toBe(false);
  }
  expect(isPressed(pressed("Enter", "alt"), ENTER)).toBe(false);
  expect(isPressed(pressed("Enter", "ctrl"), ENTER)).toBe(false);
});
