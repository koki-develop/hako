import { useCallback, useEffect, useState } from "react";

// Whether the row under the pointer is lit: from the time the pointer moves
// until `settle` is called, as when a key is pressed or the launcher is hidden.
export function usePointerMoved(): { pointerMoved: boolean; settle: () => void } {
  const [pointerMoved, setPointerMoved] = useState(false);

  // The pointer has moved when it says it went somewhere: WebKit also reports
  // a move, by nothing, each time the list scrolls or grows under a pointer at
  // rest, and when the launcher is shown again. A turn of the wheel counts as
  // the pointer moving too.
  useEffect(() => {
    function pointerWent(event: MouseEvent) {
      if (event.movementX !== 0 || event.movementY !== 0) setPointerMoved(true);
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

  const settle = useCallback(() => setPointerMoved(false), []);
  return { pointerMoved, settle };
}
