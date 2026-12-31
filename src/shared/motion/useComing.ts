import { type RefCallback, useCallback, useEffect, useRef } from "react";

import type { Comes } from "./motion";

// The ref for parts of a page that come and go in it, which has them move as `comes` says. One that
// is there as this component first shows does not, and neither do those that come while `isReady` is
// false: the page is getting ready then, and nothing happened.
export function useComing(comes: Comes, isReady = true): RefCallback<HTMLElement> {
  const isSettled = useRef(false);
  useEffect(() => {
    isSettled.current = isReady;
    // In development, React takes all out and back once.
    return () => {
      isSettled.current = false;
    };
  }, [isReady]);
  return useCallback(
    (el: HTMLElement | null) => (el ? comes(el, isSettled.current) : undefined),
    [comes],
  );
}
