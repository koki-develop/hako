import { type RefCallback, useRef, useState } from "react";

import { slide } from "../../shared/motion/slide";
import { useComing } from "../../shared/motion/useComing";
import { decided, type More } from "../asking/asks";
import type { What } from "../backend";
import { Answers } from "./Answers";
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
  const slides = useComing(slide);
  const it = decided(what);
  if (it === null) return null;
  const toggle = () => {
    onOpened();
    setIsOpen(!isOpen);
  };
  return (
    <div className="steps" ref={place}>
      <Line words={it.words} isOpen={isOpen} onToggle={it.more ? toggle : undefined} />
      {isOpen && it.more && <Said ref={slides} more={it.more} chosen={chosen} />}
    </div>
  );
}

type SaidProps = { ref?: RefCallback<HTMLElement>; more: More; chosen: string[][] | undefined };

function Said({ ref, more, chosen }: SaidProps) {
  if ("code" in more) return <Whole ref={ref} text={more.code} />;
  if ("questions" in more)
    return <Answers ref={ref} questions={more.questions} answers={chosen ?? []} />;
  return (
    <div ref={ref} className="answer plan">
      {"plan" in more ? (
        <Markdown text={more.plan} />
      ) : (
        // In the words of the server, which are no Markdown.
        <p className="as-written">{more.message}</p>
      )}
    </div>
  );
}
