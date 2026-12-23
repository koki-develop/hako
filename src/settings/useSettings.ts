import { useCallback, useEffect, useRef, useState } from "react";

import { type Change, changeSettings, readSettings, type Values } from "./backend";

export type Settings = {
  // Whether they were read, or could not be.
  read: boolean;
  // Nothing until they are read, and when they cannot be.
  values: Values | null;
  change: (change: Change) => void;
  // Shows what Rust has changed already.
  changed: (now: Partial<Values>) => void;
};

// The settings as Rust has them. A change shows at once, and what Rust answers
// takes its place: the answer to the last change alone, so that changes made
// one after another do not go back and forth. Rust records its failures.
export function useSettings(): Settings {
  const [read, setRead] = useState(false);
  const [values, setValues] = useState<Values | null>(null);
  // Counts what was asked of Rust, to tell the answer to the last.
  const asked = useRef(0);

  const ask = useCallback(async (answer: () => Promise<Values>) => {
    const turn = ++asked.current;
    const said = await answer().catch(() => null);
    if (turn !== asked.current) return;
    setValues(said);
    setRead(true);
  }, []);

  // What macOS keeps can change in System Settings, and macOS does not say so:
  // they are read again each time the window comes to the front.
  useEffect(() => {
    const onFocus = () => void ask(readSettings);
    onFocus();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [ask]);

  const changed = useCallback((now: Partial<Values>) => {
    setValues((shown) => shown && { ...shown, ...now });
  }, []);

  const change = useCallback(
    (wanted: Change) => {
      changed(wanted);
      // When a change fails, the settings are what they were.
      void ask(() => changeSettings(wanted).catch(readSettings));
    },
    [ask, changed],
  );

  return { read, values, change, changed };
}
