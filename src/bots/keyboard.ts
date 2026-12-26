import { useEffect } from "react";

// For a press that leaves the keyboard where it is.
export function keepKeyboard(event: { preventDefault: () => void }) {
  event.preventDefault();
}

// What takes the keyboard from a press or sees to it by itself, and what can be selected. The
// memories get it from the page alone.
const ITS_OWN =
  "button, a[href], input, select, textarea, .answer, [contenteditable=true], [tabindex]:not(.memories)";

// A press on anything else, such as the space between the Bots, would take the keyboard from
// what the user writes in, and give it to nothing. Here for all of the window, as such space is
// everywhere in it.
export function useKeepKeyboard() {
  useEffect(() => {
    function keepFromSpace(event: MouseEvent) {
      if (event.target instanceof Element && !event.target.closest(ITS_OWN)) keepKeyboard(event);
    }

    document.addEventListener("mousedown", keepFromSpace);
    return () => document.removeEventListener("mousedown", keepFromSpace);
  }, []);
}
