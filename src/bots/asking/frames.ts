// How the keyboard goes through the frames of what waits for an answer.

import type { KeyboardEvent } from "react";

import { isComposing } from "../../shared/keys/keys";

// Goes into the one, to its main button or else to what can be written or chosen.
export function enter(frame: Element | null | undefined): boolean {
  const ways = [".yes:enabled", "textarea", "[data-row]:enabled"];
  const [to] = ways.flatMap((way) => frame?.querySelector<HTMLElement>(way) ?? []);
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

// The row in `all` that is a step up or down from what has the keyboard. Each is
// `[data-row]`, and what is side by side in a `[data-line]` is one.
export function besideOf(at: Element, all: HTMLElement, step: number): HTMLElement | undefined {
  const rows = rowsOf(all);
  const line = at.closest("[data-line]");
  const own = rows.findIndex((row) => row === at || line?.contains(row));
  // What is no row is next to the last one.
  return rows[(own < 0 ? rows.length : own) + step];
}

// Goes through the rows with the arrow keys. False when it goes on out of them.
export function goThrough(event: KeyboardEvent<HTMLElement>, all: HTMLElement): boolean {
  const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
  const at = event.target as Element;
  if (step === undefined) return false;
  // The keys go through the lines of what is written first.
  if (at instanceof HTMLTextAreaElement && hasLine(at, step)) return false;
  const to = besideOf(at, all, step);
  if (!to) return false;
  event.preventDefault();
  event.stopPropagation();
  to.focus();
  return true;
}

export function rowsOf(all: HTMLElement): HTMLElement[] {
  return [...all.querySelectorAll<HTMLElement>("[data-row]:not(:disabled)")];
}

// Goes on from the one that has the keyboard: to the one above or below, between its
// answers, or with `onBack` out of the last one.
export function go(event: KeyboardEvent<HTMLElement>, onBack: () => void) {
  if (isComposing(event.nativeEvent)) return;
  const { currentTarget: frame, target, key } = event;
  const step = { ArrowUp: -1, ArrowDown: 1 }[key];
  if (step && target instanceof HTMLTextAreaElement && hasLine(target, step)) return;
  // Below what a Bot has to choose are no two answers.
  const isChoice = frame.querySelector(".other") !== null;
  const row = isChoice ? null : (target as Element).closest(".choices, .picks");
  const answers = [...(row?.querySelectorAll<HTMLElement>("button:enabled") ?? [])];
  const side = { ArrowLeft: -1, ArrowRight: 1 }[key];
  if (key === "ArrowUp") enter(frame.previousElementSibling);
  else if (key === "Escape") onBack();
  else if (key === "ArrowDown") {
    if (!enter(frame.nextElementSibling)) onBack();
  } else if (side && row) answers[answers.indexOf(target as HTMLElement) + side]?.focus();
  else return;
  event.preventDefault();
}
