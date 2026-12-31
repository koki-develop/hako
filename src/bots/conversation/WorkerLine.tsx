import { useRef } from "react";

import { slide } from "../../shared/motion/slide";
import { useComing } from "../../shared/motion/useComing";
import type { Did } from "../backend";
import { Line, useInSight } from "./Line";
import { Markdown } from "./Markdown";
import { ofWorker } from "./past";
import { useText } from "./useText";

type Says = Exclude<Did, "finished">;

const SAYS: Record<Says, string> = {
  started: "を起動しました",
  messaged: "にメッセージを送信しました",
  done: "からメッセージが届きました",
  failed: "でエラーが発生しました",
  notAllowed: "が停止しました",
};

type WorkerLineProps = {
  bot: string;
  id: string;
  title: string;
  did: Says;
  // Whether there is a text to it.
  output: boolean;
  onOpened: () => void;
};

// What the Bot had a worker do, or what came of it. It opens what was said.
export function WorkerLine({ bot, id, title, did, output, onOpened }: WorkerLineProps) {
  const [text, toggle] = useText(bot, id, onOpened);
  const place = useRef<HTMLDivElement>(null);
  useInSight(place, text !== null);
  const slides = useComing(slide);
  return (
    <div className={did === "failed" ? "steps of-worker failed" : "steps of-worker"} ref={place}>
      <Line
        words={ofWorker(title, SAYS[did])}
        isOpen={text !== null}
        onToggle={output ? toggle : undefined}
      />
      {text !== null && (
        <div ref={slides} className="answer plan">
          {did === "failed" ? (
            <p>{text}</p>
          ) : (
            // What the Bot says is written as a message is.
            <Markdown text={text} lines={did !== "done"} />
          )}
        </div>
      )}
    </div>
  );
}
