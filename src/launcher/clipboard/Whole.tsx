import type { ReactNode, RefObject } from "react";

import type { WholeClip } from "../backend";

type Props = { clip: WholeClip | undefined; scrollerRef: RefObject<HTMLDivElement | null> };

// The whole of the selected clip, with what was found in it marked.
export function Whole({ clip, scrollerRef }: Props) {
  return (
    <div ref={scrollerRef} className="whole" role="region" aria-label="内容">
      {clip && marked(clip)}
    </div>
  );
}

function marked({ text, marks }: WholeClip): ReactNode[] {
  const parts: ReactNode[] = [];
  let from = 0;
  for (const { start, end } of marks) {
    parts.push(text.slice(from, start), <mark key={start}>{text.slice(start, end)}</mark>);
    from = end;
  }
  parts.push(text.slice(from));
  return parts;
}
