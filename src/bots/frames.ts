// How the keyboard goes through the frames of what waits for an answer.

import type { KeyboardEvent } from "react";

import { isComposing } from "../keys";

// Goes into the one, to its main button or else to what can be written.
export function enter(frame: Element | null | undefined): boolean {
  const yes = frame?.querySelector<HTMLElement>(".yes:enabled");
  const to = yes ?? frame?.querySelector("textarea");
  if (!frame || !to) return false;
  // Out from behind the box to write in, which it can be below. Of one that is higher
  // than the window, at least where the keyboard is.
  for (const seen of [frame, to]) seen.scrollIntoView({ block: "nearest" });
  to.focus({ preventScroll: true });
  return true;
}

// Whether there is another line in this direction from where the user writes.
export function hasLine(
  { value, selectionStart, selectionEnd }: HTMLTextAreaElement,
  step: number,
) {
  const beyond = step < 0 ? value.slice(0, selectionStart) : value.slice(selectionEnd);
  return beyond.includes("\n");
}

// Goes on from the one that has the keyboard: to the one above or below, between its
// answers, or with `onBack` out of the last one.
export function go(event: KeyboardEvent<HTMLElement>, onBack: () => void) {
  if (isComposing(event.nativeEvent)) return;
  const { currentTarget: frame, target, key } = event;
  const step = { ArrowUp: -1, ArrowDown: 1 }[key];
  if (step && target instanceof HTMLTextAreaElement && hasLine(target, step)) return;
  // Below what there is to choose are no two answers.
  const isChoice = frame.querySelector(".options") !== null;
  const row = isChoice ? null : (target as Element).closest(".choices");
  const answers = row?.querySelectorAll("button");
  if (key === "ArrowUp") enter(frame.previousElementSibling);
  else if (key === "Escape") onBack();
  else if (key === "ArrowDown") {
    if (!enter(frame.nextElementSibling)) onBack();
  } else if (answers && key === "ArrowLeft") answers[0].focus();
  else if (answers && key === "ArrowRight") answers[answers.length - 1].focus();
  else return;
  event.preventDefault();
}
