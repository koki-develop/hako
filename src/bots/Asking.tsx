import { type KeyboardEvent, type RefObject, useEffect, useRef } from "react";

import { sentence } from "./asks";
import type { Answer, Question } from "./backend";
import { Choices } from "./Choices";
import { answersOf, begin, type Choosing } from "./choosing";
import { Markdown } from "./Markdown";
import { Whole } from "./Whole";

// How long a press does nothing after the question came, in milliseconds: the user can
// have meant the one before, whose buttons were in the same place.
const NEW = 500;

type AskingProps = {
  question: Question;
  frame: RefObject<HTMLFormElement | null>;
  onAnswer: (answer: Answer) => void;
  // What the user chose so far, none before that.
  choosing: Choosing | undefined;
  onChoosing: (choosing: Choosing) => void;
  // The user wants to say what is to be different in the plan.
  onRevise: () => void;
  // Gives the keyboard back to the box to write in.
  onBack: () => void;
};

// What the Bot waits for an answer to. The keyboard gets here only from the box to write
// in, so that Return alone never lets it do anything.
export function Asking({
  question,
  frame,
  onAnswer,
  choosing,
  onChoosing,
  onRevise,
  onBack,
}: AskingProps) {
  const { about, description, shown } = question;
  const since = useRef(Infinity);
  useEffect(() => {
    since.current = performance.now();
  }, []);

  const press = (act: () => void) => () => {
    if (performance.now() - since.current >= NEW) act();
  };
  const answer = (answer: Answer) =>
    press(() => {
      onAnswer(answer);
      onBack();
    });

  const isPlan = about.type === "plan";
  const title =
    shown.type === "choices" ? shown.questions[choosing?.page ?? 0].question : sentence(about);
  const onKeyDown = (event: KeyboardEvent<HTMLFormElement>) => {
    if (shown.type === "choices" && event.key !== "Escape") return;
    const buttons = [...event.currentTarget.querySelectorAll("button")];
    if (event.key === "ArrowLeft") buttons[0].focus();
    else if (event.key === "ArrowRight") buttons[buttons.length - 1].focus();
    else if (event.key === "ArrowDown" || event.key === "Escape") onBack();
    else return;
    event.preventDefault();
  };

  return (
    <form
      className="asking"
      data-plan={isPlan}
      ref={frame}
      aria-label={title}
      onKeyDown={onKeyDown}
      onSubmit={(event) => event.preventDefault()}
    >
      <h2>{title}</h2>
      {description && <p className="for">{description}</p>}
      {shown.type === "code" && <Whole text={shown.text} />}
      {shown.type === "change" && <Changed path={shown.path} lines={shown.lines} />}
      {shown.type === "plan" && (
        <div className="answer plan">
          <Markdown text={shown.text} />
        </div>
      )}
      {shown.type === "choices" && (
        <Choices
          questions={shown.questions}
          choosing={choosing ?? begin(shown.questions)}
          onChoosing={onChoosing}
          frame={frame}
          onSend={() => {
            if (!choosing) return;
            answer({ type: "chosen", value: answersOf(shown.questions, choosing) })();
          }}
          onBack={onBack}
        />
      )}
      {/* The box to write in keeps the keyboard. */}
      {shown.type !== "choices" && (
        <div className="choices" onMouseDown={(event) => event.preventDefault()}>
          <button type="button" onClick={isPlan ? press(onRevise) : answer({ type: "no" })}>
            {isPlan ? "修正を依頼" : "拒否"}
          </button>
          <button type="button" className="yes" onClick={answer({ type: "yes" })}>
            {isPlan ? "承認" : "許可"}
          </button>
        </div>
      )}
      {isPlan && <div className="fade" />}
    </form>
  );
}

function Changed({ path, lines }: { path: string; lines: string[] }) {
  return (
    <>
      <p className="for">
        <code>{path}</code>
      </p>
      <figure className="code changes whole">
        {lines.map((line, at) => (
          <div key={at} className="row" data-sign={line[0]}>
            <b>{line[0] === "-" ? "−" : line[0]}</b>
            <span>{line.slice(1) || "\n"}</span>
          </div>
        ))}
      </figure>
    </>
  );
}
