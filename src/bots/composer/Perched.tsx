import { useCallback } from "react";

import { BotMark } from "../../shared/ui/BotMark";
import type { Row } from "../backend";
import type { Lively } from "../marks/lively";

type PerchedProps = {
  bot: Row;
  // It stays in the page when it is down, so that it can go there and come back.
  isUp: boolean;
  lively: Lively;
};

// The Bot on the box to write to it in, which looks at where the text begins.
export function Perched({ bot: { id, mark }, isUp, lively }: PerchedProps) {
  // Another function each time would take the mark away and bring it back at each draw.
  const ref = useCallback((svg: SVGSVGElement) => lively.perches(id, svg), [id, lively]);
  return (
    <div className="perched" data-up={isUp}>
      <BotMark mark={mark} ref={isUp ? ref : undefined} />
    </div>
  );
}
