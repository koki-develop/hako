import { type RefObject, useEffect, useRef } from "react";

import { launcherReady } from "./backend";
import type { Results } from "./results";

// How long the page waits for the icons of its rows before it says it is
// ready: macOS can take seconds to make an icon (on CI's Mac, more than one for
// Xcode's), and the launcher waits on the page to show at all.
const ICON_WAIT_MS = 3000;

// Says the page is ready, once: when it has the list for an empty input with
// every kind of item listed, has sized the window to it (`sized`) and has the
// icons of the rows in `list`. The launcher shows nothing until then, so that it
// never shows the input alone, an empty list or rows without their icons.
export function useReady(
  results: Results,
  list: RefObject<HTMLElement | null>,
  sized: RefObject<Promise<void>>,
) {
  const saidReady = useRef(false);
  const unmounted = useRef(false);

  useEffect(() => {
    unmounted.current = false;
    return () => {
      unmounted.current = true;
    };
  }, []);

  useEffect(() => {
    if (saidReady.current || !results.complete || results.query !== "") return;
    saidReady.current = true;
    const icons = Array.from(list.current?.querySelectorAll("img") ?? []);
    void Promise.all([sized.current, iconsLoaded(icons)]).then(() => {
      if (!unmounted.current) void launcherReady();
    });
  }, [results, list, sized]);
}

// Waits for the icons to load or fail, for ICON_WAIT_MS at most.
function iconsLoaded(icons: HTMLImageElement[]): Promise<void> {
  const each = icons.map(
    (icon) =>
      new Promise<void>((resolve) => {
        if (icon.complete) return resolve();
        icon.addEventListener("load", () => resolve(), { once: true });
        icon.addEventListener("error", () => resolve(), { once: true });
      }),
  );
  const waited = new Promise<void>((resolve) => setTimeout(resolve, ICON_WAIT_MS));
  return Promise.race([Promise.all(each).then(() => {}), waited]);
}
