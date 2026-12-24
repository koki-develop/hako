import { memo, type ReactNode, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import { type Item, outputOfStep, type Part } from "./backend";
import { Markdown } from "./Markdown";
import { plain } from "./markup";
import { NOTHING_OPEN, openedOne, type Opened, partsOf } from "./past";
import { Steps } from "./Steps";
import { lastAnswer, type Talk } from "./talk";
import { workOf } from "./work";
import { Working } from "./Working";

// How far from the bottom still counts as at the bottom, in pixels.
const NEAR = 4;
// How close to the top the user gets before the page asks for what is above it.
const ABOVE = 600;

type ConversationProps = {
  talk: Talk;
  name: string;
  atWork: boolean;
  // Counts what the user sent from this window, which is always gone to.
  sent: number;
  // How much of the bottom the box to write in covers.
  covered: number;
  onNearTop: () => void;
};

export function Conversation({ talk, name, atWork, sent, covered, onNearTop }: ConversationProps) {
  const view = useRef<HTMLDivElement>(null);
  const column = useRef<HTMLDivElement>(null);
  // Whether it goes down with what comes. Not while the user reads what is above.
  const follows = useRef(true);
  const seen = useRef({ first: "", height: 0, top: 0 });

  useLayoutEffect(() => {
    follows.current = true;
  }, [talk.bot, sent]);

  // Opening something stops it, though the bottom may be in sight all the same.
  useLayoutEffect(() => {
    const { height, top } = seen.current;
    if (height - view.current!.clientHeight - top <= NEAR) follows.current = true;
  }, [talk]);

  // What was there stays where it is when something comes above it.
  const first = talk.items[0]?.id ?? "";
  useLayoutEffect(() => {
    const box = view.current!;
    if (follows.current) box.scrollTop = box.scrollHeight;
    else if (first !== seen.current.first) {
      box.scrollTop += box.scrollHeight - seen.current.height;
    }
    seen.current = { first, height: box.scrollHeight, top: box.scrollTop };
    // Also when there is too little to scroll, as not everything is shown.
    if (box.scrollTop < ABOVE) onNearTop();
  });

  // The height also changes without a word from Rust: as the window or the box to write
  // in does, or a line of what goes on now comes and goes.
  useEffect(() => {
    const box = view.current!;
    const observer = new ResizeObserver(() => {
      if (follows.current) box.scrollTop = box.scrollHeight;
      seen.current.height = box.scrollHeight;
    });
    observer.observe(box);
    observer.observe(column.current!);
    return () => observer.disconnect();
  }, []);

  const onScroll = () => {
    const { scrollTop, scrollHeight, clientHeight } = view.current!;
    // More can have come below since it went to the bottom, which is not the user.
    if (scrollHeight - clientHeight - scrollTop <= NEAR) follows.current = true;
    else if (scrollTop < seen.current.top) follows.current = false;
    seen.current.top = scrollTop;
    if (scrollTop < ABOVE) onNearTop();
  };

  // What is opened stays where it is, and goes on below.
  const [opened, setOpened] = useState(NOTHING_OPEN);
  const onOpened = (opened: Opened | ((opened: Opened) => Opened)) => {
    follows.current = false;
    setOpened(opened);
  };
  const onOpen = async (step: string) => {
    const output = await outputOfStep(talk.bot, step);
    if (output) onOpened((opened) => openedOne(opened, step, output));
  };

  const parts = useMemo(() => partsOf(talk.items), [talk.items]);
  const work = workOf(talk, atWork);
  return (
    <div
      className="conversation"
      ref={view}
      onScroll={onScroll}
      role="region"
      aria-label={name}
      // For the keys that scroll.
      tabIndex={0}
    >
      <div className="column" ref={column} style={{ paddingBottom: covered }}>
        {parts.map((part) =>
          part.type === "item" ? (
            <Shown key={part.id} item={part.item} name={name} />
          ) : (
            <Steps
              key={part.id}
              steps={part.steps}
              opened={opened}
              onOpened={onOpened}
              onOpen={onOpen}
            />
          ),
        )}
        {talk.writing !== "" && (
          <div className="answer">
            <Markdown text={talk.writing} unfinished />
          </div>
        )}
        {work && <Working work={work} />}
      </div>
      <ReadOut text={lastAnswer(talk.items)} />
    </div>
  );
}

// VoiceOver reads each answer out once it is there whole.
const ReadOut = memo(function ReadOut({ text }: { text: string }) {
  return (
    <p className="read-out" role="status">
      {plain(text)}
    </p>
  );
});

type ShownProps = { item: Item; name: string };

const Shown = memo(function Shown({ item: { what }, name }: ShownProps): ReactNode {
  switch (what.type) {
    case "said":
      return (
        <div className="said" role="group" aria-label="自分">
          {what.parts.map(said)}
        </div>
      );
    case "answer":
      return (
        <div className="answer" role="group" aria-label={name} data-cut={what.cut}>
          <Markdown text={what.cut ? `${what.text}…` : what.text} />
        </div>
      );
    case "printed":
      return (
        <div className="answer">
          <Markdown text={what.text} />
        </div>
      );
    case "cleared":
      return <hr className="cleared" />;
    // The questions and what went wrong are yet to come.
    default:
      return null;
  }
});

function said({ type, value }: Part, at: number): ReactNode {
  return type === "command" ? <code key={at}>{value}</code> : <span key={at}>{value}</span>;
}
