import { ShortcutKey } from "../shared/keys/ShortcutKey";
import type { Shortcut } from "../shared/keys/shortcuts";

import "./actions.css";

// Something that can be done with what is selected on a screen.
export type Action = {
  name: string;
  // What it is found by besides its name: how that is read in kana, and what it is called in
  // English. Each has both, but for those of an extension, which are names alone.
  also?: string[];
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
  action: Action;
  id?: string;
  role: "option" | "menuitem";
  selected: boolean;
  apart?: boolean;
  // The key shown beside it.
  shortcut?: Shortcut;
};

// One of the things that can be done, in a list of them.
export function ActionRow({ action, id, role, selected, apart = false, shortcut }: Props) {
  const { name, danger, permitted, run } = action;
  return (
    // The keys are pressed in what has the keyboard, the input or the question.
    // react-doctor-disable-next-line react-doctor/click-events-have-key-events
    <div
      id={id}
      className="action"
      role={role}
      aria-selected={role === "option" ? selected : undefined}
      tabIndex={-1}
      data-selected={selected ? "" : undefined}
      data-danger={danger && permitted !== false ? "" : undefined}
      data-forbidden={permitted === false ? "" : undefined}
      data-apart={apart ? "" : undefined}
      onClick={run}
    >
      <span className="action-name">{name}</span>
      {permitted === false && (
        <span className="action-needs">
          権限が必要
          <svg viewBox="0 0 8 14" aria-hidden="true">
            <path d="M1.500 1.500L7 7l-5.500 5.500" />
          </svg>
        </span>
      )}
      {shortcut && <ShortcutKey shortcut={shortcut} />}
    </div>
  );
}
