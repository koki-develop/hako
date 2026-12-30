import { type ReactNode, type RefObject, useLayoutEffect } from "react";

import { scrollTo } from "../../shared/motion/motion";
import { RowButton } from "../../shared/ui/buttons";
import { Chevron } from "../marks/marks";
import type { Words } from "./past";
import type { Code } from "./work";

type LineProps = {
  picture?: ReactNode;
  words: Words;
  isOpen: boolean;
  // Without it, there is nothing to open.
  onToggle?: () => void;
  children?: ReactNode;
};

// Has what is opened show, also where the box to write in covers it, with the line that
// opens it still in sight. Again when there is `more` of it.
export function useInSight(place: RefObject<Element | null>, isOpen: boolean, more = false) {
  useLayoutEffect(() => {
    if (!isOpen) return;
    const line = place.current!;
    scrollTo(line.closest(".conversation")!, () => line.scrollIntoView({ block: "nearest" }));
  }, [place, isOpen, more]);
}

export function Named({ code, goesOn }: Code) {
  return <code data-goes-on={goesOn}>{code}</code>;
}

export function Did({ words }: { words: Words }) {
  return (
    <span className="did">
      {words.map((part, at) =>
        "code" in part ? <Named key={at} {...part} /> : <span key={at}>{part.text}</span>,
      )}
    </span>
  );
}

// The quiet line that says what was done, and opens what is below it.
export function Line({ picture, words, isOpen, onToggle, children }: LineProps) {
  const inside = (
    <>
      <span className="mark">{onToggle && <Chevron />}</span>
      {picture}
      <Did words={words} />
      {children}
    </>
  );
  if (!onToggle) return <div className="line">{inside}</div>;
  return (
    <RowButton className="line" aria-expanded={isOpen} onClick={onToggle}>
      {inside}
    </RowButton>
  );
}
