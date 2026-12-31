import { type ReactNode, useRef, useState } from "react";

import { slide } from "../../shared/motion/slide";
import { useComing } from "../../shared/motion/useComing";
import { Spinner } from "../../shared/ui/Spinner";
import type { Awaited, Passed } from "../backend";
import { Line, useInSight } from "./Line";
import { Markdown } from "./Markdown";
import { ofMessage, type Words } from "./past";
import { useNow } from "./useNow";
import { useText } from "./useText";
import { workedFor } from "./work";

type MessageLineProps = {
  // The names of its classes. With `begins`, it starts something new, as what the user says does.
  kind: "of-message" | "of-message begins" | "of-schedule";
  // Of the other Bot, if it is about one.
  picture?: ReactNode;
  words: Words;
  // While it is open.
  text: string | null;
  onToggle?: () => void;
  // What can be done from beside the line.
  beside?: ReactNode;
  children?: ReactNode;
};

// That a Bot was told something that the user did not write, or had it for another one. It opens
// the text.
export function MessageLine(props: MessageLineProps) {
  const { kind, picture, words, text, onToggle, beside, children } = props;
  const place = useRef<HTMLDivElement>(null);
  useInSight(place, text !== null);
  const slides = useComing(slide);
  return (
    <div className={`steps ${kind}`} ref={place}>
      <div className="head">
        <Line picture={picture} words={words} isOpen={text !== null} onToggle={onToggle}>
          {children}
        </Line>
        {beside}
      </div>
      {text !== null && (
        <div ref={slides} className="answer plan">
          <Markdown text={text} lines />
        </div>
      )}
    </div>
  );
}

type ToldLineProps = {
  picture: ReactNode;
  // Of the Bot.
  name: string;
  text: string;
  onOpened: () => void;
};

// What a worker is told by its Bot.
export function ToldLine({ picture, name, text, onOpened }: ToldLineProps) {
  const [isOpen, setIsOpen] = useState(false);
  const toggle = () => {
    onOpened();
    setIsOpen(!isOpen);
  };
  return (
    <MessageLine
      kind="of-message begins"
      picture={picture}
      words={ofMessage(name, "received")}
      text={isOpen ? text : null}
      onToggle={toggle}
    />
  );
}

type PassedLineProps = {
  // The ID of the conversation.
  talk: string;
  id: string;
  of: Passed;
  // Nothing when the other Bot is gone.
  picture: ReactNode;
  // While the Bot waits for the reply to it.
  awaited: Awaited | undefined;
  onOpened: () => void;
};

// What a Bot sent to another one, or got from it.
export function PassedLine({ talk, id, of, picture, awaited, onOpened }: PassedLineProps) {
  const [text, toggle] = useText(talk, id, onOpened);
  return (
    <MessageLine
      kind={of.did === "received" ? "of-message begins" : "of-message"}
      picture={picture}
      words={ofMessage(of.name, of.did, awaited !== undefined)}
      text={text}
      onToggle={of.output ? toggle : undefined}
    >
      {awaited && <Waits since={awaited.since} />}
    </MessageLine>
  );
}

function Waits({ since }: { since: number }) {
  const time = workedFor(useNow() - since);
  return (
    <span className="waits">
      <Spinner /> {time && <time>{time}</time>}
    </span>
  );
}
