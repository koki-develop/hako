import { type KeyboardEvent, type RefObject, useEffectEvent, useLayoutEffect, useRef } from "react";

import { isComposing } from "../keys";
import type { Choice } from "./backend";
import { choose, type Choosing, isAnswered, isDone, next, write } from "./choosing";
import { Chevron, DoneMark } from "./marks";

type ChoicesProps = {
  questions: Choice[];
  choosing: Choosing;
  onChoosing: (choosing: Choosing) => void;
  frame: RefObject<HTMLFormElement | null>;
  onSend: () => void;
  onBack: () => void;
};

// The questions of a Bot, one at a time, each with its options and a line for other words.
export function Choices({ questions, choosing, onChoosing, frame, onSend, onBack }: ChoicesProps) {
  const { page, chosen } = choosing;
  const question = questions[page];
  const now = chosen[page];
  const isChosen = (option: number) => now.options.includes(option);
  const done = isDone(choosing);
  const role = question.several ? "checkbox" : "radio";

  // The keyboard goes on where the user does, when it is here.
  const goesOn = useRef(false);
  const goOn = useEffectEvent(() => {
    if (!goesOn.current) return;
    goesOn.current = false;
    const rows = rowsOf(frame.current!);
    (done ? rows[rows.length - 1] : rows[0]).focus();
  });
  useLayoutEffect(() => goOn(), [choosing]);
  const change = (to: Choosing) => {
    const isOver = isDone(to) && !(question.several && to.page === page);
    goesOn.current =
      (to.page !== page || isOver) && frame.current!.contains(document.activeElement);
    onChoosing(to);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (isComposing(event.nativeEvent)) return;
    const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    const at = event.target;
    // The keys go through the lines of what is written first.
    if (step === undefined || (at instanceof HTMLTextAreaElement && at.value.includes("\n"))) {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    const rows = rowsOf(frame.current!);
    const to = rows.indexOf(at as HTMLElement) + step;
    if (to >= rows.length) onBack();
    else rows[Math.max(to, 0)].focus();
  };

  const canGoOn = page < questions.length - 1;
  // Choosing one goes on by itself. This does not.
  const waits = canGoOn && isAnswered(now) && !done && (question.several || now.writes);
  return (
    <div onKeyDown={onKeyDown}>
      <div className="options" role={question.several ? "group" : "radiogroup"}>
        {question.options.map(({ label, description }, option) => (
          <button
            key={`${page}-${option}`}
            type="button"
            className="option"
            role={role}
            aria-checked={isChosen(option)}
            data-row
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => change(choose(choosing, question, option))}
          >
            <Mark role={role} />
            <strong>{label}</strong>
            {description && <small>{description}</small>}
          </button>
        ))}
        <label key={page} className="option other" data-checked={now.writes}>
          <Mark role={role} />
          <span className="grows" data-text={now.written}>
            <textarea
              rows={1}
              placeholder="自由に入力"
              value={now.written}
              data-row
              onChange={(event) => onChoosing(write(choosing, question, event.target.value))}
              onKeyDown={(event) => {
                if (event.key !== "Enter" || event.shiftKey) return;
                if (isComposing(event.nativeEvent)) return;
                event.preventDefault();
                if (done) onSend();
                else if (isAnswered(now)) change(next(choosing));
              }}
            />
          </span>
        </label>
      </div>
      <div className="choices" onMouseDown={(event) => event.preventDefault()}>
        {questions.length > 1 && (
          <div className="pages">
            <button
              type="button"
              className="page back"
              aria-label="前の質問"
              disabled={page === 0}
              onClick={() => onChoosing({ ...choosing, page: page - 1 })}
            >
              <Chevron />
            </button>
            <span>
              {page + 1} / {questions.length}
            </span>
            <button
              type="button"
              className="page"
              aria-label="次の質問"
              data-waits={waits}
              disabled={!canGoOn}
              onClick={() => onChoosing({ ...choosing, page: page + 1 })}
            >
              <Chevron />
            </button>
          </div>
        )}
        <button type="button" className="yes" data-row disabled={!done} onClick={onSend}>
          送信
        </button>
      </div>
    </div>
  );
}

// What the arrow keys go through.
function rowsOf(frame: HTMLElement): HTMLElement[] {
  return [...frame.querySelectorAll<HTMLElement>("[data-row]:not(:disabled)")];
}

function Mark({ role }: { role: "checkbox" | "radio" }) {
  return (
    <i className="mark" data-role={role}>
      {role === "checkbox" && <DoneMark />}
    </i>
  );
}
