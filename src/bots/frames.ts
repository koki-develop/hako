// How the keyboard goes through the frames of what waits for an answer.

import type { KeyboardEvent } from "react";

// Goes into the one, to its main button or else to what can be written.
export function enter(frame: Element | null | undefined): boolean {
  const yes = frame?.querySelector<HTMLElement>(".yes:enabled");
  const to = yes ?? frame?.querySelector("textarea");
  to?.focus();
  return !!to;
}

// Goes on from the one that has the keyboard: to the one above or below, between its
// answers, or with `onBack` out of the last one.
export function go(event: KeyboardEvent<HTMLElement>, onBack: () => void) {
  const { currentTarget: frame, target, key } = event;
  const answers = (target as Element).closest(".choices")?.querySelectorAll("button");
  if (key === "ArrowUp") enter(frame.previousElementSibling);
  else if (key === "Escape") onBack();
  else if (key === "ArrowDown") {
    if (!enter(frame.nextElementSibling)) onBack();
  } else if (answers && key === "ArrowLeft") answers[0].focus();
  else if (answers && key === "ArrowRight") answers[answers.length - 1].focus();
  else return;
  event.preventDefault();
}
