import { useRef } from "react";

import { Line, useInSight } from "./Line";
import { Printed } from "./StepOutput";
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
  return (
    <div className="steps" ref={place}>
      <Line
        words={[{ text: "Hako が対応していない形式の返答です" }]}
        isOpen={text !== null}
        onToggle={toggle}
      />
      {text !== null && (
        <figure className="code output">
          <Printed text={text} label="返答" from="start" />
        </figure>
      )}
    </div>
  );
}
