import { useCallback, useEffect, useRef, useState } from "react";

import { type Action, chooseHotkey, stopChoosingHotkey } from "./backend";

export type Choosing = {
  // Whether the next keys pressed become the hotkey.
  choosing: boolean;
  start: () => void;
  // Leaves the hotkey as it is.
  stop: () => void;
};

const stop = () => void stopChoosingHotkey();

// Choosing the hotkey of an action by pressing it. Rust hears the keys and says
// how it ended. The page going away ends it too. `onChosen` gets what the hotkey
// is then, changed or not.
export function useChoosing(
  action: Action,
  onChosen: (action: Action, hotkey: string) => void,
): Choosing {
  const [choosing, setChoosing] = useState(false);
  // As `choosing`, for the page to know as it goes away.
  const waiting = useRef(false);

  const start = useCallback(async () => {
    if (waiting.current) return;
    waiting.current = true;
    setChoosing(true);
    // Rust records its failures.
    const hotkey = await chooseHotkey(action).catch(() => null);
    waiting.current = false;
    setChoosing(false);
    if (hotkey !== null) onChosen(action, hotkey);
  }, [action, onChosen]);

  useEffect(
    () => () => {
      if (waiting.current) stop();
    },
    [],
  );

  return { choosing, start: () => void start(), stop };
}
