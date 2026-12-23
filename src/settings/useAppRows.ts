import { useCallback, useEffect, useRef, useState } from "react";

import { onItemsChanged } from "../backend";
import { type AppRow, refreshItems, searchAppHotkeys } from "./backend";
import { inPlace } from "./rows";

export type AppRows = {
  // What was typed that the rows are for.
  query: string;
  rows: readonly AppRow[];
  // Whether the apps have been looked for at all yet.
  complete: boolean;
};

// The apps the settings list. They are put in order as `find` looks for what was
// typed. Until it does again, `update` and an app that comes or goes leave the rows
// where they are.
export function useAppRows() {
  const [shown, setShown] = useState<AppRows>();
  // What was typed last, and how many times Rust was asked, to tell its last answer.
  const latest = useRef("");
  const asked = useRef(0);

  const find = useCallback(async (query: string) => {
    latest.current = query;
    const turn = ++asked.current;
    // Rust records its failures.
    const fresh = await searchAppHotkeys(query).catch(() => null);
    if (!fresh || turn !== asked.current) return;
    setShown((before) => {
      const rows = before?.query === query ? inPlace(before.rows, fresh.rows) : fresh.rows;
      return { query, rows, complete: fresh.complete };
    });
  }, []);
  const update = useCallback(() => find(latest.current), [find]);

  // The hotkeys can change in another window meanwhile.
  useEffect(() => {
    const onChange = () => void update();
    const stop = onItemsChanged(onChange);
    window.addEventListener("focus", onChange);
    void refreshItems();
    onChange();
    return () => {
      void stop.then((stopped) => stopped());
      window.removeEventListener("focus", onChange);
    };
  }, [update]);

  return { shown, find, update };
}
