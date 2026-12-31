import { type ReactNode, useRef, useState } from "react";

import { slide } from "../../shared/motion/slide";
import { useComing } from "../../shared/motion/useComing";
import { Line, useInSight } from "./Line";
import { Markdown } from "./Markdown";
import { ofMessage, type Shown, type Words } from "./past";
import { useText } from "./useText";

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
  // The name of the other Bot.
  name: string;
  did: Shown;
  // Whether there is a text to it.
  output: boolean;
  // Nothing when the other Bot is gone.
  picture: ReactNode;
  onOpened: () => void;
};

// What a Bot sent to another one, or got from it.
export function PassedLine(props: PassedLineProps) {
  const { talk, id, name, did, output, picture, onOpened } = props;
  const [text, toggle] = useText(talk, id, onOpened);
  return (
    <MessageLine
      kind={did === "received" ? "of-message begins" : "of-message"}
      picture={picture}
      words={ofMessage(name, did)}
      text={text}
      onToggle={output ? toggle : undefined}
    />
  );
}
