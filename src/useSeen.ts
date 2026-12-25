import { useCallback, useEffect, useRef } from "react";

// How long something shows before a key pressed is for it, in milliseconds. It can show by
// itself, or a moment after the user asked for it. Chrome gives its prompts the same half a
// second.
const UNSEEN = 500;

// Tells whether the user saw what is asked, so that a key meant for something else agrees to
// nothing. `about` is another each time something else is asked, and `see` says that it shows
// anew.
export function useSeen(about: string) {
  const seenAt = useRef(0);
  const see = useCallback(() => {
    seenAt.current = performance.now();
  }, []);
  useEffect(see, [see, about]);
  const isSeen = useCallback(() => performance.now() - seenAt.current >= UNSEEN, []);
  return { see, isSeen };
}
