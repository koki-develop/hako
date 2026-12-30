import { type ReactNode, useRef, useState } from "react";

import type { Awaited, Passed } from "../backend";
import { Spinner } from "../marks/marks";
import { Line, useInSight } from "./Line";
import { Markdown } from "./Markdown";
import { ofMessage, type Words } from "./past";
import { useNow } from "./useNow";
import { useText } from "./useText";
import { workedFor } from "./work";

type MessageLineProps = {
  // Of the other Bot.
  picture: ReactNode;
  words: Words;
  // Whether it starts something new, as what the user says does.
  begins: boolean;
  // While it is open.
  text: string | null;
  onToggle?: () => void;
  children?: ReactNode;
};

// That a message went between a Bot and another one, or a worker, which the user did not write.
// It opens the message.
function MessageLine({ picture, words, begins, text, onToggle, children }: MessageLineProps) {
  const place = useRef<HTMLDivElement>(null);
  useInSight(place, text !== null);
  return (
    <div className={begins ? "steps of-message begins" : "steps of-message"} ref={place}>
      <Line picture={picture} words={words} isOpen={text !== null} onToggle={onToggle}>
        {children}
      </Line>
      {text !== null && (
        <div className="answer plan">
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
      picture={picture}
      words={ofMessage(name, "received")}
      begins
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
      picture={picture}
      words={ofMessage(of.name, of.did, awaited !== undefined)}
      begins={of.did === "received"}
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
