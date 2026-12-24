import type { Finished as Worker } from "./backend";
import { DoneMark } from "./marks";
import { workedFor } from "./work";

type FinishedProps = { worker: Worker | undefined; onOpen: (id: string) => void };

// Says that the Bot is done with a worker, and opens the conversation with it.
export function Finished({ worker, onOpen }: FinishedProps) {
  // It can be known a moment later than that the Bot is done with it.
  if (!worker) return null;
  const { worker: id, title, worked } = worker;
  const time = workedFor(worked);
  return (
    <div className="steps finished">
      <button type="button" className="line" onClick={() => onOpen(id)}>
        <span className="mark" role="img" aria-label="完了">
          <DoneMark />
        </span>
        {/* The space is for VoiceOver. */}
        <span className="title">{title}</span> {time && <time>{time}</time>}
      </button>
    </div>
  );
}
