import type { ReactNode } from "react";

import { Spinner } from "./Spinner";

import "./working.css";

// A line that says what goes on.
export function Underway({ children }: { children?: ReactNode }) {
  return (
    <div className="working">
      <Spinner />
      {children}
    </div>
  );
}

// What is waited for, such as a download, and how far it is.
export function HeldUp({ says, soFar }: { says: string; soFar: string | null }) {
  return (
    <Underway>
      <span>{says}</span>
      {soFar && <span className="so-far">{soFar}</span>}
    </Underway>
  );
}
