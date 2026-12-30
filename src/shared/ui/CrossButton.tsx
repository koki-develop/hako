import type { ComponentProps } from "react";

import { PushButton } from "./buttons";

import "./cross.css";

// A round button that takes away what it is in.
export function CrossButton({ onClick, ...props }: ComponentProps<"button">) {
  return (
    <PushButton
      className="cross"
      {...props}
      // Not the second click of a double click: what moved up into its place may have one too.
      onClick={(event) => {
        if (event.detail < 2) onClick?.(event);
      }}
    >
      <svg viewBox="0 0 12 12" aria-hidden="true">
        <path d="M3.8 3.8l4.4 4.4M8.2 3.8l-4.4 4.4" />
      </svg>
    </PushButton>
  );
}
