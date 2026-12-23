import type { CSSProperties, ReactNode, RefObject } from "react";

import type { WholeClip } from "../backend";
import { type Part, partsOf } from "./parts";

type Props = { clip: WholeClip | undefined; scrollerRef: RefObject<HTMLDivElement | null> };

// The whole of the selected clip, with what was found in it marked. A long one
// is in parts, of which WebKit lays out those near the window alone: a megabyte at
// once takes it about half a second.
export function Whole({ clip, scrollerRef }: Props) {
  return (
    <div ref={scrollerRef} className="whole" role="region" aria-label="内容">
      {clip &&
        partsOf(clip.text, clip.marks).map((part) => (
          <div key={part.start} className="part" style={{ "--lines": part.lines } as CSSProperties}>
            {marked(part)}
          </div>
        ))}
    </div>
  );
}

function marked({ text, marks }: Part): ReactNode[] {
  const parts: ReactNode[] = [];
  let from = 0;
  for (const { start, end } of marks) {
    parts.push(text.slice(from, start), <mark key={start}>{text.slice(start, end)}</mark>);
    from = end;
  }
  parts.push(text.slice(from));
  return parts;
}
