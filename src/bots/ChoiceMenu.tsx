import { type KeyboardEvent, useCallback, useLayoutEffect, useRef, useState } from "react";

import { selectionStep } from "../keys";
import { usePressElsewhere } from "../usePressElsewhere";
import type { Choice } from "./backend";
import { keepKeyboard } from "./keyboard";
import { DoneMark, FoldMark } from "./marks";
import type { Choices, Row } from "./runs";

type ChoiceMenuProps = {
  // What is chosen here.
  label: string;
  choices: Choices;
  onChoose: (choice: Choice) => void;
};

// A button that says what is on, with a menu above it to choose something else from.
export function ChoiceMenu({ label, choices, onChoose }: ChoiceMenuProps) {
  // Whether the menu is open, and was opened with the keyboard.
  const [open, setOpen] = useState<{ byKey: boolean } | null>(null);
  // What had the keyboard gets it back.
  const before = useRef<HTMLElement>(null);
  const close = useCallback(() => {
    setOpen(null);
    before.current?.focus({ preventScroll: true });
  }, []);

  return (
    <div className="choice">
      <button
        type="button"
        aria-haspopup="menu"
        aria-expanded={open !== null}
        aria-label={`${label} ${choices.now}`}
        onMouseDown={keepKeyboard}
        onClick={({ detail }) => {
          if (open) {
            close();
            return;
          }
          before.current = document.activeElement as HTMLElement;
          setOpen({ byKey: detail === 0 });
        }}
      >
        <span>{choices.now}</span>
        <FoldMark />
      </button>
      {open && (
        <Menu
          label={label}
          rows={choices.rows}
          byKey={open.byKey}
          onClose={close}
          onChoose={(row) => {
            close();
            if (!row.chosen) onChoose(row.choice);
          }}
        />
      )}
    </div>
  );
}

type MenuProps = {
  label: string;
  rows: Row[];
  byKey: boolean;
  onClose: () => void;
  onChoose: (row: Row) => void;
};

function Menu({ label, rows, byKey, onClose, onChoose }: MenuProps) {
  const menu = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState(() =>
    Math.max(
      rows.findIndex(({ chosen }) => chosen),
      0,
    ),
  );
  // Not before the user goes to one, with the pointer or a key.
  const [shown, setShown] = useState(byKey);

  useLayoutEffect(() => {
    (menu.current!.children[at] as HTMLElement).focus({ preventScroll: true });
  }, [at]);

  usePressElsewhere(menu, onClose);

  const goTo = (to: number) => {
    setAt(to);
    setShown(true);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const step = selectionStep(event);
    const last = rows.length - 1;
    if (step !== 0) goTo(Math.max(Math.min(at + step, last), 0));
    else if (event.key === "Home") goTo(0);
    else if (event.key === "End") goTo(last);
    else if (event.key === "Escape" || event.key === "Tab") onClose();
    else if (event.key === "Enter" || event.key === " ") {
      // The key can still be down that opened the menu.
      if (!event.repeat) onChoose(rows[at]);
    } else return;
    event.preventDefault();
  };

  return (
    <div
      ref={menu}
      className="menu"
      role="menu"
      aria-label={label}
      tabIndex={-1}
      onKeyDown={onKeyDown}
      onMouseLeave={() => setShown(false)}
    >
      {rows.map((row, index) => (
        <div
          key={row.name}
          role="menuitemradio"
          aria-checked={row.chosen}
          tabIndex={-1}
          data-selected={shown && index === at ? "" : undefined}
          onMouseMove={() => goTo(index)}
          onClick={() => onChoose(row)}
        >
          <span>{row.name}</span>
          {row.chosen && <DoneMark />}
        </div>
      ))}
    </div>
  );
}
