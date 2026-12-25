import {
  type MouseEvent,
  type ReactNode,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
} from "react";

import { NEW } from "./asks";
import type { Answer, Question, WorkerAsks } from "./backend";
import { Choices } from "./Choices";
import { answersOf, begin, type Choosing } from "./choosing";
import { go } from "./frames";
import { Markdown } from "./Markdown";
import { Whole } from "./Whole";

type AskingProps = {
  question: Question;
  // The worker that asks, and not the Bot.
  worker?: Pick<WorkerAsks, "worker" | "title" | "wish"> & { onOpen: () => void };
  // Is another one as soon as the frames move.
  order: string;
  onAnswer: (answer: Answer) => void;
  // What the user chose so far, none before that.
  choosing?: Choosing;
  onChoosing?: (choosing: Choosing) => void;
  // The user wants to say what is to be different in the plan.
  onRevise?: () => void;
  // Gives the keyboard back to the box to write in.
  onBack: () => void;
};

// What waits for an answer. The keyboard gets here only from the box to write in, so that
// Return alone never lets a Bot do anything.
export function Asking({
  question,
  worker,
  order,
  onAnswer,
  choosing,
  onChoosing,
  onRevise,
  onBack,
}: AskingProps) {
  const { sentence, description, shown } = question;
  const since = useRef(Infinity);
  const page = choosing?.page ?? 0;
  useEffect(() => {
    since.current = performance.now();
  }, [order, page]);
  const isMeant = () => performance.now() - since.current >= NEW;

  const frame = useRef<HTMLFormElement>(null);
  const leave = () => {
    if (frame.current?.contains(document.activeElement)) onBack();
  };
  // Claude Code can take the question back, or end, while the keyboard is in here.
  const onGone = useEffectEvent(leave);
  useLayoutEffect(() => () => onGone(), []);

  const press = (act: () => void) => () => {
    if (isMeant()) act();
  };
  const onTitle = (event: MouseEvent) => {
    event.preventDefault();
    if (worker) press(worker.onOpen)();
  };
  const answer = (answer: Answer) => {
    onAnswer(answer);
    leave();
  };

  const isPlan = shown.type === "plan";
  const title = shown.type === "choices" ? shown.questions[page].question : sentence;

  return (
    <form
      className="asking"
      data-plan={isPlan}
      ref={frame}
      aria-label={worker === undefined ? title : `「${worker.title}」${worker.wish}`}
      onKeyDown={(event) => go(event, onBack)}
      onSubmit={(event) => event.preventDefault()}
    >
      {worker === undefined ? (
        <h2>{title}</h2>
      ) : (
        <p className="who">
          「
          <a href={`#${worker.worker}`} draggable={false} onClick={onTitle}>
            {worker.title}
          </a>
          」{worker.wish}
        </p>
      )}
      {description && <p className="for">{description}</p>}
      <Shown shown={shown} />
      {shown.type === "choices" && (
        <Choices
          questions={shown.questions}
          choosing={choosing ?? begin(shown.questions)}
          onChoosing={(choosing) => onChoosing?.(choosing)}
          isMeant={isMeant}
          onSend={() => {
            if (!choosing) return;
            answer({ type: "chosen", value: answersOf(shown.questions, choosing) });
          }}
        />
      )}
      {/* The box to write in keeps the keyboard. */}
      {shown.type !== "choices" && (
        <div className="choices" onMouseDown={(event) => event.preventDefault()}>
          <button
            type="button"
            onClick={press(() => (isPlan ? onRevise?.() : answer({ type: "no" })))}
          >
            {isPlan ? "修正を依頼" : "拒否"}
          </button>
          <button type="button" className="yes" onClick={press(() => answer({ type: "yes" }))}>
            {isPlan ? "承認" : "許可"}
          </button>
        </div>
      )}
      {isPlan && <div className="fade" />}
    </form>
  );
}

// All that the user says yes or no to.
function Shown({ shown }: { shown: Question["shown"] }): ReactNode {
  switch (shown.type) {
    case "code":
      return <Whole text={shown.text} />;
    case "change":
      return <Changed {...shown} />;
    case "plan":
      return (
        <div className="answer plan">
          <Markdown text={shown.text} />
        </div>
      );
    case "choices":
      return null;
  }
}

type Change = Extract<Question["shown"], { type: "change" }>;

function Changed({ path, renamed, lines }: Change) {
  return (
    <>
      {path !== null && (
        <p className="for">
          <code>{path}</code>
        </p>
      )}
      {renamed && <p className="for">{renamed.join(" → ")}</p>}
      {lines.length > 0 && (
        <figure className="code changes whole">
          {lines.map((line, at) => (
            <div key={at} className="row" data-sign={line[0]}>
              <b>{line[0] === "-" ? "−" : line[0]}</b>
              <span>{line.slice(1) || "\n"}</span>
            </div>
          ))}
        </figure>
      )}
    </>
  );
}
