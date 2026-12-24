import { useCallback, useRef, useState } from "react";

import type { Choice } from "./backend";
import { keepKeyboard } from "./keyboard";
import { FoldMark } from "./marks";
import { Menu } from "./Menu";
import type { Choices } from "./runs";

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
          onChoose={(at) => {
            close();
            // Also what is chosen already, as `/model` can have changed it since.
            onChoose(choices.rows[at].choice);
          }}
        />
      )}
    </div>
  );
}
