import { useRef, useState } from "react";

import { Answers } from "./Answers";
import { decided } from "./asks";
import type { What } from "./backend";
import { Line, useInSight } from "./Line";
import { Markdown } from "./Markdown";
import { Whole } from "./Whole";

type DecidedProps = {
  what: What;
  // What the user had chosen before going on without an answer.
  chosen: string[][] | undefined;
  onOpened: () => void;
};

// What stays of a question that the user did not say yes to, and of each plan.
export function Decided({ what, chosen, onOpened }: DecidedProps) {
  const [isOpen, setIsOpen] = useState(false);
  const place = useRef<HTMLDivElement>(null);
  useInSight(place, isOpen);
  const it = decided(what);
  if (it === null) return null;
  const toggle = () => {
    onOpened();
    setIsOpen(!isOpen);
  };
  return (
    <div className="steps" ref={place}>
      <Line words={it.words} isOpen={isOpen} onToggle={it.more ? toggle : undefined} />
      {isOpen && it.more && "code" in it.more && <Whole text={it.more.code} />}
      {isOpen && it.more && "plan" in it.more && (
        <div className="answer plan">
          <Markdown text={it.more.plan} />
        </div>
      )}
      {isOpen && it.more && "questions" in it.more && (
        <Answers questions={it.more.questions} answers={chosen ?? []} />
      )}
    </div>
  );
}
