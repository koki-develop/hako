// What the pages of the categories are made of, as in System Settings: groups
// of rows, each with the name of a setting and what changes it.

import { type ReactNode, useEffect, useId, useRef } from "react";

import type { Choosing } from "../useChoosing";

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
  // Nothing when it is not known: it cannot be pressed then.
  hotkey: string | undefined;
  choosing: Choosing;
};

// Pressed, the hotkey waits for the keys to become, until it has them or
// something else is pressed.
export function HotkeyRow({ name, hotkey, choosing: { choosing, start, stop } }: HotkeyRowProps) {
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
        disabled={hotkey === undefined}
        onClick={() => {
          // WebKit does not focus a button that is clicked, and Tab goes on from here.
          field.current?.focus();
          start();
        }}
      >
        {choosing ? "キーを押してください" : hotkey}
      </button>
    </div>
  );
}
