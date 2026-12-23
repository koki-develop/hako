// What the list of the clipboard history shows, and how it changes. Unlike the
// launcher's list it stays on what is selected wherever that goes, the first row
// included: something can be copied at any time, and what is deleted has to be
// what the user sees selected. Nothing here draws or asks anything.

import type { Clip, Clips } from "../backend";
import { listed, relistedInSight, type View } from "../list";

// What was found, which query found it, and the list as it is seen.
export type Listed = { query: string; answer: Clips; view: View };

export function clipsOf(answer: Clips): Clip[] {
  return answer.state === "read" ? answer.clips : [];
}

// The answer to `query` as a new list, with the latest selected.
export function fresh(query: string, answer: Clips): Listed {
  return { query, answer, view: listed(clipsOf(answer).length) };
}

// The answer to `query` in the place of what is listed. The list starts over when
// the text is new to it, or when the latest was copied by `lateUntil`. Otherwise it
// stays on what is selected, or, when that is gone, on what took its place.
export function answered(
  current: Listed,
  query: string,
  answer: Clips,
  lateUntil = -Infinity,
): Listed {
  const [latest] = clipsOf(answer);
  if (current.query !== query || latest?.copiedAt <= lateUntil) return fresh(query, answer);
  const id = selectedClip(current)?.id;
  const clips = clipsOf(answer);
  const at = clips.findIndex((clip) => clip.id === id);
  const inItsPlace = Math.min(current.view.selected, Math.max(clips.length - 1, 0));
  const selected = at < 0 ? inItsPlace : at;
  return { query, answer, view: relistedInSight(current.view, clips.length, selected) };
}

export function selectedClip(listed: Listed): Clip | undefined {
  return clipsOf(listed.answer)[listed.view.selected];
}
