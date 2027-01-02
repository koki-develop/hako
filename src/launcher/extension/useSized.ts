import { type RefObject, useCallback, useLayoutEffect, useRef } from "react";

import { sizeOf, useFit, type WindowSize } from "../windowSize";

// What a list shows that makes it another size: how many rows, the actions, and what is said
// in their place.
type Shows = { count: number; open: unknown; said: string | undefined };

// Sizes the window to the list while it is `showing`. `last` is the size the window has, which
// the lists of an extension share, with no height before the first is drawn: that one comes with the
// turn (Screens.tsx). It gives what does so again, once other actions are in sight.
export function useSized(
  root: RefObject<HTMLElement | null>,
  last: RefObject<WindowSize>,
  showing: boolean,
  { count, open, said }: Shows,
) {
  const isShown = useRef(showing);
  useLayoutEffect(() => {
    isShown.current = showing;
  }, [showing]);
  const fit = useFit(
    root,
    last,
    useCallback(() => isShown.current, []),
  );
  const size = useCallback(
    (anew?: boolean) => {
      if (!showing || !root.current) return;
      if (last.current.height === 0) last.current = sizeOf(root.current);
      else void fit(anew);
    },
    [root, last, fit, showing],
  );
  useLayoutEffect(() => size(), [size, count, open, said]);
  return size;
}
