// What the screens are made of.

import { type ReactNode, useEffect, useRef } from "react";

import { PushButton } from "./buttons";

// What a screen says. The heading gets the keyboard as the screen shows, so that
// VoiceOver reads it, and no button is pressed by a key meant for the one before.
export function Words({ heading, children }: { heading: string; children?: ReactNode }) {
  const shown = useRef<HTMLHeadingElement>(null);
  useEffect(() => shown.current?.focus(), []);
  return (
    <div className="words">
      <h1 ref={shown} tabIndex={-1}>
        {heading}
      </h1>
      {children && <p>{children}</p>}
    </div>
  );
}

export function Buttons({ children }: { children: ReactNode }) {
  return <div className="buttons">{children}</div>;
}

type ButtonProps = {
  // The one Return presses too, wherever the keyboard is but on another button.
  main?: boolean;
  // The answer there is already, which gets a check mark.
  chosen?: boolean;
  onPress: () => void;
  children: ReactNode;
};

export function Button({ main = false, chosen = false, onPress, children }: ButtonProps) {
  const press = useRef(onPress);
  useEffect(() => {
    press.current = onPress;
  });

  useEffect(() => {
    if (!main) return;
    const onKey = (event: KeyboardEvent) => {
      const held = event.ctrlKey || event.altKey || event.shiftKey || event.metaKey;
      if (event.key !== "Enter" || held || event.repeat) return;
      if (!(event.target instanceof HTMLButtonElement)) press.current();
    };
    addEventListener("keydown", onKey);
    return () => removeEventListener("keydown", onKey);
  }, [main]);

  return (
    <PushButton
      className={[main && "main", chosen && "chosen"].filter(Boolean).join(" ") || undefined}
      aria-current={chosen || undefined}
      // The second click of a double click is for the screen before, whose
      // buttons are in the same place.
      onClick={(event) => {
        if (event.detail < 2) onPress();
      }}
    >
      {chosen && (
        <svg viewBox="0 0 14 14" aria-hidden="true">
          <path d="M2.5 7.5l3 3l6-7" />
        </svg>
      )}
      {children}
    </PushButton>
  );
}
