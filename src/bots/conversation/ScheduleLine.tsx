import type { What } from "../backend";
import { ClockMark } from "../marks/marks";
import { MessageLine } from "./MessageLine";
import { ofSchedule, ofScheduled } from "./past";
import { ToSetup } from "./ToSetup";
import { useText } from "./useText";
import { beganAt } from "./work";

type ScheduleLineProps = {
  // The ID of the conversation.
  talk: string;
  id: string;
  at: string | null;
  what: Extract<What, { type: "schedule" | "scheduled" }>;
  // The name of the Bot.
  name: string;
  // Shows what the Bot is, where its schedules are.
  onSetup: () => void;
  onOpened: () => void;
};

// That the Bot made a schedule, or changed or deleted one, or that it began with one as its time
// came. It opens what is to be done.
export function ScheduleLine(props: ScheduleLineProps) {
  const { talk, id, at, what, name, onSetup, onOpened } = props;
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
  const isThere = what.did !== "deleted";
  return (
    <MessageLine
      kind="of-schedule"
      words={ofSchedule(what)}
      {...opens}
      beside={isThere && <ToSetup name={name} onPress={onSetup} />}
    >
      {isThere && <span className="when">{what.when}</span>}
    </MessageLine>
  );
}
