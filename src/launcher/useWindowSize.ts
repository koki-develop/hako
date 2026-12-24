import { type RefObject, useCallback, useLayoutEffect, useRef } from "react";

import { resizeLauncher } from "./backend";
import { sizeOf, type WindowSize } from "./windowSize";

// The size the window has before the page first sizes it: the input alone. It
// matches the window's height in tauri.conf.json.
const INPUT_ALONE: WindowSize = { height: 60, below: 0 };
// The window as tauri.conf.json sizes it needs no sizing.
const SIZED = Promise.resolve();

// What the screen shows that makes it another size: how many rows, the actions, and the line that
// says nothing is found.
type Shows = { count: number; open: unknown; nothing: boolean };

// Sizes the window to what the screen shows: it grows with the list, until the list is as tall as
// it gets and scrolls. `fit` does so again, once the actions are drawn at another height. While
// the page shows another screen nothing is sized: the window takes the size of this one with the
// turn to it (Screens.tsx).
export function useWindowSize(
  root: RefObject<HTMLElement | null>,
  showing: boolean,
  { count, open, nothing }: Shows,
) {
  const last = useRef(INPUT_ALONE);
  // Whether the page showed this screen as it was last drawn.
  const shown = useRef(showing);
  // The window being sized, which the page waits for before it says it is ready.
  const sized = useRef<Promise<void>>(SIZED);

  const fit = useCallback(() => {
    if (!root.current || !showing) return;
    const size = sizeOf(root.current);
    const { height, below } = last.current;
    if (size.height === height && size.below === below) return;

    last.current = size;
    if (shown.current) sized.current = resizeLauncher(size);
  }, [root, showing]);
  useLayoutEffect(fit, [fit, count, open, nothing]);

  useLayoutEffect(() => {
    shown.current = showing;
  }, [showing]);

  return { fit, sized, shown };
}
