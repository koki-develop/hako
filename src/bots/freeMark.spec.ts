import { expect, test } from "vitest";

import { freeMark } from "./freeMark";

test("gives a new Bot the first mark that no Bot has", () => {
  expect(freeMark([])).toBe(0);
  expect(freeMark([0, 1, 2])).toBe(3);
  // The Bot that had it is gone.
  expect(freeMark([0, 2, 3])).toBe(1);
});

test("gives the first mark that the fewest Bots have once each has one", () => {
  const each = Array.from({ length: 12 }, (_, mark) => mark);
  expect(freeMark(each)).toBe(0);
  expect(freeMark([...each, 0, 1, 3])).toBe(2);
});

test("counts a number from before there were twelve as the picture it has", () => {
  expect(freeMark([12, 13])).toBe(2);
});
