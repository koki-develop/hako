import { useEffect, useLayoutEffect, useState } from "react";

import type { Row } from "./backend";
import { type Lively, makeLively } from "./lively";

// Alone, they write nothing.
const MODIFIERS = ["Shift", "Control", "Alt", "Meta", "CapsLock", "Fn"];

// The marks in the list move only while the window is in front, as most of what they are
// for is to be seen then, and not with Reduce Motion.
export function useLively(rows: Row[]): Lively {
  const [lively] = useState(makeLively);

  // Before anything else that comes can ask for a Bot that is not known yet.
  useLayoutEffect(() => lively.follow(rows), [lively, rows]);

  useEffect(() => {
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    let isInFront = document.hasFocus();
    const see = () => {
      if (isInFront && !document.hidden && !reduced.matches) lively.start();
      else lively.stop();
    };
    const onFocus = () => {
      isInFront = true;
      see();
    };
    const onBlur = () => {
      isInFront = false;
      see();
    };
    // Not `scroll`, which comes too when the conversation follows what a Bot writes.
    const onWheel = () => lively.hold();
    const onKey = ({ key }: KeyboardEvent) => {
      if (!MODIFIERS.includes(key)) lively.hold();
    };
    see();
    window.addEventListener("focus", onFocus);
    window.addEventListener("blur", onBlur);
    document.addEventListener("visibilitychange", see);
    reduced.addEventListener("change", see);
    window.addEventListener("wheel", onWheel, { capture: true, passive: true });
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("focus", onFocus);
      window.removeEventListener("blur", onBlur);
      document.removeEventListener("visibilitychange", see);
      reduced.removeEventListener("change", see);
      window.removeEventListener("wheel", onWheel, true);
      window.removeEventListener("keydown", onKey, true);
      lively.stop();
    };
  }, [lively]);

  return lively;
}
