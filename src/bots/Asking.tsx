import {
  type KeyboardEvent,
  type RefObject,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
} from "react";

import { NEW, sentence } from "./asks";
import type { Question } from "./backend";
import { Markdown } from "./Markdown";
import { Whole } from "./Whole";

type AskingProps = {
  question: Question;
  frame: RefObject<HTMLFormElement | null>;
  onAnswer: (answer: "yes" | "no") => void;
  // The user wants to say what is to be different in the plan.
  onRevise: () => void;
  // Gives the keyboard back to the box to write in.
  onBack: () => void;
};

// What the Bot waits for an answer to. The keyboard gets here only from the box to write
// in, so that Return alone never lets it do anything.
export function Asking({ question, frame, onAnswer, onRevise, onBack }: AskingProps) {
  const { about, description, shown } = question;
  const since = useRef(Infinity);
  useEffect(() => {
    since.current = performance.now();
  }, []);

  const leave = () => {
    if (frame.current?.contains(document.activeElement)) onBack();
  };
  // Claude Code can take the question back, or end, while the keyboard is in here.
  const onGone = useEffectEvent(leave);
  useLayoutEffect(() => () => onGone(), []);

  const press = (act: () => void) => () => {
    if (performance.now() - since.current >= NEW) act();
  };
  const answer = (answer: "yes" | "no") =>
    press(() => {
      onAnswer(answer);
      leave();
    });

  const onKeyDown = (event: KeyboardEvent<HTMLFormElement>) => {
    // Not those of the code in a plan.
    const buttons = [...event.currentTarget.querySelectorAll<HTMLElement>(".choices button")];
    if (event.key === "ArrowLeft") buttons[0].focus();
    else if (event.key === "ArrowRight") buttons[buttons.length - 1].focus();
    else if (event.key === "ArrowDown" || event.key === "Escape") onBack();
    else return;
    event.preventDefault();
  };

  const isPlan = about.type === "plan";
  return (
    <form
      className="asking"
      data-plan={isPlan}
      ref={frame}
      aria-label={sentence(about)}
      onKeyDown={onKeyDown}
      onSubmit={(event) => event.preventDefault()}
    >
      <h2>{sentence(about)}</h2>
      {description && <p className="for">{description}</p>}
      {shown.type === "code" && <Whole text={shown.text} />}
      {shown.type === "change" && <Changed path={shown.path} lines={shown.lines} />}
      {shown.type === "plan" && (
        <div className="answer plan">
          <Markdown text={shown.text} />
        </div>
      )}
      {/* The box to write in keeps the keyboard. */}
      <div className="choices" onMouseDown={(event) => event.preventDefault()}>
        <button type="button" onClick={isPlan ? press(onRevise) : answer("no")}>
          {isPlan ? "修正を依頼" : "拒否"}
        </button>
        <button type="button" className="yes" onClick={answer("yes")}>
          {isPlan ? "承認" : "許可"}
        </button>
      </div>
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
