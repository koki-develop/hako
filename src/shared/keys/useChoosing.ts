import { useCallback, useEffect, useRef, useState } from "react";

import {
  type Action,
  type AppId,
  chooseHotkey,
  type Hotkeys,
  type How,
  type InUse,
  removeHotkey,
  removeHotkeyOf,
  replaceHotkey,
  stopChoosingHotkey,
} from "../page/backend";

export type Choosing = {
  // Whether the next keys pressed become the hotkey.
  choosing: boolean;
  // The last keys pressed, when another action has them.
  inUse: InUse | null;
  // Says how it ended, or nothing when it could not start.
  start: () => Promise<How | undefined>;
  // Leaves the hotkey as it is.
  stop: () => void;
  // Takes the keys from the action that has them.
  replace: () => void;
  // Leaves the action without a hotkey, also when none is being chosen.
  remove: () => Promise<void>;
};

const stop = () => void stopChoosingHotkey();
const replace = () => void replaceHotkey();

// Choosing the hotkey of an action by pressing it. Rust hears the keys and says
// how it ended. The page going away ends it too. `onEnded` gets what the hotkeys
// are then, changed or not. It waits on until `onEnded` is done, so that the hotkey
// there was is not shown again in between.
export function useChoosing(
  action: Action | AppId,
  onEnded: (hotkeys: Hotkeys) => void | Promise<void>,
): Choosing {
  const [choosing, setChoosing] = useState(false);
  const [inUse, setInUse] = useState<InUse | null>(null);
  // As `choosing`, for the page to know as it goes away.
  const waiting = useRef(false);

  const start = useCallback(async () => {
    if (waiting.current) return undefined;
    waiting.current = true;
    setChoosing(true);
    // Rust records its failures.
    const ended = await chooseHotkey(action, setInUse).catch(() => null);
    if (ended) await onEnded(ended.hotkeys);
    waiting.current = false;
    setChoosing(false);
    setInUse(null);
    return ended?.how;
  }, [action, onEnded]);

  const remove = useCallback(async () => {
    // Choosing ends with it, and that says what the hotkeys are.
    if (waiting.current) {
      await removeHotkey();
      return;
    }
    const hotkeys = await removeHotkeyOf(action).catch(() => null);
    if (hotkeys) await onEnded(hotkeys);
  }, [action, onEnded]);

  useEffect(
    () => () => {
      if (waiting.current) stop();
    },
    [],
  );

  return { choosing, inUse, start, stop, replace, remove };
}
