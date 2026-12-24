// A list longer than the window that shows it: which row is selected, how far
// the list is scrolled, and which rows are worth drawing. The rows are all one
// height and the window shows seven of them. Nothing here knows what a row is.

export const ROW_HEIGHT = 40;
const MAX_ROWS = 7;
// The space above the first row.
export const PADDING_TOP = 6;
// The tallest the list is on screen.
export const MAX_HEIGHT = PADDING_TOP + MAX_ROWS * ROW_HEIGHT;
// With as many rows as this or more, the list leaves room for the actions over it, which are 204
// high at most (actions.css).
const ROWS_UNDER_ACTIONS = 6;
// How many rows are drawn beyond each edge of the window, so that a scroll
// finds them already there. The selected row is drawn wherever it is.
const OVERSCAN = MAX_ROWS;

export type View = {
  count: number;
  selected: number;
  // How far the list is scrolled, in pixels.
  top: number;
  // Where the list last put itself. It is a new object each time the list
  // does, and that is when the page scrolls there. A scroll by hand is only
  // followed, so it never makes one.
  placed: { top: number };
};

// The rows to draw, and the space that stands in for the rest: `gap` before each
// row for the ones skipped since the row drawn before it, and `after` below the
// last.
export type Drawn = { rows: { index: number; gap: number }[]; after: number };

// A new list: its first row is selected, and it starts at the top.
export function listed(count: number): View {
  return { count, selected: 0, top: 0, placed: { top: 0 } };
}

// The same list with its rows replaced, and the row selected before found
// again at `selected`. It stays where it is, as far as its new length allows.
export function relisted(view: View, count: number, selected: number): View {
  return { ...view, count, selected, top: Math.min(view.top, maxTop(count)) };
}

// The same, for a list whose selected row is to stay in sight when it was: rows
// can come in above it.
export function relistedInSight(view: View, count: number, selected: number): View {
  const next = relisted(view, count, selected);
  return moved(view, 0) === view ? moved(next, 0) : next;
}

// Follows a scroll by hand. A list that bounces at its ends reports places
// beyond them.
export function scrolled(view: View, top: number): View {
  const next = Math.min(Math.max(top, 0), maxTop(view.count));
  return next === view.top ? view : { ...view, top: next };
}

// Moves the selection by `step` rows, and scrolls as little as shows the whole
// of the selected row, wherever a scroll by hand left the list.
export function moved(view: View, step: number): View {
  const selected = Math.min(Math.max(view.selected + step, 0), Math.max(view.count - 1, 0));
  // The first row of the window keeps the list's padding above it.
  const lowest = (selected - (MAX_ROWS - 1)) * ROW_HEIGHT;
  const highest = selected * ROW_HEIGHT;
  const top = Math.min(Math.max(view.top, lowest), highest);
  if (selected === view.selected && top === view.top) return view;

  return { ...view, selected, top, placed: top === view.top ? view.placed : { top } };
}

// What a screen shows, with its list scrolled to `top` by hand and then, with a step,
// the selection moved by that many rows.
export function seen<Shown extends { view: View }>(
  current: Shown,
  top: number,
  step?: number,
): Shown {
  const followed = scrolled(current.view, top);
  const view = step === undefined ? followed : moved(followed, step);
  return view === current.view ? current : { ...current, view };
}

// The rows near the window, and the selected one however far a scroll by hand
// left it: Enter still opens it, and the input still points assistive
// technology at it, which takes a row that is in the page.
export function drawn(view: View): Drawn {
  const above = Math.floor((view.top - PADDING_TOP) / ROW_HEIGHT);
  const below = Math.ceil((view.top + MAX_HEIGHT - PADDING_TOP) / ROW_HEIGHT);
  const first = Math.max(above - OVERSCAN, 0);
  const last = Math.min(below + OVERSCAN, view.count);

  const indexes: number[] = [];
  if (view.selected < first) indexes.push(view.selected);
  for (let index = first; index < last; index++) indexes.push(index);
  if (view.selected >= last && view.selected < view.count) indexes.push(view.selected);

  // The row after the last one drawn so far.
  let next = 0;
  const rows = indexes.map((index) => {
    const gap = (index - next) * ROW_HEIGHT;
    next = index + 1;
    return { index, gap };
  });

  return { rows, after: (view.count - next) * ROW_HEIGHT };
}

// Where the actions show: over the end of the list, or below the launcher when they have no
// room there, so that the launcher stays as tall as it is.
export function placeOfActions({ count }: View): "over" | "below" {
  return count >= ROWS_UNDER_ACTIONS ? "over" : "below";
}

// How far a list of `count` rows scrolls.
function maxTop(count: number): number {
  return Math.max(count - MAX_ROWS, 0) * ROW_HEIGHT;
}
