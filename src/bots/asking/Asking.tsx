import type { ReactNode } from "react";

import { PushButton } from "../../shared/ui/buttons";
import type { Answer, Question, WorkerAsks } from "../backend";
import { Markdown } from "../conversation/Markdown";
import { Whole } from "../conversation/Whole";
import { Choices } from "./Choices";
import { answersOf, begin, type Choosing } from "./choosing";
import type { Filled } from "./filling";
import { go } from "./frames";
import { OfServer } from "./OfServer";
import { useFrame } from "./useFrame";
import { WorkerLink } from "./WorkerLink";

export type AskingProps = {
  question: Question;
  // The worker that asks, and not the Bot.
  worker?: Pick<WorkerAsks, "worker" | "title" | "wish"> & { onOpen: () => void };
  // Is another one as soon as the frames move.
  order: string;
  onAnswer: (answer: Answer) => void;
  // What the user chose so far, none before that.
  choosing?: Choosing;
  onChoosing?: (choosing: Choosing) => void;
  // What is filled in for an MCP server since the window opened, none before that.
  filled?: Filled;
  onFill: (filled: Filled) => void;
  onOpenPage: () => Promise<void>;
  // The user wants to say what is to be different in the plan.
  onRevise?: () => void;
  // Gives the keyboard back to the box to write in.
  onBack: () => void;
};

// What waits for an answer. The keyboard gets here only from the box to write in, so that
// Return alone never lets a Bot do anything.
export function Asking(props: AskingProps) {
  const { type } = props.question.shown;
  return type === "form" || type === "link" ? <OfServer {...props} /> : <OfBot {...props} />;
}

function OfBot({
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
  const page = choosing?.page ?? 0;
  const { frame, leave, isMeant, press } = useFrame({ order, page, onBack });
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
          「<WorkerLink worker={worker} press={press} />」{worker.wish}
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
          <PushButton onClick={press(() => (isPlan ? onRevise?.() : answer({ type: "no" })))}>
            {isPlan ? "修正を依頼" : "拒否"}
          </PushButton>
          <PushButton className="yes" onClick={press(() => answer({ type: "yes" }))}>
            {isPlan ? "承認" : "許可"}
          </PushButton>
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
    case "message":
      return <Whole text={shown.text} isProse />;
    case "schedule":
      return (
        <>
          {shown.renamed && <p className="for">{shown.renamed.join(" → ")}</p>}
          <p className="for">{shown.when}</p>
          <Whole text={shown.text} isProse />
        </>
      );
    case "choices":
    case "form":
    case "link":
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
