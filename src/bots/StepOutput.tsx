import {
  type ReactNode,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import type { Hunk, Output } from "./backend";
import { CopyButton } from "./CopyButton";
import { linesOf } from "./past";

type StepOutputProps = {
  // The command, when its line does not say all of it.
  command: string | null;
  onOutput: () => Promise<Output | null>;
};

export function StepOutput({ command, onOutput }: StepOutputProps) {
  const [output, setOutput] = useState<Output | null>();
  const read = useEffectEvent(onOutput);
  useEffect(() => {
    let isGone = false;
    void read().then((output) => {
      if (!isGone) setOutput(output);
    });
    return () => {
      isGone = true;
    };
  }, []);

  if (!output) return null;
  if (output.type === "changes") return <Changes hunks={output.value.hunks} />;
  return (
    <figure className="code output">
      {command !== null && <pre className="command">{command}</pre>}
      <Printed text={output.value} />
    </figure>
  );
}

// The result is mostly at the end, so that is what shows of a long one.
function Printed({ text }: { text: string }) {
  if (text.trim() === "") return <p>出力はありません</p>;
  return (
    <div className="printed">
      <Scroller from="end">
        <pre>{text}</pre>
      </Scroller>
      <CopyButton text={text} label="出力をコピー" />
    </div>
  );
}

function Changes({ hunks }: { hunks: Hunk[] }) {
  return (
    <figure className="code changes">
      <Scroller from="start">
        <div>
          {hunks.map((hunk, at) => (
            <div key={at} className="hunk">
              {linesOf(hunk).map(({ number, sign, text }, at) => (
                <div key={at} className="row" data-sign={sign}>
                  <i>{number}</i>
                  <b>{sign === "-" ? "−" : sign}</b>
                  <span>{text}</span>
                </div>
              ))}
            </div>
          ))}
        </div>
      </Scroller>
    </figure>
  );
}

// Fades out at the edge where there is more: above when it begins at its end, and below
// when it begins at its start.
function Scroller({ from, children }: { from: "start" | "end"; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const [hasMore, setHasMore] = useState(false);
  const look = () => {
    const { scrollTop, scrollHeight, clientHeight } = box.current!;
    setHasMore((from === "end" ? scrollTop : scrollHeight - clientHeight - scrollTop) > 1);
  };
  const begin = useEffectEvent(() => {
    if (from === "end") box.current!.scrollTop = box.current!.scrollHeight;
    look();
  });
  useLayoutEffect(() => begin(), []);

  return (
    <div className="scroller" data-from={from} data-more={hasMore} ref={box} onScroll={look}>
      {children}
    </div>
  );
}
