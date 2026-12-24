import { useEffect, useState } from "react";

import type { Modifier } from "./modifiers";

// Which of Control, Option, Shift and Command are held down. macOS tells the
// window of none of it once another has the keyboard.
export function useHeld(): Modifier[] {
  const [held, setHeld] = useState<Modifier[]>([]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const now: Modifier[] = [];
      if (event.ctrlKey) now.push("control");
      if (event.altKey) now.push("option");
      if (event.shiftKey) now.push("shift");
      if (event.metaKey) now.push("command");
      setHeld(now);
    };
    const onBlur = () => setHeld([]);
    addEventListener("keydown", onKey);
    addEventListener("keyup", onKey);
    addEventListener("blur", onBlur);
    return () => {
      removeEventListener("keydown", onKey);
      removeEventListener("keyup", onKey);
      removeEventListener("blur", onBlur);
    };
  }, []);
  return held;
}
