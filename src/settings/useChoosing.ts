import { type RefObject, useCallback, useEffect, useRef, useState } from "react";

import { type Action, chooseHotkey, stopChoosingHotkey } from "./backend";

export type Choosing = {
  field: RefObject<HTMLButtonElement | null>;
  // Whether the next keys pressed become the hotkey.
  choosing: boolean;
  // The keys that were pressed last and cannot be the hotkey.
  refused: string | null;
  start: () => void;
};

// Choosing the hotkey of an action by pressing it, once `field` was pressed.
// Rust hears the keys and says how it ended. A press outside the field ends it
// too, and so does the page going away. `onChosen` gets what the hotkey is
// then, changed or not.
export function useChoosing(action: Action, onChosen: (hotkey: string) => void): Choosing {
  const field = useRef<HTMLButtonElement>(null);
  const [choosing, setChoosing] = useState(false);
  const [refused, setRefused] = useState<string | null>(null);
  // As `choosing`, for the page to know as it goes away.
  const waiting = useRef(false);

  const start = useCallback(async () => {
    if (waiting.current) return;
    waiting.current = true;
    // WebKit does not focus a button that is clicked, and Tab goes on from here.
    field.current?.focus();
    setRefused(null);
    setChoosing(true);
    // Rust records its failures.
    const chosen = await chooseHotkey(action).catch(() => null);
    waiting.current = false;
    setChoosing(false);
    if (!chosen) return;
    setRefused(chosen.refused);
    onChosen(chosen.hotkey);
  }, [action, onChosen]);

  useEffect(() => {
    if (!choosing) return;
    const pressed = (event: PointerEvent) => {
      if (!field.current?.contains(event.target as Node)) void stopChoosingHotkey();
    };
    addEventListener("pointerdown", pressed);
    return () => removeEventListener("pointerdown", pressed);
  }, [choosing]);

  useEffect(
    () => () => {
      if (waiting.current) void stopChoosingHotkey();
    },
    [],
  );

  return { field, choosing, refused, start: () => void start() };
}
