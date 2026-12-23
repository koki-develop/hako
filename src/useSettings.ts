import { useCallback, useEffect, useRef, useState } from "react";

import {
  type Change,
  changeSettings,
  type Hotkeys,
  type Period,
  readSettings,
  type Values,
} from "./backend";

export type Settings = {
  // Whether they were read, or could not be.
  read: boolean;
  // Nothing until they are read, and when they cannot be.
  values: Values | null;
  // Says whether it was changed.
  change: (change: Change) => Promise<boolean>;
  // Shows the hotkeys as they are now, which Rust has kept.
  hotkeysChosen: (hotkeys: Hotkeys) => void;
  // Shows how long the clipboard history is kept now, which Rust has kept.
  periodChosen: (period: Period) => void;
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

  // Another window can change them, and System Settings what macOS keeps, of
  // which macOS does not say: they are read again each time the window comes to
  // the front.
  useEffect(() => {
    const onFocus = () => void ask(readSettings);
    onFocus();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [ask]);

  const hotkeysChosen = useCallback((hotkeys: Hotkeys) => {
    setValues((shown) => shown && { ...shown, hotkeys });
  }, []);

  const periodChosen = useCallback((keepClipsFor: Period) => {
    setValues((shown) => shown && { ...shown, keepClipsFor });
  }, []);

  const change = useCallback(
    async (wanted: Change) => {
      setValues((shown) => shown && { ...shown, ...wanted });
      let done = true;
      await ask(() =>
        changeSettings(wanted).catch(() => {
          // The settings are what they were.
          done = false;
          return readSettings();
        }),
      );
      return done;
    },
    [ask],
  );

  return { read, values, change, hotkeysChosen, periodChosen };
}
