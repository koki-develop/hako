import type { What } from "../backend";
import { ClockMark } from "../marks/marks";
import { MessageLine } from "./MessageLine";
import { ofSchedule, ofScheduled } from "./past";
import { useText } from "./useText";
import { beganAt } from "./work";

type ScheduleLineProps = {
  // The ID of the conversation.
  talk: string;
  id: string;
  at: string | null;
  what: Extract<What, { type: "schedule" | "scheduled" }>;
  onOpened: () => void;
};

// That the Bot made a schedule, or changed or deleted one, or that it began with one as its time
// came. It opens what is to be done.
export function ScheduleLine({ talk, id, at, what, onOpened }: ScheduleLineProps) {
  const [text, toggle] = useText(talk, id, onOpened);
  const opens = { text, onToggle: what.output ? toggle : undefined };
  if (what.type === "scheduled") {
    return (
      <MessageLine
        kind="of-message begins"
        picture={<ClockMark />}
        words={ofScheduled(what.name)}
        {...opens}
      >
        <time className="when">{beganAt(at, what.due)}</time>
      </MessageLine>
    );
  }
  return (
    <MessageLine kind="of-schedule" words={ofSchedule(what)} {...opens}>
      {what.did !== "deleted" && <span className="when">{what.when}</span>}
    </MessageLine>
  );
}
