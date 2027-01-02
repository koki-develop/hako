import {
  memo,
  type ReactNode,
  type RefCallback,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { CopyButton } from "../../shared/ui/CopyButton";
import { copyText, type Hunk, type Output } from "../backend";
import { linesOf } from "./past";
import { Wrapped } from "./Whole";

type StepOutputProps = {
  ref?: RefCallback<HTMLElement>;
  // The command, when its line does not say all of it.
  command: string | null;
  // None when nothing came out that could be shown.
  output: Output | null;
};

// It can have thousands of lines, and what is around it is drawn again with each piece of
// an answer.
export const StepOutput = memo(function StepOutput({ ref, command, output }: StepOutputProps) {
  if (output?.type === "changes") return <Changes ref={ref} hunks={output.value.hunks} />;
  return (
    <figure ref={ref} className="code output">
      {command !== null && (
        <div className="command whole">
          <Scroller from="start" label="コマンド">
            <Wrapped text={command} />
          </Scroller>
        </div>
      )}
      {output && <Printed text={output.value} label="出力" from="end" />}
    </figure>
  );
});

type PrintedProps = {
  text: string;
  // What it is.
  label: string;
  // What shows of a long one. The result of a command is mostly at the end.
  from: "start" | "end";
};

export function Printed({ text, label, from }: PrintedProps) {
  if (text.trim() === "") return <p>出力はありません</p>;
  return (
    <div className="printed">
      <Scroller from={from} label={label}>
        <pre>{text}</pre>
      </Scroller>
      <CopyButton copy={() => copyText(text)} label={`${label}をコピー`} />
    </div>
  );
}

function Changes({ ref, hunks }: { ref?: RefCallback<HTMLElement>; hunks: Hunk[] }) {
  return (
    <figure ref={ref} className="code changes">
      <Scroller from="start" label="差分">
        <div>
          {hunks.map((hunk, at) => (
            <div key={at} className="hunk">
              {linesOf(hunk).map(({ number, sign, text }, at) => (
                <div key={at} className="row" data-sign={sign}>
                  <i>{number}</i>
                  <b>{sign === "-" ? "−" : sign}</b>
                  {/* A line without a letter would not be copied. */}
                  <span>{text || "\n"}</span>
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
type ScrollerProps = { from: "start" | "end"; label: string; children: ReactNode };

function Scroller({ from, label, children }: ScrollerProps) {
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
  // A command wraps, so it gets higher as the window gets narrower.
  const onSize = useEffectEvent(look);
  useEffect(() => {
    const observer = new ResizeObserver(() => onSize());
    observer.observe(box.current!);
    return () => observer.disconnect();
  }, []);

  return (
    <div
      className="scroller"
      data-from={from}
      data-more={hasMore}
      ref={box}
      onScroll={look}
      role="region"
      aria-label={label}
      // For the keys that scroll.
      tabIndex={0}
    >
      {children}
    </div>
  );
}
