import { type KeyboardEvent, useLayoutEffect, useRef, useState } from "react";

import { selectionStep } from "../shared/keys/keys";
import { ENTER } from "../shared/keys/shortcuts";
import { takesPlace } from "../shared/motion/motion";
import { usePressElsewhere } from "../shared/page/usePressElsewhere";
import { type Action, ActionRow } from "./ActionRow";
import { isPressed, OPEN_ACTIONS } from "./keys";

type Props = {
  question: string;
  // What can be answered.
  answers: Action[];
  // Goes back to where it was asked from, on Escape.
  onBack: () => void;
  // Closes it, on the key that opens the actions and on a press elsewhere.
  onClose: () => void;
};

// A question before one of the actions is done, in the place of their list. No answer is selected
// at first, so that a key pressed once too often answers nothing, and what is typed goes nowhere.
export function ActionsQuestion({ question, answers, onBack, onClose }: Props) {
  const menuRef = useRef<HTMLDivElement>(null);
  const [selected, setSelected] = useState(-1);

  // Assistive technology says what has the keyboard, so the selected answer does. The window may
  // have no room for it yet, and the page would scroll to show it.
  useLayoutEffect(() => {
    const menu = menuRef.current!;
    const items = menu.querySelectorAll<HTMLElement>('[role="menuitem"]');
    (items[selected] ?? menu).focus({ preventScroll: true });
  }, [selected]);

  useLayoutEffect(() => takesPlace(menuRef.current!), []);

  usePressElsewhere(menuRef, onClose);

  function handleKeyDown(event: KeyboardEvent) {
    const step = selectionStep(event);
    if (step !== 0) {
      event.preventDefault();
      const from = selected < 0 && step < 0 ? answers.length : selected;
      setSelected(Math.max(Math.min(from + step, answers.length - 1), 0));
      return;
    }

    if (event.key === "Escape") {
      event.preventDefault();
      onBack();
      return;
    }

    const closes = isPressed(event, OPEN_ACTIONS);
    const answer = isPressed(event, ENTER) ? answers[selected] : undefined;
    if (!closes && !answer) return;
    event.preventDefault();
    // A key held down does what it does once.
    if (event.repeat) return;
    if (closes) onClose();
    else answer?.run();
  }

  return (
    <div
      ref={menuRef}
      className="actions"
      role="menu"
      aria-label={question}
      tabIndex={-1}
      onKeyDown={handleKeyDown}
    >
      <div className="actions-list">
        <p className="actions-question">{question}</p>
        {answers.map((answer, index) => (
          <ActionRow
            key={answer.name}
            action={answer}
            role="menuitem"
            selected={index === selected}
          />
        ))}
      </div>
    </div>
  );
}
