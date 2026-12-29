import { useCallback, useEffect, useRef, useState } from "react";

import { type AppId, onItemsChanged } from "../shared/page/backend";
import { type AppRow, refreshItems, searchAppHotkeys } from "./backend";
import { byName } from "./rows";

export type AppRows = {
  // What was typed that the rows are for.
  query: string;
  // By name.
  rows: readonly AppRow[];
  // The one with the name closest to what was typed, if any was found. It stays so
  // while it is there, though an app with a closer name comes.
  closest: AppId | undefined;
  // Whether the apps have been looked for at all yet.
  complete: boolean;
};

// The apps the settings list. `find` looks for what was typed, and `update` for the
// same again.
export function useAppRows() {
  const [shown, setShown] = useState<AppRows>();
  // What was typed last, and how many times Rust was asked, to tell its last answer.
  const latest = useRef("");
  const asked = useRef(0);
  const last = useRef<Promise<void>>(undefined);

  // It is over once the rows are those of the last answer, though that is to a later
  // question.
  const find = useCallback((query: string) => {
    latest.current = query;
    const turn = ++asked.current;
    const read = async () => {
      // Rust records its failures.
      const found = await searchAppHotkeys(query).catch(() => null);
      if (turn !== asked.current) return last.current;
      if (!found) return;
      const { rows, complete } = found;
      setShown((before) => {
        const stays = before?.query === query && rows.some(({ id }) => id === before.closest);
        const closest = stays ? before.closest : rows[0]?.id;
        return { query, rows: byName(rows), closest, complete };
      });
    };
    const reading = read();
    last.current = reading;
    return reading;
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
