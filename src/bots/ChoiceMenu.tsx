import {
  type KeyboardEvent,
  useCallback,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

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
  // Gives the keyboard to the box to write in.
  onLeave: () => void;
};

// A button that says what is on, with a menu above it to choose something else from.
export function ChoiceMenu({ label, choices, onChoose, onLeave }: ChoiceMenuProps) {
  // Whether the menu is open, and was opened with the keyboard.
  const [open, setOpen] = useState<{ byKey: boolean } | null>(null);
  // What had the keyboard gets it back, if it is still there.
  const before = useRef<HTMLElement>(null);
  const close = useCallback(() => {
    setOpen(null);
    if (before.current?.isConnected) before.current.focus({ preventScroll: true });
    else onLeave();
  }, [onLeave]);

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
          // What there is to choose can change meanwhile.
          key={choices.rows.map(({ name }) => name).join()}
          label={label}
          rows={choices.rows}
          byKey={open.byKey}
          onClose={close}
          onChoose={(row) => {
            close();
            // Also what is chosen already, as `/model` can have changed it since.
            onChoose(row.choice);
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
  const chosen = Math.max(
    rows.findIndex((row) => row.chosen),
    0,
  );
  const [at, setAt] = useState(chosen);
  // Not before the user goes to one, with the pointer or a key.
  const [shown, setShown] = useState(byKey);

  useLayoutEffect(() => {
    (menu.current!.children[at] as HTMLElement).focus({ preventScroll: true });
  }, [at]);

  usePressElsewhere(menu, onClose);

  const onBlur = useEffectEvent(onClose);
  useEffect(() => {
    const listener = () => onBlur();
    window.addEventListener("blur", listener);
    return () => window.removeEventListener("blur", listener);
  }, []);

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
      if (event.repeat) return;
      if (shown) onChoose(rows[at]);
      else onClose();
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
      onMouseLeave={() => {
        setAt(chosen);
        setShown(false);
      }}
    >
      {rows.map((row, index) => (
        <div
          key={`${row.choice.model} ${row.choice.effort}`}
          role="menuitemradio"
          aria-checked={row.chosen}
          tabIndex={-1}
          data-selected={shown && index === at ? "" : undefined}
          onMouseMove={() => goTo(index)}
          onClick={() => onChoose(row)}
        >
          <span title={row.name}>{row.name}</span>
          {row.chosen && <DoneMark />}
        </div>
      ))}
    </div>
  );
}
