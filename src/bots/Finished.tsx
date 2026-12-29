import { DoneMark } from "../shared/marks/marks";
import type { Known } from "./backend";
import { Did } from "./Line";
import { ofWorker } from "./past";
import { workedFor } from "./work";

type FinishedProps = { worker: Known; onOpen: (id: string) => void };

// Says that the Bot is done with a worker, and opens the conversation with it.
export function Finished({ worker, onOpen }: FinishedProps) {
  const { worker: id, title, worked } = worker;
  const time = workedFor(worked);
  return (
    <div className="steps of-worker finished">
      <button type="button" className="line" onClick={() => onOpen(id)}>
        <span className="mark">
          <DoneMark />
        </span>
        {/* The space is for VoiceOver. */}
        <Did words={ofWorker(title, "を終了しました")} /> {time && <time>{time}</time>}
      </button>
    </div>
  );
}
