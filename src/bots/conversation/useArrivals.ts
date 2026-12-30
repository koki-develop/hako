import { type RefObject, useEffect } from "react";

import { arrival, sending } from "../../shared/motion/motion";

const SENT = ".said, .said-with-images";
// What is written piece by piece shows as it comes.
const ARRIVES = ".column > :not(.arriving), .asked > .asking, .steps > ul > li";

// Has what comes in a conversation come in sight by degrees: a message of the user, a line of what
// the Bot does, a question, what went wrong. It hears of that from the page, as so many parts can
// come there. What the conversation has as it opens is there before that.
export function useArrivals(column: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const observer = new MutationObserver((records) => {
      for (const node of records.flatMap(({ addedNodes }) => [...addedNodes])) {
        if (!(node instanceof HTMLElement) || node.inert || !node.matches(ARRIVES)) continue;
        if (node.matches(SENT)) sending(node);
        else arrival(node);
      }
    });
    observer.observe(column.current!, { childList: true, subtree: true });
    return () => observer.disconnect();
  }, [column]);
}
