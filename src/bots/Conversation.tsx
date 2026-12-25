import {
  type CSSProperties,
  memo,
  type ReactNode,
  type RefObject,
  useCallback,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import { Answers } from "./Answers";
import { Asking } from "./Asking";
import { type Answer, outputOfStep, type Question, type Row, type What } from "./backend";
import { BotLine } from "./BotLine";
import { answersOf, type Asked, type Choosing } from "./choosing";
import { Compacted } from "./Compacted";
import { Decided } from "./Decided";
import { Finished } from "./Finished";
import { Markdown } from "./Markdown";
import { BotMark } from "./marks";
import { plain } from "./markup";
import { NOTHING_OPEN, openedOne, type Opened, partsOf } from "./past";
import { Bubble } from "./Said";
import { Steps } from "./Steps";
import { lastAnswer, lastItem, lastTrouble, type Talk } from "./talk";
import { Trouble } from "./Trouble";
import { type Coming, useComing } from "./useComing";
import { useStill } from "./useStill";
import { workOf } from "./work";
import { WorkerLine } from "./WorkerLine";
import { HeldUp, Working } from "./Working";

// How far from the bottom still counts as at the bottom, in pixels.
const NEAR = 4;
// How close to the top the user gets before the page asks for what is above it.
const ABOVE = 600;
// How long it takes to go down by most of what an answer grew, in milliseconds. A line of it
// is over before the next one comes.
const GLIDES = 110;
// How much shows above a question that is taller than the window, in pixels.
const OVER = 64;

type ConversationProps = {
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
  question: Question | null;
  // Has a frame for each thing that waits for an answer: of the Bot, and then of its workers.
  frames: RefObject<HTMLDivElement | null>;
  // `id` is of the Bot or of the worker.
  onAnswer: (id: string, question: string, answer: Answer) => void;
  // What the user chose of what was asked, by the ID of the item.
  choosings: Record<string, Asked>;
  onChoosing: (question: Question, choosing: Choosing) => void;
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
  talk,
  bots,
  bot,
  name,
  atWork,
  toEnd,
  covered,
  isAlone,
  onNearTop,
  question,
  frames,
  onAnswer,
  choosings,
  onChoosing,
  onRevise,
  onOpenWorker,
  onSetup,
  onOpenFile,
  onGoOn,
  onBack,
}: ConversationProps) {
  const isStill = useStill();
  const coming = useComing(talk);
  const writes = coming !== null && coming.text.trim() !== "";
  const view = useRef<HTMLDivElement>(null);
  const column = useRef<HTMLDivElement>(null);
  // Whether it goes down with what comes. Not while the user reads what is above.
  const follows = useRef(true);
  // Whether something was opened since, which stops it only until the bottom is in sight.
  const isOpened = useRef(false);
  // `rest` is how far there was to go down.
  const seen = useRef({ first: "", height: 0, top: 0, rest: 0 });
  // How much of what the answer grew by it still has to go down, so that its lines glide up.
  // All else that is below moves it at once.
  const behind = useRef(0);

  const own = question?.id;
  const workers = talk.asking.map(({ question }) => question.id);
  // Which workers waited when the Bot began to ask, and whether others came since. Those
  // come below what the user answers, without a move.
  const waited = useRef({ own, workers });
  const cameLater = useRef(false);
  useLayoutEffect(() => {
    if (waited.current.own !== own) waited.current = { own, workers };
    const isNew = (id: string) => !waited.current.workers.includes(id);
    cameLater.current = own !== undefined && workers.some(isNew);
  });

  // How far there is to go down: to the end, or to a question that would not show as it
  // goes further. Less than nothing where the user reads on below that.
  const restOf = useCallback(() => {
    const { scrollTop, scrollHeight, clientHeight } = view.current!;
    let to = scrollHeight - clientHeight;
    const all = frames.current?.children;
    if (all) {
      const [first, last] = [all[0], all[all.length - 1]] as HTMLElement[];
      if (cameLater.current) to -= bottomOf(last) - bottomOf(first);
      to = Math.min(to, (own === undefined ? last : first).offsetTop - OVER);
    }
    return to - scrollTop;
  }, [frames, own]);
  const goDown = useCallback(() => {
    const box = view.current!;
    const rest = restOf() - behind.current;
    if (rest > 0) box.scrollTop += rest;
    seen.current.top = box.scrollTop;
  }, [restOf]);

  useLayoutEffect(() => {
    follows.current = true;
    behind.current = 0;
  }, [talk.bot, toEnd]);

  // Opening something stops it, though the bottom may be in sight all the same.
  useLayoutEffect(() => {
    if (isOpened.current && seen.current.rest <= NEAR) follows.current = true;
    if (follows.current) isOpened.current = false;
  }, [talk]);

  const grown = useRef({ key: "", height: 0 });
  const key = coming?.key ?? "";
  const isAsked = own !== undefined || workers.length > 0;
  useLayoutEffect(() => {
    const height = coming?.ref.current?.offsetHeight ?? 0;
    const before = grown.current;
    grown.current = { key: height === 0 ? "" : key, height };
    // The first line takes the place of the one that said what the Bot does. A button to
    // answer with stays where it is, as the user may be about to press it.
    if (key === "" || isStill || isAsked) behind.current = 0;
    else if (before.key === key) behind.current += Math.max(0, height - before.height);
  });
  const glide = useEffectEvent((passed: number) => {
    behind.current = follows.current ? behind.current * Math.exp(-passed / GLIDES) : 0;
    if (follows.current) goDown();
  });
  useEffect(() => {
    if (key === "" || isStill) return;
    let last = performance.now();
    const step = () => {
      const now = performance.now();
      glide(now - last);
      last = now;
      id = requestAnimationFrame(step);
    };
    let id = requestAnimationFrame(step);
    return () => cancelAnimationFrame(id);
  }, [key, isStill]);

  // What was there stays where it is when something comes above it.
  const first = talk.items[0]?.id ?? "";
  useLayoutEffect(() => {
    const box = view.current!;
    if (follows.current) goDown();
    else if (first !== seen.current.first) {
      box.scrollTop += box.scrollHeight - seen.current.height;
    }
    seen.current = { first, height: box.scrollHeight, top: box.scrollTop, rest: restOf() };
    // Also when there is too little to scroll, as not everything is shown.
    if (box.scrollTop < ABOVE) onNearTop();
  });

  // The height also changes without a word from Rust: as the window or the box to write
  // in does, or a line of what goes on now comes and goes. It stops as the conversation
  // goes, and not a moment later, when there is nothing to measure.
  useLayoutEffect(() => {
    const box = view.current!;
    const observer = new ResizeObserver(() => {
      if (follows.current) goDown();
      Object.assign(seen.current, { height: box.scrollHeight, rest: restOf() });
    });
    observer.observe(box);
    observer.observe(column.current!);
    return () => observer.disconnect();
  }, [goDown, restOf]);

  useEffect(() => {
    if (isAlone && document.activeElement === document.body) {
      // WebKit draws a ring otherwise, also for who uses the mouse alone.
      view.current!.focus({ preventScroll: true, focusVisible: false });
    }
  }, [isAlone]);

  const onScroll = () => {
    const { scrollTop } = view.current!;
    const rest = restOf();
    // More can have come below since it went to the bottom, which is not the user, and less
    // than there was leaves it at the bottom.
    if (scrollTop < seen.current.top && rest > behind.current + 0.5) {
      follows.current = false;
      isOpened.current = false;
    } else if (rest <= NEAR) follows.current = true;
    Object.assign(seen.current, { top: scrollTop, rest });
    if (scrollTop < ABOVE) onNearTop();
  };

  // What is opened stays where it is, and goes on below.
  const [opened, setOpened] = useState(NOTHING_OPEN);
  const stay = useCallback(() => {
    follows.current = false;
    isOpened.current = true;
  }, []);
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
  // Another page is not as high.
  const order = [...asking.map(({ id }) => id), chosen?.page ?? 0].join();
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
      <div className="column" ref={column} style={{ "--covered": `${covered}px` } as CSSProperties}>
        {[...parts, ...(coming?.item === null ? [null] : [])].map((part) => {
          if (coming !== null && (part === null || part.id === coming.item)) {
            // It is the same element before and after it is an item.
            return <Arriving key={coming.key} coming={coming} name={name} />;
          }
          if (part === null) return null;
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

function bottomOf({ offsetTop, offsetHeight }: HTMLElement): number {
  return offsetTop + offsetHeight;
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
  const now = {
    asks: state.type === "asks" ? state.value.sentence : "",
    trouble: (state.type === "failed" ? state.value : lastTrouble(items))?.says ?? "",
    holdup: state.type === "heldUp" ? state.value.says : "",
  };
  return (
    <>
      <ReadOut text={plain(lastAnswer(items))} />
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

// The answer that comes in sight.
function Arriving({ coming: { text, item, ref }, name }: { coming: Coming; name: string }) {
  if (text.trim() === "") return null;
  const said = item === null ? {} : { role: "group", "aria-label": name };
  return (
    <div className="answer arriving" ref={ref} {...said}>
      <Markdown text={text} unfinished runs />
    </div>
  );
}

type NowProps = Pick<ConversationProps, "talk" | "atWork" | "onOpenFile" | "onGoOn"> & {
  // Whether an answer comes in sight.
  writes: boolean;
};

// What the Bot does now, waits for, or cannot go on without.
function Now({ talk, atWork, writes, onOpenFile, onGoOn }: NowProps) {
  const { state } = talk;
  if (state.type === "heldUp") return <HeldUp holdup={state.value} />;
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
  what: Exclude<What, { type: "worker" | "bot" }>;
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
        <div className="said told" role="group" aria-label={by}>
          <BotMark mark={mark} small />
          <span>{what.text}</span>
        </div>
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
          <Markdown text={what.text} />
        </div>
      );
    case "cleared":
      return <p className="cleared">会話をリセットしました</p>;
    case "compacted":
      return <Compacted bot={talk} id={id} took={what.took} onOpened={onOpened} />;
    case "step":
    case "plan":
      return <Decided what={what} chosen={undefined} onOpened={onOpened} />;
    case "asked":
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
    case "trouble":
      return <Trouble trouble={what} onGoOn={onGoOn} />;
  }
});
