import type { ReactNode } from "react";

import { Chevron } from "./marks";
import type { Words } from "./past";

type LineProps = {
  words: Words;
  isOpen: boolean;
  // Without it, there is nothing to open.
  onToggle?: () => void;
  children?: ReactNode;
};

// The quiet line that says what was done, and opens what is below it.
export function Line({ words, isOpen, onToggle, children }: LineProps) {
  const inside = (
    <>
      <span className="mark">{onToggle && <Chevron />}</span>
      <span className="did">
        {words.map((part, at) =>
          "code" in part ? <code key={at}>{part.code}</code> : <span key={at}>{part.text}</span>,
        )}
      </span>
      {children}
    </>
  );
  if (!onToggle) return <div className="line">{inside}</div>;
  return (
    <button type="button" className="line" aria-expanded={isOpen} onClick={onToggle}>
      {inside}
    </button>
  );
}
