import { expect, test } from "vitest";

import { PART_LINES, partsOf } from "./parts";

const lines = (count: number) =>
  Array.from({ length: count }, (_, index) => `line ${index}\n`).join("");

test("keeps a text that is not long in one part", () => {
  expect(partsOf("", [])).toEqual([{ start: 0, text: "", marks: [], lines: 1 }]);
  expect(partsOf("one\ntwo", [])).toEqual([{ start: 0, text: "one\ntwo", marks: [], lines: 2 }]);
  expect(partsOf(lines(PART_LINES), [])).toHaveLength(1);
});

test("parts a long text at the ends of lines, and loses nothing of it", () => {
  const text = `${lines(PART_LINES * 2)}\r\nlast`;

  const parts = partsOf(text, []);

  expect(parts.map((part) => part.lines)).toEqual([PART_LINES, PART_LINES, 2]);
  expect(parts.map((part) => part.text).join("")).toBe(text);
  expect(parts[0].text.endsWith("\n")).toBe(true);
});

test("counts the marks from the start of the part they are in", () => {
  const text = `${lines(PART_LINES)}found`;
  const start = text.length - "found".length;

  const [first, second] = partsOf(text, [
    { start: 0, end: 4 },
    { start, end: text.length },
  ]);

  expect(first.marks).toEqual([{ start: 0, end: 4 }]);
  expect(second.marks).toEqual([{ start: 0, end: 5 }]);
});
