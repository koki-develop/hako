import { slide } from "../../shared/motion/slide";
import { useComing } from "../../shared/motion/useComing";
import { Line } from "./Line";
import { Markdown } from "./Markdown";
import { useText } from "./useText";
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
  const [summary, toggle] = useText(bot, id, onOpened);
  const slides = useComing(slide);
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
        <div ref={slides} className="answer plan">
          <Markdown text={summary} />
        </div>
      )}
    </div>
  );
}
