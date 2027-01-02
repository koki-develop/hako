// Which of the actions what is typed finds, and which comes first. It is done in the page, so that
// Enter never does the first of an older text.

import { folded } from "../shared/page/folded";
import type { Action } from "./ActionRow";

// What several screens have actions for is found by these besides its name.
export const COPY = ["Copy"];
export const PASTE = ["はりつけ", "Paste"];

// How close a name comes, the closest first: the whole of it, its start, the start of a word in
// it, anywhere in it, and its letters in their order with others between them.
const CLOSEST = 5;
const NONE = 0;

// The places of the actions found, the closest first, and as they are listed among those as close.
// With nothing typed, all of them.
export function matching(actions: Action[], typed: string): number[] {
  const text = withoutDots(typed).trim();
  const places = actions.map((_, index) => index);
  if (text === "") return places;
  const close = actions.map(({ name, also = [] }) =>
    Math.max(...[name, ...also].map((name) => closeness(withoutDots(name), text))),
  );
  return places.filter((at) => close[at] > NONE).sort((a, b) => close[b] - close[a] || a - b);
}

// 「…」 at its end says that a question follows, and is no part of a name.
const withoutDots = (name: string) => folded(name).replace(/\.+$/, "");

// Of several words, each has to be found, and the one that comes least close says how close.
function closeness(name: string, text: string): number {
  const ofWords = Math.min(...text.split(/\s+/).map((word) => closenessOf(name, word)));
  return Math.max(closenessOf(name, text), ofWords);
}

function closenessOf(name: string, text: string): number {
  if (name === text) return CLOSEST;
  if (name.startsWith(text)) return 4;
  if (name.includes(` ${text}`)) return 3;
  if (name.includes(text)) return 2;
  let from = 0;
  for (const letter of text) {
    from = name.indexOf(letter, from) + 1;
    if (from === 0) return NONE;
  }
  return 1;
}
