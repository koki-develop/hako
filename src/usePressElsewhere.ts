import { type RefObject, useEffect } from "react";

// A press outside what is over the screen only closes it, as with the menus of macOS,
// and does nothing to what it lands on. The button that opens it closes it by itself.
export function usePressElsewhere(over: RefObject<HTMLElement | null>, onClose: () => void) {
  useEffect(() => {
    function closeFromElsewhere({ target, button, ctrlKey }: MouseEvent) {
      if (!(target instanceof Element) || over.current?.contains(target)) return;
      if (target.closest('[aria-haspopup="menu"][aria-expanded="true"]')) return;
      // One that opens a context menu ends in no click.
      if (button === 0 && !ctrlKey) dropClick();
      onClose();
    }

    // Before Tauri, which keeps a press from the page where it moves the window.
    document.addEventListener("mousedown", closeFromElsewhere, true);
    return () => document.removeEventListener("mousedown", closeFromElsewhere, true);
  }, [over, onClose]);
}

// Keeps the click that ends the current press from the page, and from a link that the
// window would go to. A press can end in none, so the next one is let through again.
function dropClick() {
  const press = new AbortController();
  const options = { capture: true, signal: press.signal };
  const drop = (event: MouseEvent) => {
    event.stopPropagation();
    event.preventDefault();
  };
  document.addEventListener("click", drop, { ...options, once: true });
  document.addEventListener("mousedown", () => press.abort(), options);
}
