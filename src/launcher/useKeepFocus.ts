import { type RefObject, useEffect } from "react";

// A press anywhere but in the input would take the keyboard from where it is, and
// with it the keys that move the selection, act on it and hide the launcher. So
// a press anywhere else leaves the keyboard alone, and still ends in a click. Only
// while the screen of the input is `showing`: the page has one for each.
export function useKeepFocus(input: RefObject<HTMLInputElement | null>, showing: boolean) {
  useEffect(() => {
    if (!showing) return;

    function keepFocus(event: MouseEvent) {
      if (event.target !== input.current) event.preventDefault();
    }

    document.addEventListener("mousedown", keepFocus);
    return () => document.removeEventListener("mousedown", keepFocus);
  }, [input, showing]);
}
