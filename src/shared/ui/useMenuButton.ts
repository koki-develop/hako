import { type MouseEvent, useCallback, useRef, useState } from "react";

import { isThere } from "../motion/motion";
import { keepKeyboard } from "../page/keepKeyboard";

// A menu that a button opens and closes: whether it is open, and what the button needs.
// `onLeave` gives the keyboard to where the user writes.
export function useMenuButton(onLeave: () => void) {
  // Whether the menu is open, and was opened with the keyboard.
  const [open, setOpen] = useState<{ byKey: boolean } | null>(null);
  // What had the keyboard gets it back, if it is still there. The page itself is what has
  // it when nothing does, and cannot take it.
  const before = useRef<HTMLElement>(null);
  const close = useCallback(() => {
    setOpen(null);
    const had = before.current;
    if (had && isThere(had) && had !== document.body) had.focus({ preventScroll: true });
    else onLeave();
  }, [onLeave]);

  const button = {
    "aria-haspopup": "menu",
    "aria-expanded": open !== null,
    onMouseDown: keepKeyboard,
    onClick: ({ detail }: MouseEvent) => {
      if (open) {
        close();
        return;
      }
      before.current = document.activeElement as HTMLElement;
      setOpen({ byKey: detail === 0 });
    },
  } as const;
  return { open, close, button };
}
