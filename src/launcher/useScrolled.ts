import { type Dispatch, type SetStateAction, useCallback, useLayoutEffect, useRef } from "react";

import type { View } from "./list";
import { seen } from "./results";

// Scrolls the list on the screen to where the view in the state places it, and
// follows what the user scrolls: `see` follows how far the page has scrolled the
// list, then, with a step, moves the selection by that many rows. While the list
// is not `laidOut` it takes no placement, and the browser scrolls it as far as it
// was once it is again, so it is placed anew then.
export function useScrolled<Shown extends { view: View }>(
  { view: { placed } }: Shown,
  setShown: Dispatch<SetStateAction<Shown>>,
  laidOut = true,
) {
  const listRef = useRef<HTMLDivElement>(null);
  // The placement the list in the page has taken. Until it has taken the
  // placement of the view in the state, the page still scrolls an earlier
  // list, and how far it is scrolled says nothing about this one.
  const shownPlacement = useRef(placed);

  // Scrolls the list each time it places itself, and at no other time: a
  // scroll by hand is only followed.
  useLayoutEffect(() => {
    if (!laidOut) return;
    const list = listRef.current;
    if (list) list.scrollTop = placed.top;
    shownPlacement.current = placed;
  }, [placed, laidOut]);

  // A scroll by hand is heard of a moment after it happens, and a key or an
  // answer can come first, so how far the list is scrolled is read each time.
  const see = useCallback(
    (step?: number) => {
      const top = listRef.current?.scrollTop ?? 0;
      setShown((current) => {
        const shown = current.view.placed === shownPlacement.current;
        return seen(current, shown ? top : current.view.top, step);
      });
    },
    [setShown],
  );

  return { listRef, see };
}
