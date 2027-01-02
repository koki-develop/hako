import { expect, test } from "vitest";

import {
  drawn,
  listed,
  moved,
  PADDING_TOP,
  placeOfActions,
  relisted,
  ROW_HEIGHT,
  scrolled,
  seen,
  type View,
} from "./list";

// Moves the selection one row at a time, as held keys do.
function movedBy(view: View, steps: number): View {
  let next = view;
  for (let i = 0; i < Math.abs(steps); i++) next = moved(next, Math.sign(steps));
  return next;
}

test("starts a list at its first row, at the top", () => {
  expect(listed(30)).toMatchObject({ count: 30, selected: 0, top: 0, placed: { top: 0 } });
});

test("keeps the list where it is while the selection moves inside the window", () => {
  const start = listed(30);

  const view = movedBy(start, 6);

  expect(view).toMatchObject({ selected: 6, top: 0 });
  expect(view.placed).toBe(start.placed);
});

test("puts the selected row at the bottom of the window when it moves past it", () => {
  const view = movedBy(listed(30), 7);

  expect(view).toMatchObject({ selected: 7, top: 40, placed: { top: 40 } });
});

test("puts the selected row at the top of the window when it moves past it", () => {
  const bottom = movedBy(listed(30), 29);
  expect(bottom).toMatchObject({ selected: 29, top: 920 });

  const view = movedBy(bottom, -8);

  expect(view).toMatchObject({ selected: 21, top: 840, placed: { top: 840 } });
});

test("stops the selection at the first and the last row", () => {
  const start = listed(30);
  expect(moved(start, -1)).toBe(start);

  const end = movedBy(start, 29);
  expect(moved(end, 1)).toBe(end);
});

test("never scrolls a list that fits the window", () => {
  expect(movedBy(listed(7), 6)).toMatchObject({ selected: 6, top: 0 });
  expect(scrolled(listed(7), 50).top).toBe(0);
});

test("scrolls a list one row longer than the window by one row", () => {
  expect(movedBy(listed(8), 7)).toMatchObject({ selected: 7, top: 40 });
  expect(scrolled(listed(8), 500).top).toBe(40);
});

test("keeps the selection at the only row, and at nothing when there are no rows", () => {
  const one = listed(1);
  expect(moved(one, 1)).toBe(one);
  expect(moved(one, -1)).toBe(one);

  const none = listed(0);
  expect(moved(none, 1)).toBe(none);
  expect(none).toMatchObject({ count: 0, selected: 0, top: 0 });
});

test("follows a scroll by hand without moving the selection or placing the list", () => {
  const start = movedBy(listed(30), 3);

  const view = scrolled(start, 400);

  expect(view).toMatchObject({ selected: 3, top: 400 });
  expect(view.placed).toBe(start.placed);
});

test("takes a scroll by hand between rows as it is", () => {
  expect(scrolled(listed(30), 57).top).toBe(57);
});

test("keeps a scroll by hand inside the list while the list bounces at its ends", () => {
  expect(scrolled(listed(30), -24).top).toBe(0);
  expect(scrolled(listed(30), 952).top).toBe(920);
});

test("answers a scroll to where the list already is with the same list", () => {
  const view = scrolled(listed(30), 400);

  expect(scrolled(view, 400)).toBe(view);
  expect(scrolled(listed(30), -24)).toEqual(listed(30));
});

test("brings the selection back into the window on the next move after a scroll by hand", () => {
  const above = scrolled(listed(30), 400);
  expect(moved(above, 1)).toMatchObject({ selected: 1, top: 40, placed: { top: 40 } });

  const below = scrolled(movedBy(listed(30), 20), 0);
  expect(moved(below, 1)).toMatchObject({ selected: 21, top: 600, placed: { top: 600 } });
});

test("leaves a scroll between rows alone while the selected row is whole", () => {
  const view = scrolled(movedBy(listed(30), 1), 57);

  const next = moved(view, 1);

  expect(next).toMatchObject({ selected: 2, top: 57 });
  expect(next.placed).toBe(view.placed);
});

test("shows the whole of a selected row that a scroll by hand left cut off", () => {
  const view = scrolled(movedBy(listed(30), 2), 57);

  expect(moved(view, -1)).toMatchObject({ selected: 1, top: 40, placed: { top: 40 } });
});

test("brings back the first row when the selection cannot move further up", () => {
  const view = scrolled(listed(30), 400);

  expect(moved(view, -1)).toMatchObject({ selected: 0, top: 0, placed: { top: 0 } });
});

test("keeps the list where it is when it is listed again with the selection kept", () => {
  const view = scrolled(movedBy(listed(30), 12), 300);

  const again = relisted(view, 31, 13);

  expect(again).toMatchObject({ count: 31, selected: 13, top: 300 });
  expect(again.placed).toBe(view.placed);
});

test("does not jump to a selection a scroll by hand left behind when listed again", () => {
  const view = scrolled(listed(30), 600);

  expect(relisted(view, 30, 0)).toMatchObject({ selected: 0, top: 600 });
});

test("pulls the list up when it is listed again shorter than where it was", () => {
  const view = movedBy(listed(30), 29);

  const again = relisted(view, 20, 5);

  expect(again).toMatchObject({ count: 20, selected: 5, top: 520 });
  expect(again.placed).toBe(view.placed);
});

// The rows from `first` to before `last`, one after the other.
function run(first: number, last: number): number[] {
  return Array.from({ length: last - first }, (_, index) => first + index);
}

test("changes nothing of what is shown when the list is where it was", () => {
  const current = seen({ view: listed(30) }, 400);

  expect(current.view.top).toBe(400);
  expect(seen(current, 400)).toBe(current);
});

test("follows a scroll by hand before it moves the selection", () => {
  const { view } = seen({ view: listed(30) }, 400, 1);

  // The second row is above the window, so the list goes up to it.
  expect(view).toMatchObject({ selected: 1, top: 40, placed: { top: 40 } });
});

function indexes(view: View): number[] {
  return drawn(view).rows.map((row) => row.index);
}

// Where the page puts the top of each row drawn, and how tall the list comes
// out: the space above the first row, then each gap and each row in turn.
function laidOut(view: View): { tops: Map<number, number>; height: number } {
  const { rows, after } = drawn(view);
  const tops = new Map<number, number>();
  let y = PADDING_TOP;
  for (const { index, gap } of rows) {
    y += gap;
    tops.set(index, y);
    y += ROW_HEIGHT;
  }
  return { tops, height: y + after };
}

test("draws the rows in the window and a windowful beyond each edge", () => {
  expect(indexes(listed(30))).toEqual(run(0, 14));
  expect(indexes(scrolled(movedBy(listed(30), 10), 400))).toEqual(run(2, 24));
  expect(indexes(scrolled(movedBy(listed(30), 20), 920))).toEqual(run(15, 30));
});

test("draws the rows a scroll between rows shows", () => {
  expect(indexes(scrolled(listed(30), 57))).toEqual(run(0, 16));
});

test("draws the selected row too, however far a scroll by hand leaves it", () => {
  expect(indexes(scrolled(movedBy(listed(30), 1), 920))).toEqual([1, ...run(15, 30)]);
  expect(indexes(scrolled(movedBy(listed(30), 29), 0))).toEqual([...run(0, 14), 29]);
  // The first row past the ones drawn anyway.
  expect(indexes(scrolled(movedBy(listed(30), 14), 0))).toEqual(run(0, 15));
});

test("draws every row of a short list, and none of an empty one", () => {
  expect(indexes(listed(9))).toEqual(run(0, 9));
  expect(indexes(listed(0))).toEqual([]);
});

test.each([
  { name: "at the top", view: listed(30) },
  {
    name: "with the selected row among the rows drawn",
    view: scrolled(movedBy(listed(30), 10), 400),
  },
  { name: "with the selected row far above", view: scrolled(movedBy(listed(30), 1), 920) },
  { name: "with the selected row just above", view: scrolled(movedBy(listed(30), 14), 920) },
  { name: "with the selected row just below", view: scrolled(movedBy(listed(30), 14), 0) },
  { name: "with the selected row far below", view: scrolled(movedBy(listed(30), 29), 0) },
  { name: "with fewer rows than the window", view: listed(3) },
  { name: "with no rows", view: listed(0) },
])("leaves room for the rows it does not draw, $name", ({ view }) => {
  const { tops, height } = laidOut(view);

  for (const [index, top] of tops) expect(top).toBe(6 + index * 40);
  expect(height).toBe(6 + view.count * 40);
});

test("has room for the actions over a list of seven rows or more, and has them below a shorter one", () => {
  expect([1, 5, 6, 7, 8, 30].map((count) => placeOfActions(listed(count)))).toEqual([
    "below",
    "below",
    "below",
    "over",
    "over",
    "over",
  ]);
});
