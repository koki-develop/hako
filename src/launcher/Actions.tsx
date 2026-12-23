import { type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from "react";

import { selectionStep } from "../keys";
import { ENTER, isPressed, OPEN_ACTIONS, type Shortcut } from "./keys";

import "./actions.css";

// Something that can be done with what is selected on a screen.
export type Action = {
  name: string;
  // The key that does it without the list.
  shortcut?: Shortcut;
  // What it does cannot be taken back.
  danger?: boolean;
  // Has a line above it, between it and the actions before.
  apart?: boolean;
  // False without a permission it needs: running it leads to where that is given.
  permitted?: boolean;
  run: () => void;
};

type Props = {
  actions: Action[];
  // What the actions are asked about, shown above them.
  question?: string;
  // Goes back to where the list was opened from, on Escape.
  onBack: () => void;
  // Closes the list, on the key that opens it and on a press elsewhere.
  onClose: () => void;
};

// The list of what can be done with what is selected, over the screen that opened
// it. It knows nothing of what the actions do. It has the keyboard while it is
// open, so what is typed goes nowhere. With nothing to do it says so. With a question
// no action is selected at first, so that a key pressed once too often answers
// nothing.
export function Actions({ actions, question, onBack, onClose }: Props) {
  const menuRef = useRef<HTMLDivElement>(null);
  const [selected, setSelected] = useState(question === undefined ? 0 : -1);

  // Assistive technology says what has the keyboard, so the selected action does, from
  // the moment the list is there.
  useLayoutEffect(() => {
    const menu = menuRef.current;
    const items = menu?.querySelectorAll<HTMLElement>('[role="menuitem"]');
    (items?.[selected] ?? menu)?.focus();
  }, [selected]);

  // A press elsewhere only closes the list, as with the menus of macOS, and does
  // nothing to what it lands on. The button that opens the list closes it by
  // itself.
  useEffect(() => {
    function closeFromElsewhere({ target }: MouseEvent) {
      if (!(target instanceof Element) || menuRef.current?.contains(target)) return;
      if (target.closest('[aria-haspopup="menu"]')) return;
      dropClick();
      onClose();
    }

    document.addEventListener("mousedown", closeFromElsewhere);
    return () => document.removeEventListener("mousedown", closeFromElsewhere);
  }, [onClose]);

  function handleKeyDown(event: KeyboardEvent) {
    const step = selectionStep(event);
    if (step !== 0) {
      event.preventDefault();
      const from = selected < 0 && step < 0 ? actions.length : selected;
      setSelected(Math.max(Math.min(from + step, actions.length - 1), 0));
      return;
    }

    if (event.key === "Escape") {
      event.preventDefault();
      onBack();
      return;
    }

    const opens = isPressed(event, OPEN_ACTIONS);
    const pressed = isPressed(event, ENTER)
      ? actions[selected]
      : actions.find(({ shortcut }) => shortcut && isPressed(event, shortcut));
    if (!opens && !pressed) return;
    event.preventDefault();
    // A key held down does what it does once.
    if (event.repeat) return;
    if (opens) onClose();
    else pressed?.run();
  }

  return (
    <div
      ref={menuRef}
      className="actions"
      role="menu"
      aria-label={question ?? "アクション"}
      tabIndex={-1}
      onKeyDown={handleKeyDown}
    >
      {question !== undefined && <p className="actions-question">{question}</p>}
      {actions.length === 0 && (
        <div className="no-actions" role="menuitem" aria-disabled tabIndex={-1}>
          アクションはありません
        </div>
      )}
      {actions.map((action, index) => (
        <div
          key={action.name}
          className="action"
          role="menuitem"
          tabIndex={-1}
          data-selected={index === selected ? "" : undefined}
          data-danger={action.danger && action.permitted !== false ? "" : undefined}
          data-forbidden={action.permitted === false ? "" : undefined}
          data-apart={action.apart && index > 0 ? "" : undefined}
          onClick={action.run}
        >
          <span className="action-name">{action.name}</span>
          {action.permitted === false && (
            <span className="action-needs">
              許可が必要
              <svg viewBox="0 0 8 14" aria-hidden="true">
                <path d="M1.500 1.500L7 7l-5.500 5.500" />
              </svg>
            </span>
          )}
          {action.shortcut && <span className="action-key">{action.shortcut.name}</span>}
        </div>
      ))}
    </div>
  );
}

// Keeps the click that ends the current press from the page. A press can end in
// none, as one of the right button does, so the next press is let through again.
function dropClick() {
  const press = new AbortController();
  const options = { capture: true, signal: press.signal };
  document.addEventListener("click", (event) => event.stopPropagation(), {
    ...options,
    once: true,
  });
  document.addEventListener("mousedown", () => press.abort(), options);
}
