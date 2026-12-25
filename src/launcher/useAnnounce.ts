import { useEffect, useRef } from "react";

import { announce } from "./backend";

// How long after the last letter it is said, in milliseconds. VoiceOver says what was
// typed for a second first. As long as the search field of GOV.UK waits:
// https://github.com/alphagov/accessible-autocomplete
const AFTER_TYPING = 1400;

// Has VoiceOver say `text`, which the page shows, once the user has typed no more than
// `typed` for a moment and the page still shows it, or at once where nothing is typed.
// It is asked of macOS, as VoiceOver says nothing of a live region (role="status",
// aria-live) in the launcher, though WebKit tells of it.
export function useAnnounce(text: string | undefined, typed?: string) {
  useEffect(() => {
    if (text === undefined) return;
    if (typed === undefined) {
      void announce(text);
      return;
    }
    const timer = setTimeout(() => void announce(text), AFTER_TYPING);
    return () => clearTimeout(timer);
  }, [text, typed]);
}

// Has VoiceOver say `text` each time it becomes another, and not as it shows first.
export function useAnnounceChanges(text: string) {
  const before = useRef(text);
  useEffect(() => {
    if (text === before.current) return;
    before.current = text;
    void announce(text);
  }, [text]);
}
