import { useCallback, useEffect, useRef, useState } from "react";

import type { Came } from "../backend";

// How long nothing is typed before the script runs: each time starts it anew, and it can ask
// a server.
const PAUSE_MS = 300;

type Props = {
  // What the first answer comes with, unless it was there before the page showed this.
  coming: Promise<Came> | undefined;
  search: (text: string) => Promise<Came>;
  // Has Rust stop the search that is on its way.
  stop: () => void;
  // Is given each answer that is still waited for.
  onCame: (came: Came) => void;
};

// Asks the script for what was typed, one thing at a time: what is asked next takes the place
// of what was asked before, whose answer nobody gets. `isAsking` while the script runs.
export function useAsking({ coming, search, stop, onCame }: Props) {
  const [isAsking, setIsAsking] = useState(coming !== undefined);
  // What is asked now.
  const asked = useRef<object>(undefined);
  // Whether its script runs.
  const isRunning = useRef(false);
  // What was typed and has no answer yet.
  const unanswered = useRef<string>(undefined);
  const pause = useRef<ReturnType<typeof setTimeout>>(undefined);

  // Waits for no answer any more.
  const drop = useCallback(() => {
    clearTimeout(pause.current);
    asked.current = undefined;
    if (isRunning.current) stop();
    isRunning.current = false;
    setIsAsking(false);
  }, [stop]);

  const waitFor = useCallback(
    async (answer: Promise<Came>) => {
      const mine = {};
      asked.current = mine;
      isRunning.current = true;
      setIsAsking(true);
      const came = await answer;
      if (asked.current !== mine) return;
      isRunning.current = false;
      unanswered.current = undefined;
      setIsAsking(false);
      onCame(came);
    },
    [onCame],
  );

  // Asks once nothing more was typed for a moment.
  function askFor(text: string) {
    drop();
    unanswered.current = text;
    pause.current = setTimeout(() => void waitFor(search(text)), PAUSE_MS);
  }

  // Whether what was typed last has its answer.
  const isAnswered = () => unanswered.current === undefined;

  // Another list comes over this one, with a search of its own. Gives what asks for what had no
  // answer yet, once the user is back.
  function hold(): () => void {
    const text = unanswered.current;
    drop();
    return () => {
      if (text !== undefined) void waitFor(search(text));
    };
  }

  useEffect(() => {
    if (coming) void waitFor(coming);
    return () => {
      clearTimeout(pause.current);
      asked.current = undefined;
    };
  }, [coming, waitFor]);

  return { askFor, hold, drop, isAnswered, isAsking };
}
