import { expect, test } from "vitest";

import { LONG_LINE, PART_LINES, type Part, partsOf } from "./parts";

const lines = (count: number) =>
  Array.from({ length: count }, (_, index) => `line ${index}\n`).join("");

const joined = (parts: Part[]) => parts.map(({ text }) => text).join("");

// The marked letters of each part.
const marked = (parts: Part[]) =>
  parts.map(({ text, marks }) => marks.map(({ start, end }) => text.slice(start, end)));

test("keeps a text that is not long in one part", () => {
  expect(partsOf("", [])).toEqual([{ start: 0, text: "", marks: [], lines: 1 }]);
  expect(partsOf("one\n\ntwo", [])).toEqual([
    { start: 0, text: "one\n\ntwo", marks: [], lines: 3 },
  ]);
  expect(partsOf(lines(PART_LINES), [])).toHaveLength(1);
});

test("parts a long text at the ends of lines, and loses nothing of it", () => {
  const text = `${lines(PART_LINES * 2)}\r\nlast`;

  const parts = partsOf(text, []);

  expect(parts.map((part) => part.lines)).toEqual([PART_LINES, PART_LINES, 2]);
  expect(joined(parts)).toBe(text);
  expect(parts.map(({ start }) => text.slice(start, start + 7))).toEqual([
    "line 0\n",
    "line 50",
    "\r\nlast",
  ]);
});

test("counts a line that is broken to fit as more than one", () => {
  const paragraph = `${"あ".repeat(999)}\n`;

  const parts = partsOf(paragraph.repeat(4), []);

  expect(parts.map((part) => part.text)).toEqual([paragraph.repeat(2), paragraph.repeat(2)]);
});

test("takes a very long line apart between words", () => {
  const text = "word 言葉 👨‍👩‍👧 ".repeat(LONG_LINE / 4);

  const parts = partsOf(text, []);

  expect(joined(parts)).toBe(text);
  expect(parts.length).toBeGreaterThan(2);
  for (const part of parts.slice(1)) {
    expect(part.text).toMatch(/^(word|言葉|👨‍👩‍👧| )/u);
  }
});

test("takes a very long line apart also when it has no words", () => {
  const text = "A1b2".repeat(LONG_LINE);

  const parts = partsOf(text, []);

  expect(joined(parts)).toBe(text);
  expect(Math.max(...parts.map((part) => part.text.length))).toBeLessThanOrEqual(LONG_LINE);
});

test("counts the marks from the start of the part they are in", () => {
  const text = `${lines(PART_LINES)}found`;
  const start = text.length - "found".length;

  const parts = partsOf(text, [
    { start: 0, end: 4 },
    { start, end: text.length },
  ]);

  expect(marked(parts)).toEqual([["line"], ["found"]]);
});

test("marks both sides of where a very long line is taken apart", () => {
  const text = "a".repeat(LONG_LINE * 2);

  const parts = partsOf(text, [{ start: 0, end: text.length }]);

  expect(marked(parts)).toEqual(parts.map((part) => [part.text]));
  expect(parts.map(({ marks }) => marks)).toEqual(
    parts.map((part) => [{ start: 0, end: part.text.length }]),
  );
});
