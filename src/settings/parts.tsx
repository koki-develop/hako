// What the pages of the categories are made of, as in System Settings: groups
// of rows, each with the name of a setting and what changes it.

import { type ReactNode, useId } from "react";

import type { Choosing } from "./useChoosing";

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

export function HotkeyRow({ name, hotkey, choosing }: HotkeyRowProps) {
  const nameId = useId();
  const hotkeyId = useId();
  return (
    <div className="row">
      <span id={nameId}>{name}</span>
      <button
        ref={choosing.field}
        type="button"
        id={hotkeyId}
        className="hotkey"
        data-choosing={choosing.choosing}
        aria-labelledby={`${nameId} ${hotkeyId}`}
        disabled={hotkey === undefined}
        onClick={choosing.start}
      >
        {choosing.choosing ? "キーを押してください" : hotkey}
      </button>
      {choosing.refused !== null && (
        <p className="refused" role="alert">
          {`${choosing.refused} は使えないキーです`}
        </p>
      )}
    </div>
  );
}
