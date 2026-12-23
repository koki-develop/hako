// What the pages of the categories are made of, as in System Settings: groups
// of rows, each with the name of a setting and what changes it.

import { type ReactNode, useEffect, useId, useRef } from "react";

import type { Action, Values } from "../backend";
import { useChoosing } from "../useChoosing";

export function Group({ children }: { children: ReactNode }) {
  return <div className="group">{children}</div>;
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
  hotkeys: Values["hotkeys"] | undefined;
  onChosen: (action: Action, hotkey: string) => void;
};

// Pressed, the hotkey waits for the keys to become, until it has them or
// something else is pressed.
export function HotkeyRow({ name, action, hotkeys, onChosen }: HotkeyRowProps) {
  const { choosing, start, stop } = useChoosing(action, onChosen);
  const field = useRef<HTMLButtonElement>(null);
  const nameId = useId();
  const hotkeyId = useId();

  useEffect(() => {
    if (!choosing) return;
    const pressed = (event: PointerEvent) => {
      if (!field.current?.contains(event.target as Node)) stop();
    };
    addEventListener("pointerdown", pressed);
    return () => removeEventListener("pointerdown", pressed);
  }, [choosing, stop]);

  return (
    <div className="row">
      <span id={nameId}>{name}</span>
      <button
        ref={field}
        type="button"
        id={hotkeyId}
        className="hotkey"
        data-choosing={choosing}
        aria-labelledby={`${nameId} ${hotkeyId}`}
        disabled={hotkeys === undefined}
        onClick={() => {
          // WebKit does not focus a button that is clicked, and Tab goes on from here.
          field.current?.focus();
          start();
        }}
      >
        {choosing ? "キーを押してください" : hotkeys?.[action]}
      </button>
    </div>
  );
}
