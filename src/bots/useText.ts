import { useState } from "react";

import { outputOfStep } from "./backend";

// The text of an item that the page has without it, while it is open, and what opens and
// closes it. It is asked for each time it is opened.
export function useText(bot: string, id: string, onOpened: () => void) {
  const [text, setText] = useState<string | null>(null);
  const toggle = async () => {
    const output = text === null ? await outputOfStep(bot, id) : null;
    onOpened();
    setText(output?.type === "text" ? output.value : null);
  };
  return [text, toggle] as const;
}
