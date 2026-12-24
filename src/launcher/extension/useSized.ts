import { type RefObject, useLayoutEffect } from "react";

import { resizeLauncher } from "../backend";
import { sizeOf, type WindowSize } from "../windowSize";

// What a list shows that makes it another size: how many rows, the actions, and what is said
// in their place.
type Shows = { count: number; open: unknown; said: string | undefined };

// Sizes the window to the list while it is `showing`. `last` is the size the window has, which
// the lists of an extension share. It takes the first with the turn (Screens.tsx).
export function useSized(
  root: RefObject<HTMLElement | null>,
  last: RefObject<WindowSize | undefined>,
  showing: boolean,
  { count, open, said }: Shows,
) {
  useLayoutEffect(() => {
    if (!showing || !root.current) return;
    const size = sizeOf(root.current);
    const { height, below } = last.current ?? size;
    last.current = size;
    if (size.height !== height || size.below !== below) void resizeLauncher(size);
  }, [root, last, showing, count, open, said]);
}
