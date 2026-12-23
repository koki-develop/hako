// What the pages of the categories are made of, as in System Settings: groups
// of rows, each with the name of a setting and what changes it.

import { type ReactNode, useEffect, useId, useRef } from "react";

import { usedBy } from "../actions";
import type { Action, Hotkeys } from "../backend";
import { useChoosing } from "../useChoosing";

// Only rows whose names leave open what they are have a heading, and their group
// comes after the ones without.
export function Group({ heading, children }: { heading?: string; children: ReactNode }) {
  return (
    <>
      {heading && <h2 className="group-heading">{heading}</h2>}
      <div className="group">{children}</div>
    </>
  );
}

type SwitchRowProps = {
  name: string;
  // Nothing when it is not known: the switch cannot be pressed then.
  on: boolean | undefined;
  onChange: (on: boolean) => void;
};

export function SwitchRow({ name, on, onChange }: SwitchRowProps) {
  const id = useId();
  return (
    <div className="row">
      <span id={id}>{name}</span>
      <button
        type="button"
        role="switch"
        className="switch"
        aria-checked={on ?? false}
        aria-labelledby={id}
        disabled={on === undefined}
        onClick={() => onChange(!on)}
      >
        <span className="knob" />
      </button>
    </div>
  );
}

type HotkeyRowProps = {
  name: string;
  action: Action;
  // Nothing when they are not known: it cannot be pressed then.
  hotkeys: Hotkeys | undefined;
  // Whether the action always has one, so that it cannot be removed.
  required?: boolean;
  onChosen: (hotkeys: Hotkeys) => void;
};

// Pressed, the hotkey waits for the keys to become, until it has them or
// something else is pressed. Keys that another action has are said under it.
export function HotkeyRow({ name, action, hotkeys, required, onChosen }: HotkeyRowProps) {
  const { choosing, inUse, start, stop, replace, remove } = useChoosing(action, onChosen);
  const hotkey = hotkeys?.[action];
  const row = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLButtonElement>(null);
  const nameId = useId();
  const hotkeyId = useId();

  useEffect(() => {
    if (!choosing) return;
    const pressed = ({ target }: PointerEvent) => {
      const button = target instanceof Element ? target.closest("button") : null;
      if (!button || !row.current?.contains(button)) stop();
    };
    addEventListener("pointerdown", pressed);
    return () => removeEventListener("pointerdown", pressed);
  }, [choosing, stop]);

  // WebKit does not focus a button that is clicked, and Tab goes on from here.
  const focusAnd = (act: () => void) => () => {
    field.current?.focus();
    act();
  };

  return (
    <div className="row" ref={row}>
      <span id={nameId}>{name}</span>
      <span className="hotkey-field">
        <button
          ref={field}
          type="button"
          id={hotkeyId}
          className="hotkey"
          data-choosing={choosing}
          data-none={hotkey === null}
          aria-labelledby={`${nameId} ${hotkeyId}`}
          disabled={hotkeys === undefined}
          // The second click of a double click on the button in it lands here.
          onClick={(event) => {
            if (event.detail < 2) focusAnd(start)();
          }}
        >
          {choosing ? "キーを押してください" : (hotkey ?? "なし")}
        </button>
        {/* Tab ends the waiting, and what is only there meanwhile goes away with it. Delete and
            Return do what the two buttons do. */}
        {choosing && hotkey && !required && (
          <button
            type="button"
            tabIndex={-1}
            className="remove"
            aria-label="なしにする"
            onClick={focusAnd(remove)}
          >
            <svg viewBox="0 0 12 12" aria-hidden="true">
              <path d="M3.8 3.8l4.4 4.4M8.2 3.8l-4.4 4.4" />
            </svg>
          </button>
        )}
      </span>
      {inUse && (
        <span className="in-use">
          <span role="alert">{usedBy(inUse)}</span>
          {inUse.replaceable && (
            <button type="button" tabIndex={-1} className="replace" onClick={focusAnd(replace)}>
              置き換える
            </button>
          )}
        </span>
      )}
    </div>
  );
}
