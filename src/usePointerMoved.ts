import { useCallback, useEffect, useRef, useState } from "react";

import { recordError } from "./backend";

// Whether the row under the pointer is lit: from the time the pointer moves
// until `settle` is called, as when a key is pressed or the launcher is hidden.
export function usePointerMoved(): { pointerMoved: boolean; settle: () => void } {
  const [pointerMoved, setPointerMoved] = useState(false);
  const last = useRef<{ x: number; y: number } | null>(null);

  // The pointer has moved when it says it went somewhere: WebKit also reports
  // a move, by nothing, each time the list scrolls or grows under a pointer at
  // rest, and when the launcher is shown again. A turn of the wheel counts as
  // the pointer moving too.
  useEffect(() => {
    function pointerWent(event: MouseEvent) {
      const now = { x: event.screenX, y: event.screenY };
      const before = last.current;
      last.current = now;
      recordError(
        `PROBE move movement=${event.movementX},${event.movementY} screen=${now.x},${now.y} before=${before?.x},${before?.y} focus=${document.hasFocus()}`,
      );
      if (before && (before.x !== now.x || before.y !== now.y)) setPointerMoved(true);
    }
    function turned() {
      setPointerMoved(true);
    }

    document.addEventListener("mousemove", pointerWent);
    document.addEventListener("wheel", turned, { passive: true });
    return () => {
      document.removeEventListener("mousemove", pointerWent);
      document.removeEventListener("wheel", turned);
    };
  }, []);

  const settle = useCallback(() => {
    last.current = null;
    setPointerMoved(false);
  }, []);
  return { pointerMoved, settle };
}
