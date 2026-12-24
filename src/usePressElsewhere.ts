import { type RefObject, useEffect } from "react";

// A press outside what is over the screen only closes it, as with the menus of macOS,
// and does nothing to what it lands on. The button that opens it closes it by itself.
export function usePressElsewhere(over: RefObject<HTMLElement | null>, onClose: () => void) {
  useEffect(() => {
    function closeFromElsewhere({ target }: MouseEvent) {
      if (!(target instanceof Element) || over.current?.contains(target)) return;
      if (target.closest('[aria-haspopup="menu"][aria-expanded="true"]')) return;
      dropClick();
      onClose();
    }

    document.addEventListener("mousedown", closeFromElsewhere);
    return () => document.removeEventListener("mousedown", closeFromElsewhere);
  }, [over, onClose]);
}

// Keeps the click that ends the current press from the page. A press can end in
// none, as one of the right button does, so the next press is let through again.
function dropClick() {
  const press = new AbortController();
  const options = { capture: true, signal: press.signal };
  document.addEventListener("click", (event) => event.stopPropagation(), {
    ...options,
    once: true,
  });
  document.addEventListener("mousedown", () => press.abort(), options);
}
