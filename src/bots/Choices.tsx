import { type KeyboardEvent, type MouseEvent, useLayoutEffect, useRef } from "react";

import { isComposing } from "../keys";
import type { ChoiceQuestion } from "./backend";
import { choose, type Choosing, isAnswered, isDone, next, write } from "./choosing";
import { hasLine } from "./frames";
import { Chevron, DoneMark } from "./marks";

type ChoicesProps = {
  questions: ChoiceQuestion[];
  choosing: Choosing;
  onChoosing: (choosing: Choosing) => void;
  // Whether a press now is for what shows, and not for what was there before.
  isMeant: () => boolean;
  onSend: () => void;
};

// The questions of a Bot, one at a time, each with its options and a line for other words.
export function Choices({ questions, choosing, onChoosing, isMeant, onSend }: ChoicesProps) {
  const all = useRef<HTMLDivElement>(null);
  const { page, chosen } = choosing;
  const question = questions[page];
  const now = chosen[page];
  const isChosen = (option: number) => now.options.includes(option);
  const done = isDone(choosing);
  const role = question.several ? "checkbox" : "radio";

  // The keyboard goes on where the user does, when it is here.
  const goesTo = useRef<"question" | "send" | null>(null);
  useLayoutEffect(() => {
    if (goesTo.current === null) return;
    const rows = rowsOf(all.current!);
    (goesTo.current === "send" ? rows[rows.length - 1] : rows[0]).focus();
    goesTo.current = null;
  }, [choosing]);
  const change = (to: Choosing) => {
    if (all.current!.contains(document.activeElement)) {
      if (to.page !== page) goesTo.current = "question";
      else if (isDone(to) && !question.several) goesTo.current = "send";
    }
    onChoosing(to);
  };

  // The keyboard goes along with what shows, and the pointer stays where it is.
  const press = (act: () => void) => (event: MouseEvent) => {
    if (event.detail === 0 || isMeant()) act();
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (isComposing(event.nativeEvent)) return;
    // One that is held down answers only what showed when it was pressed.
    if (event.repeat && event.key === "Enter") event.preventDefault();
    const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
    const at = event.target;
    if (step === undefined) return;
    // The keys go through the lines of what is written first.
    if (at instanceof HTMLTextAreaElement && hasLine(at, step)) return;
    const rows = rowsOf(all.current!);
    // The buttons that turn the page are next to the last line.
    const from = rows.includes(at as HTMLElement) ? rows.indexOf(at as HTMLElement) : rows.length;
    const to = rows[from + step];
    // Else it goes out of the frame.
    if (!to) return;
    event.preventDefault();
    event.stopPropagation();
    to.focus();
  };

  const isLast = page === questions.length - 1;
  // Choosing one goes on by itself. This does not.
  const waits = isAnswered(now) && !done && (question.several || now.writes);
  return (
    <div ref={all} onKeyDown={onKeyDown}>
      <div
        className="options"
        role={question.several ? "group" : "radiogroup"}
        aria-label={question.question}
      >
        {question.options.map(({ label, description }, option) => (
          <button
            key={`${page}-${option}`}
            type="button"
            className="option"
            role={role}
            aria-checked={isChosen(option)}
            data-row
            onMouseDown={(event) => event.preventDefault()}
            onClick={press(() => change(choose(choosing, question, option)))}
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
                if (event.repeat) return;
                // What the user is at counts, also when an option was chosen since.
                const isUnused = !now.writes && now.written.trim() !== "";
                if (isUnused) change(next(write(choosing, question, now.written)));
                else if (done) onSend();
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
              onClick={() => change({ ...choosing, page: page - 1 })}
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
              disabled={isLast && !waits}
              onClick={() => change(isLast ? next(choosing) : { ...choosing, page: page + 1 })}
            >
              <Chevron />
            </button>
          </div>
        )}
        <button type="button" className="yes" data-row disabled={!done} onClick={press(onSend)}>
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
