// Takes a long text apart, so that the page lays out only what is near its window
// of it. Nothing here draws.

import type { WholeClip } from "../backend";

// How many lines are drawn together: a few times more than fit in the window.
export const PART_LINES = 50;

// `start` is where in the whole text the part is.
export type Part = { start: number; text: string; marks: WholeClip["marks"]; lines: number };

// The text in parts of whole lines, each with the marks in it, counted from its
// start. A mark is a word or two, so it is in one line.
export function partsOf(text: string, marks: WholeClip["marks"]): Part[] {
  const parts: Part[] = [];
  let start = 0;
  let next = 0;
  do {
    let end = start;
    let lines = 0;
    while (lines < PART_LINES && (end < text.length || lines === 0)) {
      const lineEnd = text.indexOf("\n", end);
      end = lineEnd < 0 ? text.length : lineEnd + 1;
      lines++;
    }
    const from = next;
    while (next < marks.length && marks[next].start < end) next++;
    parts.push({
      start,
      text: text.slice(start, end),
      marks: marks
        .slice(from, next)
        .map((mark) => ({ start: mark.start - start, end: mark.end - start })),
      lines,
    });
    start = end;
  } while (start < text.length);
  return parts;
}
