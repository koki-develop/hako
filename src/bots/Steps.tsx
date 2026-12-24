import { useLayoutEffect, useRef, useState } from "react";

import type { Output } from "./backend";
import { Chevron } from "./marks";
import {
  counts,
  type Opened,
  type Step,
  title,
  titleOfOne,
  toggled,
  toggledOne,
  took,
  type Words,
} from "./past";
import { StepOutput } from "./StepOutput";
import { duration } from "./work";

type StepsProps = {
  steps: Step[];
  opened: Opened;
  onOpened: (opened: Opened) => void;
  onOutput: (step: string) => Promise<Output | null>;
};

// What the Bot did between two things that were said. With only one there is no list to
// open, and its line opens what came out.
export function Steps({ steps, opened, onOpened, onOutput }: StepsProps) {
  const isOpen = steps.some(({ id }) => opened.together.has(id));
  const one = (step: Step) => (
    <OneStep
      key={step.id}
      step={step}
      all={steps}
      isOpen={opened.alone.has(step.id)}
      onToggle={() => onOpened(toggledOne(opened, steps, step.id))}
      onOutput={onOutput}
    />
  );

  if (steps.length === 1) return <div className="steps">{one(steps[0])}</div>;
  return (
    <div className="steps">
      <Line
        words={title(steps)}
        steps={steps}
        isOpen={isOpen}
        onToggle={() => onOpened(toggled(opened, steps))}
      />
      {isOpen && (
        <ul>
          {steps.map((step) => (
            <li key={step.id}>{one(step)}</li>
          ))}
        </ul>
      )}
    </div>
  );
}

type OneStepProps = {
  step: Step;
  all: Step[];
  isOpen: boolean;
  onToggle: () => void;
  onOutput: StepsProps["onOutput"];
};

function OneStep({ step, all, isOpen, onToggle, onOutput }: OneStepProps) {
  const { tool, end } = step.what;
  const line = useRef<HTMLDivElement>(null);
  // Whether the line says all of the command, which is not said again below it then.
  const [isWhole, setIsWhole] = useState(true);
  useLayoutEffect(() => {
    const code = line.current!.querySelector("code");
    if (isOpen && code) setIsWhole(code.scrollWidth <= code.clientWidth);
  }, [isOpen]);

  const command = tool.type === "run" ? tool.command.trim() : null;
  const said = command !== null && (!isWhole || command.includes("\n")) ? command : null;
  return (
    <>
      <div ref={line}>
        <Line
          words={titleOfOne(step, all)}
          steps={[step]}
          isOpen={isOpen}
          onToggle={end.output ? onToggle : undefined}
        />
      </div>
      {isOpen && <StepOutput command={said} onOutput={() => onOutput(step.id)} />}
    </>
  );
}

type LineProps = { words: Words; steps: Step[]; isOpen: boolean; onToggle?: () => void };

function Line({ words, steps, isOpen, onToggle }: LineProps) {
  const { added, removed, failed } = counts(steps);
  const time = took(steps);
  const long = time === null ? null : duration(time);
  const inside = (
    <>
      <span className="mark">{onToggle && <Chevron />}</span>
      <span className="did">
        {words.map((part, at) =>
          "code" in part ? <code key={at}>{part.code}</code> : <span key={at}>{part.text}</span>,
        )}
      </span>
      {added + removed > 0 && (
        <span className="lines">
          {added > 0 && <ins>+{added}</ins>}
          {removed > 0 && <del>−{removed}</del>}
        </span>
      )}
      {failed > 0 && <em>{steps.length === 1 ? "失敗しました" : `${failed}件失敗しました`}</em>}
      {long && <time>{long}</time>}
    </>
  );
  if (!onToggle) return <div className="line">{inside}</div>;
  return (
    <button type="button" className="line" aria-expanded={isOpen} onClick={onToggle}>
      {inside}
    </button>
  );
}
