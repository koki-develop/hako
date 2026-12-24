import type { ReactNode } from "react";

import "./spoken.css";

type Props = {
  // What is read in the place of what is seen.
  words: string;
  className?: string;
  children: ReactNode;
};

// Text with signs in it, such as a hotkey, which the voice of VoiceOver would pass over.
export function Spoken({ words, className, children }: Props) {
  return (
    <span className={className ? `spoken ${className}` : "spoken"}>
      <span className="spoken-words">{words}</span>
      <span className="spoken-seen" aria-hidden="true">
        {children}
      </span>
    </span>
  );
}
