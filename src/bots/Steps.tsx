import { type ReactNode, useLayoutEffect, useRef, useState } from "react";

import type { Output } from "./backend";
import { Chevron } from "./marks";
import {
  closedOne,
  counts,
  isOpen,
  type Opened,
  type Step,
  title,
  titleOfOne,
  toggled,
  took,
  type Words,
} from "./past";
import { StepOutput } from "./StepOutput";
import { duration } from "./work";

type StepsProps = {
  steps: Step[];
  opened: Opened;
  onOpened: (opened: Opened) => void;
  // Opens what came out of one, once it is there.
  onOpen: (id: string) => void;
};

// What the Bot did between two things that were said. One alone needs no line above it.
export function Steps({ steps, opened, onOpened, onOpen }: StepsProps) {
  const isAlone = steps.length === 1;
  const isListed = isOpen(opened, steps);
  return (
    <div className="steps">
      {!isAlone && (
        <Line
          words={title(steps)}
          steps={steps}
          isOpen={isListed}
          onToggle={() => onOpened(toggled(opened, steps))}
        />
      )}
      {(isAlone || isListed) && (
        // Safari takes a list without marks for none.
        // oxlint-disable-next-line jsx-a11y/no-redundant-roles
        <ul role="list" key="list">
          {steps.map((step) => (
            <OneStep
              key={step.id}
              step={step}
              all={steps}
              output={opened.alone.get(step.id)}
              onOpen={() => onOpen(step.id)}
              onClose={() => onOpened(closedOne(opened, steps, step.id))}
            />
          ))}
        </ul>
      )}
    </div>
  );
}

type OneStepProps = {
  step: Step;
  all: Step[];
  output: Output | undefined;
  onOpen: () => void;
  onClose: () => void;
};

function OneStep({ step, all, output, onOpen, onClose }: OneStepProps) {
  const { tool, end } = step.what;
  const isOpen = output !== undefined;
  const item = useRef<HTMLLIElement>(null);
  // Whether the line says all of the command, which is not said again below it then.
  const [isWhole, setIsWhole] = useState(true);
  useLayoutEffect(() => {
    const code = item.current!.querySelector("code");
    if (isOpen && code) setIsWhole(code.scrollWidth <= code.clientWidth);
  }, [isOpen]);

  const command = tool.type === "run" ? tool.command.trim() : null;
  const said = command !== null && (!isWhole || command.includes("\n")) ? command : null;
  return (
    <li ref={item}>
      <Line
        words={titleOfOne(step, all)}
        steps={[step]}
        isOpen={isOpen}
        onToggle={end.output ? (isOpen ? onClose : onOpen) : undefined}
      />
      {isOpen && <StepOutput command={said} output={output} />}
    </li>
  );
}

type LineProps = { words: Words; steps: Step[]; isOpen: boolean; onToggle?: () => void };

function Line({ words, steps, isOpen, onToggle }: LineProps) {
  const { added, removed, failed } = counts(steps);
  const isOne = steps.length === 1;
  const time = took(steps);
  const long = time === null ? null : duration(time);
  // What is between them is for VoiceOver, which would read "−1" and "1件" as one.
  const inside: ReactNode = (
    <>
      <span className="mark">{onToggle && <Chevron />}</span>
      <span className="did">
        {words.map((part, at) =>
          "code" in part ? <code key={at}>{part.code}</code> : <span key={at}>{part.text}</span>,
        )}
      </span>{" "}
      {added + removed > 0 && (
        <span className="lines">
          {added > 0 && <ins>+{added}</ins>} {removed > 0 && <del>−{removed}</del>}
        </span>
      )}{" "}
      {failed > 0 && <em>{isOne ? "失敗しました" : `${failed}件失敗しました`}</em>}{" "}
      {isOne && steps[0].what.end.outcome === "stopped" && <span>停止しました</span>}{" "}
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
