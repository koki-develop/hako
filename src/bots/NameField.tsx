import { type ComponentProps, useRef } from "react";

import { short } from "./names";

type NameFieldProps = Omit<ComponentProps<"input">, "value" | "onChange"> & {
  value: string;
  onValue: (value: string) => void;
};

// Takes no more than a name can have. What an input method composes is cut once it is
// done, as cutting it before would break it off.
export function NameField({ value, onValue, ...props }: NameFieldProps) {
  const composes = useRef(false);
  return (
    <input
      {...props}
      type="text"
      aria-label="名前"
      value={value}
      autoComplete="off"
      spellCheck={false}
      onChange={({ target }) => onValue(composes.current ? target.value : short(target.value))}
      onCompositionStart={() => (composes.current = true)}
      onCompositionEnd={({ currentTarget }) => {
        composes.current = false;
        onValue(short(currentTarget.value));
      }}
    />
  );
}
