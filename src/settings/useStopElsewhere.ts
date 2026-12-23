import { useEffect, useEffectEvent } from "react";

// Stops choosing a hotkey once something is pressed that is no part of it, as
// `isPart` says.
export function useStopElsewhere(
  choosing: boolean,
  stop: () => void,
  isPart: (pressed: Element) => boolean,
) {
  const pressedElsewhere = useEffectEvent(({ target }: PointerEvent) => {
    if (!(target instanceof Element) || !isPart(target)) stop();
  });
  useEffect(() => {
    if (!choosing) return;
    addEventListener("pointerdown", pressedElsewhere);
    return () => removeEventListener("pointerdown", pressedElsewhere);
  }, [choosing]);
}
