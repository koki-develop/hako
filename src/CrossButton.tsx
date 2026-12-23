import type { ComponentProps } from "react";

import "./cross.css";

// A round button that takes away what it is in.
export function CrossButton(props: ComponentProps<"button">) {
  return (
    <button type="button" className="cross" {...props}>
      <svg viewBox="0 0 12 12" aria-hidden="true">
        <path d="M3.8 3.8l4.4 4.4M8.2 3.8l-4.4 4.4" />
      </svg>
    </button>
  );
}
