import { type RefObject, useLayoutEffect, useRef, useState } from "react";

import { enter } from "./asking/frames";
import type { useQuestion } from "./asking/useQuestion";
import { type Part, pastedFiles, type Returned } from "./backend";
import { type Box, Composer } from "./composer/Composer";
import type { Draft } from "./composer/parts";
import { Perched } from "./composer/Perched";
import type { useAttaching } from "./composer/useAttaching";
import { Conversation, type End } from "./conversation/Conversation";
import type { Talk } from "./conversation/talk";
import { ToEnd } from "./conversation/ToEnd";
import type { Below } from "./conversation/useFollowing";
import { WorkerOf } from "./conversation/WorkerOf";
import type { BotsNow, useBots } from "./useBots";
import type { Who } from "./who";

// How much room there is between the conversation and the box to write in, and below it.
const AROUND = 36 + 16;
// How much there is below the conversation without the box.
const BELOW = 44;

const NONE: Returned[] = [];
const NOTHING: Draft = [];

type TalkingProps = {
  bots: ReturnType<typeof useBots>;
  who: Who;
  talk: Talk;
  // What it asks.
  asked: ReturnType<typeof useQuestion>;
  box: RefObject<Box | null>;
  attaching: ReturnType<typeof useAttaching>;
  // Whether files are dragged over it.
  isOver: boolean;
};

// The conversation with a Bot or a worker, and the box to write to it in.
export function Talking({ bots, who, talk, asked, box, attaching, isOver }: TalkingProps) {
  const { came, drafts, choosings, filled, returned } = bots;
  const { asks, question, isMeant, isRevised, onRevise, onWrite } = asked;
  const [sent, setSent] = useState(0);
  const [height, setHeight] = useState(0);
  const frames = useRef<HTMLDivElement>(null);
  const [below, setBelow] = useState<Below>(null);
  const end = useRef<End>(null);
  const button = useRef<HTMLButtonElement>(null);
  // The keyboard would be on nothing once the button faded.
  useLayoutEffect(() => {
    if (below !== null || document.activeElement !== button.current) return;
    (box.current ?? end.current!).focus();
  }, [below, box]);

  // Who is not there any more gets nothing, but what is written is still the user's.
  const closed = talk.state.type === "stopped";
  const writes = !closed || hasDraft(bots, who.id);

  // Nothing was said, and nothing shows above the box.
  const isNew =
    talk.items.length === 0 &&
    talk.queue.length === 0 &&
    ["idle", "preparing"].includes(talk.state.type);

  const send = (parts: Part[], answers: boolean) => {
    setSent((sent) => sent + 1);
    void bots.onSay(who.id, parts, answers);
  };

  const toEnd = (
    <ToEnd
      ref={button}
      below={below}
      onPress={() => end.current!.show()}
      onScroll={(pixels) => end.current!.scrollBy(pixels)}
    />
  );
  return (
    <>
      {talk.title !== null && (
        <WorkerOf bot={who.bot} title={talk.title} onBack={() => void bots.onOpen(who.bot.id)} />
      )}
      <Conversation
        key={who.id}
        ref={end}
        talk={talk}
        bots={bots.rows}
        bot={who.bot}
        name={who.name}
        atWork={who.atWork}
        toEnd={sent + came}
        covered={writes ? height + AROUND : BELOW}
        isAlone={!writes}
        onNearTop={() => void bots.onMore(talk)}
        onBelow={setBelow}
        question={question}
        frames={frames}
        onAnswer={(of, question, answer) => void bots.onAnswer(of, question, answer)}
        choosings={choosings}
        onChoosing={({ id: asked, item, shown }, choosing) => {
          if (shown.type !== "choices") return;
          bots.onChoosing(item ?? asked, { questions: shown.questions, choosing });
        }}
        filled={filled}
        onFill={bots.onFill}
        onOpenPage={bots.onOpenPage}
        onRevise={(id, question) => {
          onRevise(question);
          // What is said there gets to the one whose plan it is.
          if (id === who.id) box.current?.focus();
          else void bots.onOpen(id);
        }}
        onOpenWorker={(id) => void bots.onOpen(id)}
        onSetup={(id) => void bots.onAskSetup(id)}
        onOpenFile={() => void bots.onOpenFile(who.id)}
        onGoOn={() => void bots.onGoOn(who.id)}
        onBack={() => box.current?.focus()}
      />
      {writes ? (
        <Composer
          key={`${who.id}-to`}
          ref={box}
          name={who.name}
          above={
            <>
              {talk.title === null && <Perched bot={who.bot} isUp={isNew} lively={bots.lively} />}
              {toEnd}
            </>
          }
          hint={isRevised ? "修正内容を入力" : null}
          draft={drafts[who.id] ?? NOTHING}
          onDraft={(draft, took) => {
            // It also empties itself, once what was in it is sent.
            if (draft.length > 0) onWrite();
            bots.onDraft(who.id, draft, took);
          }}
          found={attaching.found}
          isOver={isOver}
          onFiles={(files) => attaching.attachFiles(who.id, files, pastedFiles())}
          onUrls={attaching.attachUrls}
          returned={returned[who.id] ?? NONE}
          queue={talk.queue}
          held={talk.held}
          runs={talk.runs}
          offers={talk.offers}
          onFind={(typed, first) => bots.onFind(who.id, typed, first)}
          // Its question can be stopped too.
          atWork={who.atWork || asks}
          closed={closed}
          asks={question !== null || talk.asking.length > 0}
          question={question?.id ?? null}
          isMeant={isMeant}
          onSend={send}
          onStop={() => void bots.onStop(who.id)}
          onNow={() => void bots.onNow(who.id)}
          onTakeOut={(said, back) => void bots.onTakeOut(who.id, said, back)}
          onChoose={(choice) => void bots.onChoose(who.id, choice)}
          onHeight={setHeight}
          onAbove={() => enter(frames.current?.lastElementChild)}
        />
      ) : (
        toEnd
      )}
    </>
  );
}

function hasDraft({ drafts, returned }: BotsNow, id: string): boolean {
  return (drafts[id] ?? NOTHING).length > 0 || (returned[id] ?? NONE).length > 0;
}
