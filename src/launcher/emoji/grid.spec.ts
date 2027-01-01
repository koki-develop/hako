import { expect, test } from "vitest";

import {
  drawn,
  type Group,
  hasMore,
  laidOut,
  LIST_HEIGHT,
  rowOf,
  seen,
  started,
  type Step,
  type View,
} from "./grid";

const LEFT: Step = { by: -1 };
const RIGHT: Step = { by: 1 };
const UP: Step = { by: -1, rows: true };
const DOWN: Step = { by: 1, rows: true };

const headed = (...counts: number[]): Group[] => counts.map((count) => ({ headed: true, count }));

// The view after the steps, one after another, with the list scrolled where it put itself.
function after(view: View, ...steps: Step[]): View {
  return steps.reduce((before, step) => seen({ view: before }, before.top, step).view, view);
}

const times = (count: number, step: Step) => Array.from({ length: count }, () => step);

test("each group starts with its heading and a row of its own", () => {
  const { rows, count, height } = laidOut(headed(14, 3));
  expect(count).toBe(17);
  expect(rows).toEqual([
    { group: 0, from: 0, at: 0, count: 12, top: 30, shown: 6 },
    { group: 0, from: 12, at: 12, count: 2, top: 90, shown: 90 },
    { group: 1, from: 14, at: 0, count: 3, top: 186, shown: 162 },
  ]);
  expect(height).toBe(252);
});

test("a group without a heading starts at the top", () => {
  expect(laidOut([{ headed: false, count: 1 }]).rows[0].top).toBe(6);
});

test("the arrows to the sides go on over the ends of the rows and of the groups", () => {
  const start = started(laidOut(headed(14, 3)));
  expect(after(start, LEFT).selected).toBe(0);
  expect(after(start, ...times(12, RIGHT)).selected).toBe(12);
  expect(after(start, ...times(14, RIGHT)).selected).toBe(14);
  expect(after(start, ...times(14, RIGHT), LEFT).selected).toBe(13);
  expect(after(start, ...times(99, RIGHT)).selected).toBe(16);
});

test("the arrows up and down keep to the column, also through a row that is too short for it", () => {
  const start = after(started(laidOut(headed(14, 24))), ...times(7, RIGHT));
  expect(start.selected).toBe(7);
  expect(after(start, DOWN).selected).toBe(13);
  expect(after(start, DOWN, DOWN).selected).toBe(14 + 7);
  expect(after(start, DOWN, DOWN, UP, UP).selected).toBe(7);
  // A step to the side chooses another column.
  expect(after(start, DOWN, LEFT, UP).selected).toBe(0);
});

test("the arrows up and down stay at the first row and the last", () => {
  const start = after(started(laidOut(headed(14, 3))), RIGHT);
  expect(after(start, UP).selected).toBe(1);
  expect(after(start, ...times(9, DOWN)).selected).toBe(15);
  expect(after(start, { by: 4, rows: true }).selected).toBe(15);
});

test("a list without any emoji takes every step", () => {
  const none = started(laidOut([]));
  expect(after(none, DOWN, RIGHT)).toEqual(none);
  expect(drawn(none)).toEqual([]);
  expect(hasMore(none)).toBe(false);
});

test("scrolls as little as shows the whole of the selected row above the fainter end", () => {
  const start = started(laidOut(headed(120)));
  const sight = after(start, ...times(3, DOWN));
  // The fourth row ends at 270, and the last 32 of 286 are fainter.
  expect(sight.top).toBe(16);
  expect(sight.placed).toEqual({ top: 16 });
  expect(after(sight, UP).top).toBe(16);
});

test("the first row of a group comes in sight with its heading, and the first of all with the top", () => {
  const start = started(laidOut(headed(60, 60)));
  const end = after(start, ...times(99, DOWN));
  const second = after(end, ...times(4, UP));
  const row = second.layout.rows[rowOf(second.layout, second.selected)];
  expect(row.group).toBe(1);
  expect(second.top).toBe(row.shown);
  expect(after(end, ...times(99, UP)).top).toBe(0);
});

test("has more below until it is at its end", () => {
  const start = started(laidOut(headed(120)));
  expect(hasMore(start)).toBe(true);
  const end = after(start, ...times(99, DOWN));
  expect(hasMore(end)).toBe(false);
  expect(end.top).toBe(end.layout.height - LIST_HEIGHT);
});

test("follows a scroll by hand, and comes back to the selected one with the next step", () => {
  const start = started(laidOut(headed(600)));
  const scrolled = seen({ view: start }, 1000).view;
  expect(scrolled).toMatchObject({ top: 1000, selected: 0, placed: start.placed });
  // A list that bounces reports places beyond its ends.
  expect(seen({ view: start }, -40).view).toBe(start);
  const stepped = seen({ view: scrolled }, 1000, RIGHT).view;
  expect(stepped).toMatchObject({ top: 0, selected: 1 });
});

test("draws the rows near the window and the selected one, and no more", () => {
  const start = started(laidOut(headed(2400)));
  expect(drawn(start).length).toBeLessThan(12);
  const scrolled = seen({ view: start }, 6000).view;
  const rows = drawn(scrolled);
  expect(rows[0].from).toBe(0);
  expect(rows.length).toBeLessThan(20);
  const inSight = rows.filter(({ top }) => top + 60 > 6000 && top < 6000 + LIST_HEIGHT);
  expect(inSight.length).toBeGreaterThanOrEqual(5);
});
