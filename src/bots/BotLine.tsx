import { useRef } from "react";

import { GearMark } from "../shared/marks/marks";
import type { OfBot } from "./backend";
import { keepKeyboard } from "./keyboard";
import { Line, useInSight } from "./Line";
import { ofBot } from "./past";
import { useOutput } from "./useText";

type BotLineProps = {
  // The ID of the conversation.
  talk: string;
  id: string;
  of: OfBot;
  // Shows what the Bot is. Nothing when it is gone.
  onSetup?: () => void;
  onOpened: () => void;
};

// That the Bot made a Bot, or changed one. It opens what changed in what that one is to do.
export function BotLine({ talk, id, of, onSetup, onOpened }: BotLineProps) {
  const [output, toggle] = useOutput(talk, id, onOpened);
  const place = useRef<HTMLDivElement>(null);
  useInSight(place, output !== null);
  const { name, created, added, removed } = of;
  return (
    <div className="steps of-bot" ref={place}>
      <div className="head">
        <Line words={ofBot(of)} isOpen={output !== null} onToggle={of.output ? toggle : undefined}>
          {!created && of.output && (
            <span className="lines">
              {added > 0 && <ins>+{added}</ins>} {removed > 0 && <del>−{removed}</del>}
            </span>
          )}
        </Line>
        {onSetup && (
          <button
            type="button"
            className="to-setup"
            aria-label={`「${name}」の設定`}
            onMouseDown={keepKeyboard}
            onClick={onSetup}
          >
            <GearMark />
          </button>
        )}
      </div>
      {output?.type === "changes" && (
        <figure className="code task-lines">
          {output.value.hunks.map(({ lines }, at) => (
            <div key={at} className="hunk">
              {lines.map((line, at) => (
                <div key={at} data-sign={created ? undefined : line[0]}>
                  {!created && <b>{line[0] === "-" ? "−" : line[0]}</b>}
                  {/* A line without a letter would not be copied. */}
                  <span>{line.slice(1) || "\n"}</span>
                </div>
              ))}
            </div>
          ))}
        </figure>
      )}
    </div>
  );
}
