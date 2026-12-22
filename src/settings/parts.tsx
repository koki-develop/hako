// What the pages of the categories are made of, as in System Settings: groups
// of rows, each with the name of a setting and what changes it.

import { type ReactNode, useId } from "react";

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
  // What the hotkey reads as, such as "⌥ Space".
  hotkey: string;
  recording: boolean;
  // The keys that were pressed and cannot be the hotkey.
  refused: string | null;
  onRecord: () => void;
};

export function HotkeyRow({ name, hotkey, recording, refused, onRecord }: HotkeyRowProps) {
  const id = useId();
  const keys = useId();
  return (
    <div className="row">
      <span id={id}>{name}</span>
      <button
        type="button"
        id={keys}
        className="hotkey"
        data-recording={recording}
        aria-labelledby={`${id} ${keys}`}
        onClick={onRecord}
      >
        {recording ? "キーを押してください" : hotkey}
      </button>
      {refused !== null && (
        <p className="refused" role="alert">
          {refused} は使えないキーです
        </p>
      )}
    </div>
  );
}
