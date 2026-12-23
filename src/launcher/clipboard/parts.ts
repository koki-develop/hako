// Takes a long text apart, so that the page lays out only what is near its window
// of it. Nothing here draws.

import type { Mark } from "../backend";

// About how many letters fit in a line of the window.
const FIT = 40;
// About how many lines a part has as they are broken to fit: a few times more than
// the window shows.
export const PART_LINES = 50;
// A line longer than this is taken apart too, though it ends early where it is.
// Text without ends of lines, as code made small has, can be a megabyte.
export const LONG_LINE = 10_000;
// How far before that place a word can start for it to go there.
const WORD = 50;

// `start` is where in the whole text the part is, and `lines` about how many it
// takes.
export type Part = { start: number; text: string; marks: Mark[]; lines: number };

// The text in parts of whole lines, each with the marks in it, counted from its
// start.
export function partsOf(text: string, marks: Mark[]): Part[] {
  const parts: Part[] = [];
  let start = 0;
  let mark = 0;
  do {
    let end = start;
    let lines = 0;
    do {
      const next = lineEnd(text, end);
      const taken = Math.max(Math.ceil((next - end) / FIT), 1);
      if (end > start && lines + taken > PART_LINES) break;
      end = next;
      lines += taken;
    } while (end < text.length);

    const inPart: Mark[] = [];
    for (; mark < marks.length && marks[mark].start < end; mark++) {
      const { start: from, end: to } = marks[mark];
      inPart.push({ start: Math.max(from, start) - start, end: Math.min(to, end) - start });
      // The rest of it is in the next part.
      if (to > end) break;
    }
    parts.push({ start, text: text.slice(start, end), marks: inPart, lines });
    start = end;
  } while (start < text.length);
  return parts;
}

const words = new Intl.Segmenter(undefined, { granularity: "word" });

// Where the line that starts at `from` ends, or the piece of it when it is long.
function lineEnd(text: string, from: number): number {
  // Not further than that: a text can be one line of many megabytes.
  const newline = text.slice(from, from + LONG_LINE).indexOf("\n");
  if (newline >= 0) return from + newline + 1;
  if (text.length - from <= LONG_LINE) return text.length;
  const around = from + LONG_LINE - WORD;
  const word = words.segment(text.slice(around, around + 2 * WORD)).containing(WORD);
  return around + (word?.index ?? WORD);
}
