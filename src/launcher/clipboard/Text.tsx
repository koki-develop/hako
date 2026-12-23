import { type CSSProperties, useEffect, useRef, useState } from "react";

import type { Mark } from "../backend";
import { Marked } from "./Marked";
import { type Part as PartOf, partsOf } from "./parts";

// A text, with what was found in it marked. A long one is in parts, of which WebKit
// lays out those near the window alone: a megabyte at once takes it about half a
// second.
export function Text({ text, marks }: { text: string; marks: Mark[] }) {
  return partsOf(text, marks).map((part) => <Part key={part.start} part={part} />);
}

// A part has its marks while WebKit lays it out: a letter can be in a megabyte a
// hundred thousand times. The first is in sight when the clip comes.
function Part({ part }: { part: PartOf }) {
  const ref = useRef<HTMLDivElement>(null);
  const [near, setNear] = useState(part.start === 0);

  useEffect(() => {
    const element = ref.current;
    const follow = (event: Event) =>
      setNear(!(event as ContentVisibilityAutoStateChangeEvent).skipped);
    element?.addEventListener("contentvisibilityautostatechange", follow);
    return () => element?.removeEventListener("contentvisibilityautostatechange", follow);
  }, []);

  return (
    <div ref={ref} className="part" style={{ "--lines": part.lines } as CSSProperties}>
      {near ? <Marked {...part} /> : part.text}
    </div>
  );
}
