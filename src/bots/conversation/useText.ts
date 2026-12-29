import { useState } from "react";

import { type Output, outputOfStep } from "../backend";

// What came out of an item that the page has without it, while it is open, and what opens and
// closes it. It is asked for each time it is opened.
export function useOutput(bot: string, id: string, onOpened: () => void) {
  const [output, setOutput] = useState<Output | null>(null);
  const toggle = async () => {
    const next = output === null ? await outputOfStep(bot, id) : null;
    onOpened();
    setOutput(next);
  };
  return [output, toggle] as const;
}

// The same of one that has a text.
export function useText(bot: string, id: string, onOpened: () => void) {
  const [output, toggle] = useOutput(bot, id, onOpened);
  return [output?.type === "text" ? output.value : null, toggle] as const;
}
