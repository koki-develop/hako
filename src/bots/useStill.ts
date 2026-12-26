import { useSyncExternalStore } from "react";

const query = "(prefers-reduced-motion: reduce)";

// Whether the user wants less to move, which they can change at any time.
export function useStill(): boolean {
  return useSyncExternalStore(follow, () => matchMedia(query).matches);
}

function follow(onChange: () => void) {
  const list = matchMedia(query);
  list.addEventListener("change", onChange);
  return () => list.removeEventListener("change", onChange);
}
