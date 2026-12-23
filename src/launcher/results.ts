// What the list shows, and how it changes: with the answer to a search, and as
// it is scrolled and its selection moved. Nothing here draws or asks anything.

import type { Answer, Hit } from "./backend";
import { listed, moved, relisted, scrolled, type View } from "./list";

// The items listed, which query they answer, whether every kind of item had
// been listed, and the list as it is seen: which item is selected and how far
// the list is scrolled. `picked` is set once the user did something with the
// selected item that left it in the list.
export type Results = Answer & { query: string; view: View; picked?: boolean };

// The answer to `query` as a new list: its first item is selected, and it
// starts at the top.
export function fresh(query: string, answer: Answer): Results {
  return { ...answer, query, view: listed(answer.hits.length) };
}

// The answer to `query` in the place of what is listed. The list starts over
// when the text is new to it or the item a key had selected is gone. Otherwise
// it stays where it is, wherever a scroll by hand left it. A selection moved off
// the first item stays on that item, and so does one that was picked. One nobody
// touched stays on the first row, whichever item is there now, as when an item
// opened from the launcher is recorded as used and the order changes.
export function answered(current: Results, query: string, answer: Answer): Results {
  const { view, picked } = current;
  const id = picked || view.selected > 0 ? current.hits[view.selected]?.id : undefined;
  const selected = id === undefined ? 0 : answer.hits.findIndex((hit) => hit.id === id);
  if (current.query !== query || selected < 0) return fresh(query, answer);

  return { ...answer, query, picked, view: relisted(view, answer.hits.length, selected) };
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
// text, nothing was looked for, and until every kind has been listed, what was typed
// may be among those to come.
export function findsNothing({ query, hits, complete }: Results): boolean {
  return query !== "" && hits.length === 0 && complete;
}

export function selectedHit(results: Results): Hit | undefined {
  return results.hits[results.view.selected];
}
