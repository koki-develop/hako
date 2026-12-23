import { useCallback, useRef } from "react";

import { stopTaking } from "./backend";

// Takes one thing at a time to the clipboard or into the app the user came from. The
// launcher shows until Rust is ready for that, and hides by itself then. Rust says why
// when nothing comes of it.
export function useTaking() {
  // What is being taken, until it is or the user does something else.
  const taking = useRef<{ surely: boolean }>(undefined);

  async function take(ask: () => Promise<void>, { surely = false } = {}) {
    if (taking.current) return;
    const mine = { surely };
    taking.current = mine;
    await ask().catch(() => {});
    if (taking.current === mine) taking.current = undefined;
  }

  // The user did something else, which what is taken `surely` goes through.
  function stop() {
    if (!taking.current || taking.current.surely) return;
    taking.current = undefined;
    void stopTaking();
  }

  // The launcher was hidden, which Rust stops it by.
  const forget = useCallback(() => {
    taking.current = undefined;
  }, []);

  return { take, stop, forget };
}
