import { type RefObject, useEffect } from "react";

import { isComposing } from "../shared/keys/keys";

// A press anywhere but in the input would take the keyboard from where it is, and
// with it the keys that move the selection, act on it and hide the launcher. So
// a press anywhere else leaves the keyboard alone, and still ends in a click. Tab
// would take it too, even with nothing else to go to, unless an input method uses
// it. Only while the screen of the input is `showing`: the page has one for each.
export function useKeepFocus(input: RefObject<HTMLElement | null>, showing: boolean) {
  useEffect(() => {
    if (!showing) return;

    function keepFromPress(event: MouseEvent) {
      if (event.target !== input.current) event.preventDefault();
    }
    function keepFromTab(event: KeyboardEvent) {
      if (event.key === "Tab" && !isComposing(event)) event.preventDefault();
    }

    document.addEventListener("mousedown", keepFromPress);
    document.addEventListener("keydown", keepFromTab);
    return () => {
      document.removeEventListener("mousedown", keepFromPress);
      document.removeEventListener("keydown", keepFromTab);
    };
  }, [input, showing]);
}
