import {
  type CSSProperties,
  memo,
  type ReactNode,
  type RefObject,
  useEffect,
  useRef,
  useState,
} from "react";

import type { WholeClip } from "../backend";
import { type Part as PartOf, partsOf } from "./parts";

type Props = { clip: WholeClip | undefined; scrollerRef: RefObject<HTMLDivElement | null> };

// The whole of the selected clip, with what was found in it marked. A long one
// is in parts, of which WebKit lays out those near the window alone: a megabyte at
// once takes it about half a second.
export const Whole = memo(function Whole({ clip, scrollerRef }: Props) {
  return (
    <div ref={scrollerRef} className="whole" role="region" aria-label="内容">
      {clip && partsOf(clip.text, clip.marks).map((part) => <Part key={part.start} part={part} />)}
    </div>
  );
});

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
      {near ? marked(part) : part.text}
    </div>
  );
}

function marked({ text, marks }: PartOf): ReactNode[] {
  const parts: ReactNode[] = [];
  let from = 0;
  for (const { start, end } of marks) {
    parts.push(text.slice(from, start), <mark key={start}>{text.slice(start, end)}</mark>);
    from = end;
  }
  parts.push(text.slice(from));
  return parts;
}
