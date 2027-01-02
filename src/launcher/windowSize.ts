import { type RefObject, useCallback, useLayoutEffect, useRef } from "react";

import { bottomOf, isMoving, whenStill } from "../shared/motion/motion";
import { resizeLauncher } from "./backend";

// How large the page asks the window to be, in points: as tall as the launcher, whose
// material ends there, and with this much room below it for what shows outside it, where
// the window is clear.
export type WindowSize = { height: number; below: number };

// The line around the actions is drawn outside them.
const EDGE = 1;
// How often macOS draws its shadow of the window anew while the actions below the launcher
// move, in milliseconds. It takes the shape of what is in the window then, faint or small.
const REDRAWS = 40;

export function sizeOf(root: HTMLElement): WindowSize {
  const height = Math.ceil(root.getBoundingClientRect().height);
  // Those that go out of sight are not in the way of the next ones.
  const place = root.querySelector<HTMLElement>(
    '[data-actions="below"] > .actions-place:not([data-gone])',
  );
  if (!place) return { height, below: 0 };
  // What is in it can go beyond it.
  const inIt = place.querySelector<HTMLElement>(".actions")!;
  const bottom = Math.max(bottomOf(place), bottomOf(inIt));
  return { height, below: Math.ceil(bottom) + EDGE - height };
}

// Sizes the window to what a screen shows. `last` is the size it was last given. The room below
// the launcher stays until what was there is out of sight, or it would be cut off. The answer is
// over once the window has the size. With `anew`, what is below is drawn otherwise in as much room,
// and macOS is to draw its shadow of it again.
export function useFit(
  root: RefObject<HTMLElement | null>,
  last: RefObject<WindowSize>,
  isShown: () => boolean,
) {
  // An extension goes with its screen.
  const isOver = useRef(false);
  useLayoutEffect(() => {
    isOver.current = false;
    return () => {
      isOver.current = true;
    };
  }, []);
  return useCallback(
    (anew = false): Promise<void> => {
      const size = sizeOf(root.current!);
      const had = last.current;
      const isLess = size.below < had.below;
      const now = isLess ? { ...size, below: had.below } : size;
      last.current = isShown() ? now : size;
      if (!isShown()) return Promise.resolve();
      const isOther = now.height !== had.height || now.below !== had.below;
      const isDrawn = isOther || (anew && now.below > 0);
      const sized = isDrawn ? resizeLauncher(now) : Promise.resolve();
      if (now.below === 0) return sized;

      // The screen that takes its place has a size of its own.
      const isLast = () => last.current === now && !isOver.current && isShown();
      const settles = async () => {
        // What React took out is put back only after all of it is done.
        await sized;
        while (isMoving() && isLast()) {
          await Promise.race([whenStill(), new Promise((resolve) => setTimeout(resolve, REDRAWS))]);
          // Once more at the end, unless it gets smaller then.
          if (isLast() && (isMoving() || !isLess)) await resizeLauncher(now);
        }
        if (!isLess || last.current !== now) return;
        last.current = size;
        if (!isOver.current && isShown()) await resizeLauncher(size);
      };
      return settles();
    },
    [root, last, isShown],
  );
}
