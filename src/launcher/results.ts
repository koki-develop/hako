// What the list shows, and how it changes: with the answer to a search, and as
// it is scrolled and its selection moved. Nothing here draws or asks anything.

import type { Answer, Hit } from "./backend";
import { listed, moved, relisted, scrolled, type View } from "./list";

// What a row of the list stands for, under an id no other row has: an item, or what
// the text comes to as a calculation. The id of that is made of the answer, as
// assistive technology hears of an answer that changed only as another row.
export type Entry = { id: string } & (
  | { kind: "item"; hit: Hit }
  | { kind: "answer"; shown: string; copied: string }
);

// What is listed, which query it answers, whether every kind of item had been
// listed, whether the query is a calculation not typed to its end, and the list as
// it is seen: which row is selected and how far the list is scrolled. `picked` is set
// once the user did something with the selected row that left it in the list.
export type Results = {
  entries: Entry[];
  query: string;
  complete: boolean;
  unfinished: boolean;
  view: View;
  picked?: boolean;
};

// The rows of an answer: what a calculation comes to is above the items.
function entriesOf({ hits, calculation }: Answer): Entry[] {
  const items = hits.map((hit): Entry => ({ id: `item-${hit.id}`, kind: "item", hit }));
  if (calculation.state !== "answer") return items;

  const { shown, copied } = calculation;
  return [{ id: `answer-${shown}`, kind: "answer", shown, copied }, ...items];
}

// The answer to `query` as a new list: its first row is selected, and it starts at
// the top.
export function fresh(query: string, answer: Answer): Results {
  const entries = entriesOf(answer);
  return {
    entries,
    query,
    complete: answer.complete,
    unfinished: answer.calculation.state === "unfinished",
    view: listed(entries.length),
  };
}

// The answer to `query` in the place of what is listed. The list starts over
// when the text is new to it or the row a key had selected is gone. Otherwise
// it stays where it is, wherever a scroll by hand left it. A selection moved off
// the first row stays on what it is on, and so does one that was picked. One nobody
// touched stays on the first row, whatever is there now, as when an item opened from
// the launcher is recorded as used and the order changes.
export function answered(current: Results, query: string, answer: Answer): Results {
  const { view, picked } = current;
  const next = fresh(query, answer);
  const id = picked || view.selected > 0 ? selectedEntry(current)?.id : undefined;
  const selected = id === undefined ? 0 : next.entries.findIndex((entry) => entry.id === id);
  if (current.query !== query || selected < 0) return next;

  return { ...next, picked, view: relisted(view, next.entries.length, selected) };
}

// Follows the list scrolled to `top`, then, with a step, moves the selection by
// that many rows.
export function seen<Shown extends { view: View }>(
  current: Shown,
  top: number,
  step?: number,
): Shown {
  const followed = scrolled(current.view, top);
  const view = step === undefined ? followed : moved(followed, step);
  return view === current.view ? current : { ...current, view };
}

// Whether the text typed finds nothing, whatever kinds of items there are. With no
// text, nothing was looked for. Until every kind has been listed, what was typed may
// be among those to come, and a calculation may find its answer yet.
export function findsNothing({ query, entries, complete, unfinished }: Results): boolean {
  return query !== "" && entries.length === 0 && complete && !unfinished;
}

// What Enter does with an entry, in a word.
export function enterOn(entry: Entry): string {
  if (entry.kind === "answer") return "コピー";
  if (entry.hit.lacksPermission) return "許可を設定";
  return entry.hit.opens ? "開く" : "実行";
}

export function selectedEntry({ entries, view }: Results): Entry | undefined {
  return entries[view.selected];
}
