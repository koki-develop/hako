import { type ReactNode, useRef, useState } from "react";

import { Line, useInSight } from "./Line";
import { Markdown } from "./Markdown";
import type { Words } from "./past";

type MessageLineProps = {
  // Of who sent it.
  picture: ReactNode;
  words: Words;
  text: string;
  onOpened: () => void;
};

// That a message came which the user did not write. It opens the message.
export function MessageLine({ picture, words, text, onOpened }: MessageLineProps) {
  const [isOpen, setIsOpen] = useState(false);
  const place = useRef<HTMLDivElement>(null);
  useInSight(place, isOpen);
  const toggle = () => {
    onOpened();
    setIsOpen(!isOpen);
  };
  return (
    <div className="steps of-message" ref={place}>
      <Line picture={picture} words={words} isOpen={isOpen} onToggle={toggle} />
      {isOpen && (
        <div className="answer plan">
          <Markdown text={text} lines />
        </div>
      )}
    </div>
  );
}
