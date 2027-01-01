// The emoji in rows, each group of them under its heading: where each row is, which emoji
// is selected, how far the list is scrolled, and which rows are worth drawing. Nothing here
// knows what an emoji is. `list.ts` does the same for a list of rows.

// How many are in a row: the middle of the first is then about where the text typed starts.
export const COLUMNS = 12;
// As high as a place in a row is wide, so that every arrow goes as far.
export const ROW_HEIGHT = 60;
export const HEADING_HEIGHT = 24;
// Above a heading, so that it is nearer to what it is for than to what is before it.
const GAP = 12;
// Before the first row or heading, and after the last.
const PADDING = 6;
// How high the window of the list is: what the history has, without the line at the bottom.
export const LIST_HEIGHT = 286;
// How much of its end is drawn fainter while there is more below.
export const FADE = 32;

// A group of `count` emoji, with a heading or without.
export type Group = { headed: boolean; count: number };

// A row: the group it is in, which emoji it starts with, counted over all groups (`from`)
// and in its own (`at`), and how many it has. `shown` is where what belongs to it starts, which is the heading when it is
// the first of its group.
export type Row = {
  group: number;
  from: number;
  at: number;
  count: number;
  top: number;
  shown: number;
};

export type Layout = {
  // How many emoji there are.
  count: number;
  rows: Row[];
  height: number;
};

export function laidOut(groups: readonly Group[]): Layout {
  const rows: Row[] = [];
  let top = PADDING;
  let from = 0;
  groups.forEach(({ headed, count }, group) => {
    if (group > 0) top += GAP;
    let shown = top;
    if (headed) top += HEADING_HEIGHT;
    for (let left = count; left > 0; left -= COLUMNS) {
      const inRow = Math.min(left, COLUMNS);
      rows.push({ group, from, at: count - left, count: inRow, top, shown });
      from += inRow;
      top += ROW_HEIGHT;
      shown = top;
    }
  });
  return { count: from, rows, height: top + PADDING };
}

export type View = {
  layout: Layout;
  selected: number;
  // The column the selection goes up and down in. It is another than that of the selected
  // one where the row is too short for it.
  column: number;
  // How far the list is scrolled, in pixels.
  top: number;
  // Where the list last put itself, as in `list.ts`.
  placed: { top: number };
};

// A step of the selection: to the sides, over the ends of the rows, or up and down.
export type Step = { by: number; rows?: boolean };

// How many rows are in sight at once, which is how far a page goes.
export const PAGE = Math.floor(LIST_HEIGHT / ROW_HEIGHT);

// A new list: its first emoji is selected, and it starts at the top.
export function started(layout: Layout): View {
  return { layout, selected: 0, column: 0, top: 0, placed: { top: 0 } };
}

// The row that the emoji is in.
export function rowOf({ rows }: Layout, emoji: number): number {
  return rows.findIndex(({ from, count }) => emoji < from + count);
}

function moved(view: View, { by, rows: inRows = false }: Step): View {
  const { layout, selected } = view;
  if (layout.count === 0) return view;
  if (!inRows) {
    const next = clamp(selected + by, 0, layout.count - 1);
    const { from } = layout.rows[rowOf(layout, next)];
    return inSight({ ...view, selected: next, column: next - from });
  }
  const { from, count } =
    layout.rows[clamp(rowOf(layout, selected) + by, 0, layout.rows.length - 1)];
  return inSight({ ...view, selected: from + Math.min(view.column, count - 1) });
}

// Scrolls as little as shows the whole of the selected row, its heading and nothing of it in
// the fainter end.
function inSight(view: View): View {
  const { layout, top } = view;
  const { shown, top: rowTop } = layout.rows[rowOf(layout, view.selected)];
  const isFirst = shown === PADDING;
  const highest = isFirst ? 0 : shown;
  const lowest = rowTop + ROW_HEIGHT + FADE - LIST_HEIGHT;
  const next = clamp(Math.min(Math.max(top, lowest), highest), 0, farthest(layout));
  return next === top ? view : { ...view, top: next, placed: { top: next } };
}

// How far the list scrolls.
function farthest({ height }: Layout): number {
  return Math.max(height - LIST_HEIGHT, 0);
}

// What a screen shows, with its list scrolled to `top` by hand and then, with a step, the
// selection moved. A list that bounces at its ends reports places beyond them.
export function seen<Shown extends { view: View }>(
  current: Shown,
  top: number,
  step?: Step,
): Shown {
  const before = current.view;
  const at = clamp(top, 0, farthest(before.layout));
  const followed = at === before.top ? before : { ...before, top: at };
  const view = step ? moved(followed, step) : followed;
  return view === before ? current : { ...current, view };
}

// Whether there is more below what is in sight.
export function hasMore({ layout, top }: View): boolean {
  return top < farthest(layout);
}

// The rows near the window, and that of the selected emoji however far a scroll by hand left
// it: Enter still takes it, and the input still points assistive technology at it.
export function drawn({ layout, selected, top }: View): Row[] {
  const own = rowOf(layout, selected);
  return layout.rows.filter(
    ({ shown, top: rowTop }, index) =>
      index === own || (rowTop + ROW_HEIGHT > top - LIST_HEIGHT && shown < top + 2 * LIST_HEIGHT),
  );
}

function clamp(value: number, least: number, most: number): number {
  return Math.min(Math.max(value, least), most);
}
