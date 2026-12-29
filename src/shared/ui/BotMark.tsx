import type { Ref } from "react";

import { BOT_MARKS } from "./botMarks";

type BotMarkProps = { mark: number; small?: boolean; ref?: Ref<SVGSVGElement> };

// The mark of a Bot, by its number. One from before there were this many has a mark too.
export function BotMark({ mark, small, ref }: BotMarkProps) {
  const { kind, shapes } = BOT_MARKS[mark % BOT_MARKS.length];
  return (
    <svg
      ref={ref}
      className="bot-mark"
      data-kind={kind}
      data-small={small}
      viewBox="0 0 96 96"
      aria-hidden="true"
    >
      {shapes}
    </svg>
  );
}
