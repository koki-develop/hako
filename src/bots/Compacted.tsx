import { useState } from "react";

import { outputOfStep } from "./backend";
import { Line } from "./Line";
import { Markdown } from "./Markdown";
import { duration } from "./work";

type CompactedProps = {
  bot: string;
  id: string;
  // How long it took, in milliseconds.
  took: number | null;
  onOpened: () => void;
};

// From here on, Claude knows a summary of what is above, which the line opens.
export function Compacted({ bot, id, took, onOpened }: CompactedProps) {
  const [summary, setSummary] = useState<string | null>(null);
  const toggle = async () => {
    const output = summary === null ? await outputOfStep(bot, id) : null;
    onOpened();
    setSummary(output?.type === "text" ? output.value : null);
  };
  const long = took === null ? null : duration(took);
  return (
    <div className="steps compacted">
      <Line
        words={[{ text: "コンテキストを圧縮しました" }]}
        isOpen={summary !== null}
        onToggle={toggle}
      >
        {long && <> </>}
        {long && <time>{long}</time>}
      </Line>
      {summary !== null && (
        <div className="answer plan">
          <Markdown text={summary} />
        </div>
      )}
    </div>
  );
}
