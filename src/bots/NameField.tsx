import type { ComponentProps } from "react";

import { short } from "./names";

type NameFieldProps = Omit<ComponentProps<"input">, "value" | "onChange"> & {
  value: string;
  onValue: (value: string) => void;
};

// Takes no more than a name can have. What an input method composes is cut once it is
// done, as cutting it before would break it off.
export function NameField({ value, onValue, ...props }: NameFieldProps) {
  return (
    <input
      {...props}
      type="text"
      aria-label="名前"
      value={value}
      autoComplete="off"
      spellCheck={false}
      onChange={({ target, nativeEvent }) => {
        const composes = (nativeEvent as InputEvent).isComposing;
        onValue(composes ? target.value : short(target.value));
      }}
      onCompositionEnd={({ currentTarget }) => onValue(short(currentTarget.value))}
    />
  );
}
