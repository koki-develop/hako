import { useRef } from "react";

import type { Did } from "./backend";
import { Line, useInSight } from "./Line";
import { Markdown } from "./Markdown";
import { useText } from "./useText";

const SAYS: Partial<Record<Did, string>> = {
  started: "を起動しました",
  messaged: "にメッセージを送信しました",
  done: "からメッセージが届きました",
};

type WorkerLineProps = {
  bot: string;
  id: string;
  title: string;
  did: Did;
  // Whether there is a text to it.
  output: boolean;
  onOpened: () => void;
};

// What the Bot had a worker do, or what came of it. It opens what was said.
export function WorkerLine({ bot, id, title, did, output, onOpened }: WorkerLineProps) {
  const [text, toggle] = useText(bot, id, onOpened);
  const place = useRef<HTMLDivElement>(null);
  useInSight(place, text !== null);
  const says = SAYS[did];
  if (says === undefined) return null;
  return (
    <div className="steps of-worker" ref={place}>
      <Line
        words={[{ text: "「" }, { text: title }, { text: `」のワーカー${says}` }]}
        isOpen={text !== null}
        onToggle={output ? toggle : undefined}
      />
      {text !== null && (
        <div className="answer plan">
          {/* What the Bot says is written as a message is. */}
          <Markdown text={text} lines={did !== "done"} />
        </div>
      )}
    </div>
  );
}
