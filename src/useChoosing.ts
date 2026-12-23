import { useCallback, useEffect, useRef, useState } from "react";

import {
  type Action,
  type AppId,
  chooseHotkey,
  type Hotkeys,
  type How,
  type InUse,
  removeHotkey,
  replaceHotkey,
  stopChoosingHotkey,
} from "./backend";

export type Choosing = {
  // Whether the next keys pressed become the hotkey.
  choosing: boolean;
  // The last keys pressed, when another action has them.
  inUse: InUse | null;
  start: () => void;
  // Leaves the hotkey as it is.
  stop: () => void;
  // Takes the keys from the action that has them.
  replace: () => void;
  // Leaves the action without a hotkey.
  remove: () => void;
};

const stop = () => void stopChoosingHotkey();
const replace = () => void replaceHotkey();
const remove = () => void removeHotkey();

// Choosing the hotkey of an action by pressing it. Rust hears the keys and says
// how it ended. The page going away ends it too. `onEnded` gets what the hotkeys
// are then, changed or not, and how it ended. It waits on until `onEnded` is done, so
// that the hotkey there was is not shown again in between.
export function useChoosing(
  action: Action | AppId,
  onEnded: (hotkeys: Hotkeys, how: How) => void | Promise<void>,
): Choosing {
  const [choosing, setChoosing] = useState(false);
  const [inUse, setInUse] = useState<InUse | null>(null);
  // As `choosing`, for the page to know as it goes away.
  const waiting = useRef(false);

  const start = useCallback(async () => {
    if (waiting.current) return;
    waiting.current = true;
    setChoosing(true);
    // Rust records its failures.
    const ended = await chooseHotkey(action, setInUse).catch(() => null);
    if (ended) await onEnded(ended.hotkeys, ended.how);
    waiting.current = false;
    setChoosing(false);
    setInUse(null);
  }, [action, onEnded]);

  useEffect(
    () => () => {
      if (waiting.current) stop();
    },
    [],
  );

  return { choosing, inUse, start: () => void start(), stop, replace, remove };
}
