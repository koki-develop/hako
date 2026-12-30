import type { ComponentProps } from "react";

import { PushButton } from "./buttons";

import "./switch.css";

type SwitchProps = Omit<ComponentProps<"button">, "onChange"> & {
  // Nothing when it is not known: the switch cannot be pressed then.
  on: boolean | undefined;
  onChange: (on: boolean) => void;
};

// A switch as in System Settings, which has its name from the caller.
export function Switch({ on, onChange, ...props }: SwitchProps) {
  return (
    <PushButton
      role="switch"
      className="switch"
      aria-checked={on ?? false}
      disabled={on === undefined}
      onClick={() => onChange(!on)}
      {...props}
    >
      <span className="knob" />
    </PushButton>
  );
}
