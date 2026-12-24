import { useCallback, useRef, useState } from "react";

import type { Came } from "../backend";
import { answered, fresh, type Level } from "./answers";
import { useAsking } from "./useAsking";

type Search = (run: string[] | null, text: string) => Promise<Came>;

// What a list of an extension shows: what its script answers to what was typed last.
export function useListed(level: Level, search: Search, stop: () => void) {
  const [listed, setListed] = useState(() => fresh(level.came));
  // Whether an input method is composing what is typed.
  const composing = useRef(false);

  const show = useCallback(
    (came: Came) => setListed((current) => answered(current, came, composing.current)),
    [],
  );
  const searchHere = useCallback((text: string) => search(level.run, text), [search, level]);
  const { isAnswered, drop, ...asking } = useAsking({
    coming: level.coming,
    search: searchHere,
    stop,
    onCame: show,
  });

  // Shows it in the place of what the search on its way comes to.
  function showInstead(came: Came) {
    drop();
    show(came);
  }

  // What was typed is done once an input method is, and an answer to it is that of a text as any.
  function compose(isComposing: boolean) {
    composing.current = isComposing;
    if (!isComposing && isAnswered()) setListed((current) => ({ ...current, composed: false }));
  }

  return { ...asking, listed, setListed, drop, showInstead, compose };
}
