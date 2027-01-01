import { type Dispatch, type SetStateAction, useCallback, useLayoutEffect, useRef } from "react";

// Where a list is, and where it last put itself.
type Placed = { top: number; placed: { top: number } };

// Scrolls the list on the screen to where the view in the state places it, and
// follows what the user scrolls: `see` follows how far the page has scrolled the
// list, then, with a step, moves the selection by it. While the list
// is not `laidOut` it takes no placement, and the browser scrolls it as far as it
// was once it is again, so it is placed anew then.
//
// `follow` is what does both to what is in the state, as `seen` of `list.ts` does.
export function useScrolled<Shown extends { view: Placed }, Step>(
  { view: { placed } }: Shown,
  setShown: Dispatch<SetStateAction<Shown>>,
  follow: (shown: Shown, top: number, step?: Step) => Shown,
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
    (step?: Step) => {
      const top = listRef.current?.scrollTop ?? 0;
      setShown((current) => {
        const shown = current.view.placed === shownPlacement.current;
        return follow(current, shown ? top : current.view.top, step);
      });
    },
    [setShown, follow],
  );

  return { listRef, see };
}
