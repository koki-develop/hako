import { type ReactNode, useCallback, useLayoutEffect, useRef, useState } from "react";

import { slide } from "../../shared/motion/slide";
import { useComing } from "../../shared/motion/useComing";
import type { Output } from "../backend";
import { Line, useInSight } from "./Line";
import {
  closedOne,
  counts,
  isOpen,
  type Opened,
  openedOne,
  type Step,
  title,
  titleOfOne,
  toggled,
  took,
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
  const place = useRef<HTMLDivElement>(null);
  useInSight(place, isListed);
  // One alone is a part of the line once there is another, which nobody closed.
  const wasAlone = useRef(isAlone);
  useLayoutEffect(() => {
    wasAlone.current = isAlone;
  });
  const opens = useCallback((el: HTMLElement, isNew: boolean) => {
    const leave = slide(el, isNew);
    return () => {
      if (!wasAlone.current) leave();
    };
  }, []);
  const slides = useComing(opens);
  return (
    <div className="steps" ref={place}>
      {!isAlone && (
        <Line
          words={title(steps)}
          isOpen={isListed}
          onToggle={() => onOpened(toggled(opened, steps))}
        >
          <Sums steps={steps} />
        </Line>
      )}
      {(isAlone || isListed) && (
        // Safari takes a list without marks for none.
        // oxlint-disable-next-line jsx-a11y/no-redundant-roles
        <ul ref={slides} role="list" key="list">
          {steps.map((step) => (
            <OneStep
              key={step.id}
              step={step}
              all={steps}
              output={opened.alone.get(step.id)}
              onOpen={() => {
                if (step.what.end.output) onOpen(step.id);
                else onOpened(openedOne(opened, step.id, null));
              }}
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
  // None for what is closed, and null when only the command is there to show.
  output: Output | null | undefined;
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
  useInSight(item, isOpen, !isWhole);
  const slides = useComing(slide);

  const command = tool.type === "run" ? tool.command.trim() : null;
  const isSaid = output !== null && isWhole && !command?.includes("\n");
  return (
    <li ref={item}>
      <Line
        words={titleOfOne(step, all)}
        isOpen={isOpen}
        onToggle={end.output || command !== null ? (isOpen ? onClose : onOpen) : undefined}
      >
        <Sums steps={[step]} />
      </Line>
      {isOpen && <StepOutput ref={slides} command={isSaid ? null : command} output={output} />}
    </li>
  );
}

// How much was done, and how it went. What is between them is for VoiceOver, which would
// read "−1" and "1件" as one.
function Sums({ steps }: { steps: Step[] }): ReactNode {
  const { added, removed, failed } = counts(steps);
  const isOne = steps.length === 1;
  const time = took(steps);
  const long = time === null ? null : duration(time);
  return (
    <>
      {" "}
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
}
