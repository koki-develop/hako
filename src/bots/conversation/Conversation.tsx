import {
  type CSSProperties,
  memo,
  type ReactNode,
  type Ref,
  type RefObject,
  useEffect,
  useImperativeHandle,
  useMemo,
  useState,
} from "react";

import { BotMark } from "../../shared/ui/BotMark";
import { HeldUp } from "../../shared/ui/Underway";
import { Asking } from "../asking/Asking";
import { wholeOf } from "../asking/asks";
import { answersOf, type Asked, type Choosing } from "../asking/choosing";
import type { Filled } from "../asking/filling";
import { type Answer, outputOfStep, type Question, type Row, type What } from "../backend";
import { Answers } from "./Answers";
import { BotLine } from "./BotLine";
import { Compacted } from "./Compacted";
import { Decided } from "./Decided";
import { Finished } from "./Finished";
import { Markdown } from "./Markdown";
import { plain } from "./markup";
import { PassedLine, ToldLine } from "./MessageLine";
import { Outcome } from "./Outcome";
import { NOTHING_OPEN, openedOne, type Opened, partsOf } from "./past";
import { Bubble } from "./Said";
import { ScheduleLine } from "./ScheduleLine";
import { Steps } from "./Steps";
import { lastAnswer, lastItem, lastTrouble, saidIn, type Talk } from "./talk";
import { Trouble } from "./Trouble";
import { Unknown } from "./Unknown";
import { useArrivals } from "./useArrivals";
import { type Coming, useComing } from "./useComing";
import { type Below, useFollowing } from "./useFollowing";
import { workOf } from "./work";
import { WorkerLine } from "./WorkerLine";
import { Working } from "./Working";

export type End = {
  // Goes to the end of it, or to what waits for an answer there.
  show: () => void;
  scrollBy: (pixels: number) => void;
  // Gives it the keyboard, for the keys that scroll.
  focus: () => void;
};

type ConversationProps = {
  ref?: Ref<End>;
  talk: Talk;
  // The ones there are.
  bots: Row[];
  // The Bot, also when it is the conversation with a worker of it.
  bot: Row;
  // Of whom the conversation is with.
  name: string;
  atWork: boolean;
  // Changes when it is to go to its end, wherever the user reads.
  toEnd: number;
  // How much of the bottom the box to write in covers.
  covered: number;
  // Whether there is no box to write in, which has the keyboard otherwise.
  isAlone: boolean;
  onNearTop: () => void;
  onBelow: (below: Below) => void;
  question: Question | null;
  // Has a frame for each thing that waits for an answer: of the Bot, and then of its workers.
  frames: RefObject<HTMLDivElement | null>;
  // `id` is of the Bot or of the worker.
  onAnswer: (id: string, question: string, answer: Answer) => void;
  // What the user chose of what was asked, by the ID of the item.
  choosings: Record<string, Asked>;
  onChoosing: (question: Question, choosing: Choosing) => void;
  // What is filled in, by the ID of the question.
  filled: Record<string, Filled>;
  // Both are of the Bot or worker that asks.
  onFill: (id: string, question: string, filled: Filled) => void;
  onOpenPage: (id: string, question: string) => Promise<void>;
  // `id` is as with `onAnswer`.
  onRevise: (id: string, question: string) => void;
  onOpenWorker: (id: string) => void;
  onSetup: (bot: string) => void;
  onOpenFile: () => void;
  onGoOn: () => void;
  // Gives the keyboard back to the box to write in.
  onBack: () => void;
};

export function Conversation({
  ref,
  talk,
  bots,
  bot,
  name,
  atWork,
  toEnd,
  covered,
  isAlone,
  onNearTop,
  onBelow,
  question,
  frames,
  onAnswer,
  choosings,
  onChoosing,
  filled,
  onFill,
  onOpenPage,
  onRevise,
  onOpenWorker,
  onSetup,
  onOpenFile,
  onGoOn,
  onBack,
}: ConversationProps) {
  const coming = useComing(talk);
  const writes = coming !== null && coming.text.trim() !== "";
  const { items, came, state } = talk;
  const [answer, asked] = [writes ? coming.answer : null, question?.id ?? null];
  const said = useMemo(
    () => saidIn({ items, came, state, asking: talk.asking }, answer, asked),
    [items, came, state, talk.asking, answer, asked],
  );
  const {
    view,
    column,
    onScroll,
    onOpened: stay,
    onToEnd,
  } = useFollowing({
    talk,
    coming,
    toEnd,
    question,
    frames,
    onNearTop,
    covered,
    said,
    onBelow,
  });
  useArrivals(column, items[0]?.id ?? "");
  useImperativeHandle(
    ref,
    () => ({
      show: onToEnd,
      scrollBy: (pixels) => (view.current!.scrollTop += pixels),
      focus: () => view.current!.focus({ preventScroll: true }),
    }),
    [onToEnd, view],
  );

  useEffect(() => {
    if (isAlone && document.activeElement === document.body) {
      // WebKit draws a ring otherwise, also for who uses the mouse alone.
      view.current!.focus({ preventScroll: true, focusVisible: false });
    }
  }, [isAlone, view]);

  // What is opened stays where it is, and goes on below.
  const [opened, setOpened] = useState(NOTHING_OPEN);
  const onOpened = (opened: Opened | ((opened: Opened) => Opened)) => {
    stay();
    setOpened(opened);
  };
  const onOpen = async (step: string) => {
    const output = await outputOfStep(talk.bot, step);
    if (output) onOpened((opened) => openedOne(opened, step, output));
  };

  const asking = [...(question ? [question] : []), ...talk.asking.map(({ question }) => question)];
  const chosen = question ? choosings[question.item ?? question.id]?.choosing : undefined;
  // Another page is not as high, and has other buttons once the user opened a link.
  const opens = ({ shown }: Question) => shown.type === "link" && shown.opened;
  const order = [...asking.map((asks) => [asks.id, opens(asks)]), chosen?.page ?? 0].join();
  const ofServer = (id: string, question: Question) => ({
    filled: filled[question.id],
    onFill: (filled: Filled) => onFill(id, question.id, filled),
    onOpenPage: () => onOpenPage(id, question.id),
  });
  const parts = useMemo(() => partsOf(talk.items), [talk.items]);
  const workerOf = (worker: number) => talk.known.find(({ number }) => number === worker);
  const goOn = () => {
    onGoOn();
    onBack();
  };
  // What came last is what the user can do something about.
  const last = talk.state.type === "idle" ? lastItem(talk.items)?.id : undefined;
  return (
    <div
      className="conversation"
      ref={view}
      onScroll={onScroll}
      role="region"
      aria-label={name}
      // For the keys that scroll.
      tabIndex={0}
    >
      <div
        className="column"
        data-scrolled=""
        ref={column}
        style={{ "--covered": `${covered}px` } as CSSProperties}
      >
        {[...parts, ...(coming?.item === null ? [null] : [])].map((part) => {
          if (part === null) return coming && <Came key={keyOf(coming.answer)} coming={coming} />;
          if (part.type === "steps") {
            return (
              <Steps
                key={part.id}
                steps={part.steps}
                opened={opened}
                onOpened={onOpened}
                onOpen={onOpen}
              />
            );
          }
          const { id, what } = part.item;
          if (what.type === "worker") {
            // It can be known a moment later than what it did.
            const worker = workerOf(what.worker);
            if (!worker) return null;
            return what.did === "finished" ? (
              <Finished key={id} worker={worker} onOpen={onOpenWorker} />
            ) : (
              <WorkerLine
                key={id}
                bot={talk.bot}
                id={id}
                title={worker.title}
                did={what.did}
                output={what.output}
                onOpened={stay}
              />
            );
          }
          if (what.type === "bot") {
            const isThere = bots.some((bot) => bot.id === what.bot);
            return (
              <BotLine
                key={id}
                talk={talk.bot}
                id={id}
                of={what}
                onSetup={isThere ? () => onSetup(what.bot) : undefined}
                onOpened={stay}
              />
            );
          }
          if (what.type === "message") {
            const { did } = what;
            // Often none was to come, and a line for it looks as if something went wrong. What the
            // Bot says to that can come long after what is above it.
            if (did === "ended") return <div key={id} className="apart" />;
            const other = bots.find((bot) => bot.id === what.bot);
            return (
              <PassedLine
                key={id}
                talk={talk.bot}
                id={id}
                name={other?.name ?? what.name}
                did={did}
                output={what.output}
                picture={other !== undefined && <BotMark mark={other.mark} small />}
                onOpened={stay}
              />
            );
          }
          if (what.type === "schedule" || what.type === "scheduled") {
            const { at } = part.item;
            return (
              <ScheduleLine
                key={id}
                talk={talk.bot}
                id={id}
                at={at}
                what={what}
                name={bot.name}
                onSetup={() => onSetup(bot.id)}
                onOpened={stay}
              />
            );
          }
          const came = talk.came[id];
          if (came !== undefined && what.type === "answer") {
            const isComing = coming?.item === id;
            return (
              <Came
                key={keyOf(came)}
                coming={isComing ? coming : null}
                text={what.text}
                name={name}
              />
            );
          }
          return (
            <Shown
              key={id}
              talk={talk.bot}
              id={id}
              what={what}
              name={name}
              by={bot.name}
              mark={bot.mark}
              asked={choosings[id]}
              onOpened={stay}
              onGoOn={id === last ? goOn : undefined}
            />
          );
        })}
        <Now talk={talk} atWork={atWork} writes={writes} onOpenFile={onOpenFile} onGoOn={goOn} />
        {asking.length > 0 && (
          <div className="asked" ref={frames}>
            {question && (
              <Asking
                key={question.id}
                question={question}
                order={order}
                onAnswer={(answer) => onAnswer(talk.bot, question.id, answer)}
                choosing={chosen}
                onChoosing={(choosing) => onChoosing(question, choosing)}
                {...ofServer(talk.bot, question)}
                onRevise={() => onRevise(talk.bot, question.id)}
                onBack={onBack}
              />
            )}
            {talk.asking.map(({ worker, title, wish, question }) => (
              <Asking
                key={question.id}
                question={question}
                worker={{ worker, title, wish, onOpen: () => onOpenWorker(worker) }}
                order={order}
                onAnswer={(answer) => onAnswer(worker, question.id, answer)}
                {...ofServer(worker, question)}
                onRevise={() => onRevise(worker, question.id)}
                onBack={onBack}
              />
            ))}
          </div>
        )}
      </div>
      <ReadOuts talk={talk} />
    </div>
  );
}

// VoiceOver reads each answer out once it is there whole, and what the Bot asks.
const ReadOut = memo(function ReadOut({ text }: { text: string }) {
  return (
    <p className="read-out" role="status">
      {text}
    </p>
  );
});

// What VoiceOver says of the Bot, as it comes.
function ReadOuts({ talk }: { talk: Talk }) {
  const { state, items, asking } = talk;
  const last = lastAnswer(items);
  // It stays the same as the next one is written, piece by piece.
  const answer = useMemo(() => plain(last), [last]);
  const now = {
    asks: state.type === "asks" ? wholeOf(state.value) : "",
    trouble: (state.type === "failed" ? state.value : lastTrouble(items))?.says ?? "",
    holdup: state.type === "heldUp" ? state.value.says : "",
  };
  return (
    <>
      <ReadOut text={answer} />
      <ReadOut text={now.asks} />
      <ReadOut text={now.trouble} />
      <ReadOut text={now.holdup} />
      <div className="read-out" role="log">
        {[...asking].reverse().map(({ title, wish, question }) => (
          <p key={question.id}>{`「${title}」${wish}`}</p>
        ))}
      </div>
    </>
  );
}

// Of an answer that has no ID yet, or had none.
const keyOf = (answer: number) => `answer-${answer}`;

type CameProps = {
  // Until all of it is in sight.
  coming: Coming | null;
  // Both once it is an item.
  text?: string;
  name?: string;
};

// An answer that came in sight here. All in it stays the same element when it is there whole
// and becomes an item: WebKit lays a new one out only after it took it for empty, as `main`
// is a container, and what the user reads would be gone from its place.
const Came = memo(function Came({ coming, text = "", name }: CameProps) {
  const shown = coming ? coming.text : text;
  if (shown.trim() === "") return null;
  return (
    <div
      className={coming ? "answer arriving" : "answer"}
      ref={coming?.ref}
      role={name && "group"}
      aria-label={name}
    >
      <Markdown text={shown} unfinished={coming !== null} runs />
    </div>
  );
});

type NowProps = Pick<ConversationProps, "talk" | "atWork" | "onOpenFile" | "onGoOn"> & {
  // Whether an answer comes in sight.
  writes: boolean;
};

// What the Bot does now, waits for, or cannot go on without.
function Now({ talk, atWork, writes, onOpenFile, onGoOn }: NowProps) {
  const { state } = talk;
  if (state.type === "heldUp") return <HeldUp {...state.value} />;
  if (state.type === "failed") {
    return <Trouble trouble={state.value} onOpenFile={onOpenFile} onGoOn={onGoOn} />;
  }
  const work = workOf(talk, atWork, writes);
  return work && <Working work={work} />;
}

type ShownProps = {
  // The ID of the conversation.
  talk: string;
  id: string;
  what: Exclude<What, { type: "worker" | "bot" | "message" | "schedule" | "scheduled" }>;
  name: string;
  // The Bot.
  by: string;
  mark: number;
  asked: Asked | undefined;
  onOpened: () => void;
  onGoOn: (() => void) | undefined;
};

const Shown = memo(function Shown({
  talk,
  id,
  what,
  name,
  by,
  mark,
  asked,
  onOpened,
  onGoOn,
}: ShownProps): ReactNode {
  switch (what.type) {
    case "said":
      return <Bubble parts={what.parts} />;
    case "told":
      return (
        <ToldLine
          picture={<BotMark mark={mark} small />}
          name={by}
          text={what.text}
          onOpened={onOpened}
        />
      );
    case "answer":
      return (
        <div className="answer" role="group" aria-label={name} data-cut={what.cut}>
          <Markdown text={what.cut ? `${what.text}…` : what.text} />
        </div>
      );
    case "printed":
      return (
        <div className="answer">
          <Markdown text={what.text} lines />
        </div>
      );
    case "unknown":
      return <Unknown bot={talk} id={id} onOpened={onOpened} />;
    case "cleared":
      return <p className="cleared">会話をリセットしました</p>;
    case "compacted":
      return <Compacted bot={talk} id={id} took={what.took} onOpened={onOpened} />;
    case "step":
    case "plan":
      return <Decided what={what} chosen={undefined} onOpened={onOpened} />;
    case "asked":
      return <WasAsked what={what} asked={asked} onOpened={onOpened} />;
    case "server":
      return <Outcome of={what} onOpened={onOpened} />;
    case "trouble":
      return <Trouble trouble={what} onGoOn={onGoOn} />;
  }
});

type WasAskedProps = Pick<ShownProps, "asked" | "onOpened"> & {
  what: Extract<What, { type: "asked" }>;
};

// What the Bot asked, with the answers, or what the user had chosen when they gave none.
function WasAsked({ what, asked, onOpened }: WasAskedProps) {
  if (what.reply?.type === "answers") {
    return (
      <div className="said" role="group" aria-label="自分">
        <Answers questions={what.questions} answers={what.reply.value} />
      </div>
    );
  }
  return (
    <Decided
      what={what}
      chosen={asked && answersOf(asked.questions, asked.choosing)}
      onOpened={onOpened}
    />
  );
}
