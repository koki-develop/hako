import { memo, type ReactNode, useEffect, useLayoutEffect, useRef } from "react";

import type { Item, Part } from "./backend";
import { Markdown } from "./Markdown";
import type { Talk } from "./talk";
import { workOf } from "./work";
import { Working } from "./Working";

// How far from the bottom still counts as at the bottom, in pixels.
const NEAR = 4;
// How close to the top the user gets before the page asks for what is above it.
const ABOVE = 600;

type ConversationProps = {
  talk: Talk;
  // Counts what the user sent from this window, which is always gone to.
  sent: number;
  // How much of the bottom the box to write in covers.
  covered: number;
  onNearTop: () => void;
};

export function Conversation({ talk, sent, covered, onNearTop }: ConversationProps) {
  const view = useRef<HTMLDivElement>(null);
  const column = useRef<HTMLDivElement>(null);
  // Whether it goes down with what comes. Not while the user reads what is above.
  const follows = useRef(true);
  const seen = useRef({ first: "", height: 0 });

  useLayoutEffect(() => {
    follows.current = true;
  }, [talk.bot, sent]);

  // What was there stays where it is when something comes above it.
  const first = talk.items[0]?.id ?? "";
  useLayoutEffect(() => {
    const box = view.current!;
    if (follows.current) box.scrollTop = box.scrollHeight;
    else if (first !== seen.current.first) {
      box.scrollTop += box.scrollHeight - seen.current.height;
    }
    seen.current = { first, height: box.scrollHeight };
  });

  // The height also changes without a word from Rust: as the window or the box to write
  // in does, or a line of what goes on now comes and goes.
  useEffect(() => {
    const box = view.current!;
    const observer = new ResizeObserver(() => {
      if (follows.current) box.scrollTop = box.scrollHeight;
    });
    observer.observe(box);
    observer.observe(column.current!);
    return () => observer.disconnect();
  }, []);

  const onScroll = () => {
    const { scrollTop, scrollHeight, clientHeight } = view.current!;
    follows.current = scrollHeight - clientHeight - scrollTop <= NEAR;
    if (scrollTop < ABOVE) onNearTop();
  };

  const work = workOf(talk);
  return (
    <div className="conversation" ref={view} onScroll={onScroll}>
      <div className="column" ref={column} style={{ paddingBottom: covered }}>
        {talk.items.map((item) => (
          <Shown key={item.id} item={item} />
        ))}
        {talk.writing !== "" && (
          <div className="answer">
            <Markdown text={talk.writing} unfinished />
          </div>
        )}
        {work && <Working work={work} />}
      </div>
    </div>
  );
}

const Shown = memo(function Shown({ item: { what } }: { item: Item }): ReactNode {
  switch (what.type) {
    case "said":
      return <div className="said">{what.parts.map(said)}</div>;
    case "answer":
      return (
        <div className="answer" data-cut={what.cut}>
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
    // The steps, the questions and what went wrong are yet to come.
    default:
      return null;
  }
});

function said({ type, value }: Part, at: number): ReactNode {
  return type === "command" ? <code key={at}>{value}</code> : <span key={at}>{value}</span>;
}
