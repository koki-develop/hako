import { useCallback, useEffect, useRef, useState } from "react";

import { type Change, changeSettings, readSettings, type Values } from "./backend";

export type Settings = {
  // Whether they were read, or could not be.
  read: boolean;
  // Nothing until they are read, and when they cannot be.
  values: Values | null;
  // Says whether it was changed.
  change: (change: Change) => Promise<boolean>;
  // Shows what Rust has changed already.
  changed: (now: Partial<Values>) => void;
};

// The settings as Rust has them. A change shows at once, and what Rust answers
// takes its place: the answer to the last change alone, so that changes made
// one after another do not go back and forth. They are read again each time the
// window gets the keyboard, as another window may have changed them. Rust
// records its failures.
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

  useEffect(() => {
    void ask(readSettings);
    // It gives way to a change made meanwhile, and leaves what is shown when it
    // fails.
    const readAgain = () => {
      const turn = asked.current;
      void readSettings().then(
        (said) => {
          if (turn === asked.current) setValues(said);
        },
        () => {},
      );
    };
    addEventListener("focus", readAgain);
    return () => removeEventListener("focus", readAgain);
  }, [ask]);

  const changed = useCallback((now: Partial<Values>) => {
    setValues((shown) => shown && { ...shown, ...now });
  }, []);

  const change = useCallback(
    async (wanted: Change) => {
      changed(wanted);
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
    [ask, changed],
  );

  return { read, values, change, changed };
}
