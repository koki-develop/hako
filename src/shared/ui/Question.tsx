import { useEffect, useEffectEvent, useId, useLayoutEffect, useRef } from "react";
import { createPortal } from "react-dom";

import { cover } from "../motion/motion";
import { PushButton } from "./buttons";

import "./question.css";

type QuestionProps = {
  // What is so, and what to do about it.
  fact: string;
  question: string;
  // What the button says that does it.
  action: string;
  onAct: () => void;
  onCancel: () => void;
};

// Asks over the whole window before something is deleted, and has the keyboard until
// it is answered. No button has it at first, so that a Return that was meant for
// something else deletes nothing.
export function Question({ fact, question, action, onAct, onCancel }: QuestionProps) {
  const over = useRef<HTMLDivElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const factId = useId();
  const questionId = useId();

  useLayoutEffect(() => cover(over.current!), []);
  useEffect(() => {
    const before = document.activeElement;
    box.current!.focus();
    return () => {
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);

  const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
    if (event.key !== "Escape" && event.key !== "Tab") return;
    // The page can have Escape do something else.
    event.preventDefault();
    if (event.key === "Escape") {
      if (!event.repeat) onCancel();
      return;
    }
    const buttons = [...box.current!.querySelectorAll("button")];
    if (event.shiftKey) buttons.reverse();
    const at = buttons.findIndex((button) => button === document.activeElement);
    buttons[(at + 1) % buttons.length].focus();
  });
  useEffect(() => {
    document.addEventListener("keydown", onKeyDown, true);
    return () => document.removeEventListener("keydown", onKeyDown, true);
  }, []);

  return createPortal(
    // A press would take the keyboard from it.
    <div ref={over} className="over" onMouseDown={(event) => event.preventDefault()}>
      <div
        ref={box}
        className="question"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby={factId}
        aria-describedby={questionId}
        tabIndex={-1}
      >
        <h2 id={factId} data-quoted={fact.startsWith("「")}>
          {fact}
        </h2>
        <p id={questionId}>{question}</p>
        <div className="answers">
          <PushButton onClick={onCancel}>キャンセル</PushButton>
          <PushButton className="danger" onClick={onAct}>
            {action}
          </PushButton>
        </div>
      </div>
    </div>,
    document.body,
  );
}
