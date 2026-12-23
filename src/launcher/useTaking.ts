import { useRef } from "react";

import { stopTaking } from "./backend";

// Takes one thing at a time to the clipboard or into the app the user came from. The
// launcher shows until Rust is ready for that, and hides by itself then. Rust says why
// when nothing comes of it.
export function useTaking() {
  // What is being taken, until it is or the user does something else.
  const taking = useRef<object>(undefined);

  async function take(ask: () => Promise<void>) {
    if (taking.current) return;
    const mine = {};
    taking.current = mine;
    await ask().catch(() => {});
    if (taking.current === mine) taking.current = undefined;
  }

  // The user did something else.
  function stop() {
    if (!taking.current) return;
    taking.current = undefined;
    void stopTaking();
  }

  return { take, stop };
}
