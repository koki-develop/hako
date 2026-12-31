import { useRef } from "react";

import { slide } from "../../shared/motion/slide";
import { useComing } from "../../shared/motion/useComing";
import { Line, useInSight } from "./Line";
import { Printed } from "./StepOutput";
import { UNKNOWN } from "./talk";
import { useText } from "./useText";

type UnknownProps = {
  bot: string;
  id: string;
  onOpened: () => void;
};

// The Bot said something that Hako does not know how to show. The line opens it as it came.
export function Unknown({ bot, id, onOpened }: UnknownProps) {
  const [text, toggle] = useText(bot, id, onOpened);
  const place = useRef<HTMLDivElement>(null);
  useInSight(place, text !== null);
  const slides = useComing(slide);
  return (
    <div className="steps" ref={place}>
      <Line words={[{ text: UNKNOWN }]} isOpen={text !== null} onToggle={toggle} />
      {text !== null && (
        <figure ref={slides} className="code output">
          <Printed text={text} label="返答" from="start" />
        </figure>
      )}
    </div>
  );
}
