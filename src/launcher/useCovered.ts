import { useEffect, useState } from "react";

import { onLauncherCovered, onLauncherHidden, onLauncherUncovered } from "./backend";

// Whether the clipboard history is over the launcher, which Rust says: `covered` is true
// while it is, and otherwise nothing, as the attribute the style goes by takes it.
// `onCovered` is called as the history comes over the launcher. It goes when the launcher
// hides. Assistive technology is `read` what is under the input only while the launcher is
// `visible` and not under the history, which has the keyboard then.
export function useCovered(visible: boolean, onCovered: () => void) {
  const [covered, setCovered] = useState<true>();

  useEffect(() => {
    const listening = Promise.all([
      onLauncherCovered(() => {
        onCovered();
        setCovered(true);
      }),
      onLauncherUncovered(() => setCovered(undefined)),
      onLauncherHidden(() => setCovered(undefined)),
    ]);
    return () => void listening.then((stops) => stops.forEach((stop) => stop()));
  }, [onCovered]);

  return { covered, read: visible && !covered };
}
