import { useEffect, useRef, useState } from "react";

import type { Returned } from "./backend";
import { type Box, Composer } from "./Composer";
import { Conversation } from "./Conversation";
import { enter } from "./frames";
import { Make } from "./Make";
import { Sidebar } from "./Sidebar";
import { useBots } from "./useBots";
import { useQuestion } from "./useQuestion";

// How much room there is between the conversation and the box to write in, and below it.
const AROUND = 36 + 16;

const NONE: Returned[] = [];

export function Bots() {
  const bots = useBots();
  const { rows, open, making, talk, came, drafts, choosings, returned } = bots;
  const [sent, setSent] = useState(0);
  const [height, setHeight] = useState(0);
  const bot = rows.find(({ id }) => id === open);

  const { asks, question, isMeant, onWrite } = useQuestion(talk);
  // The plan that the user wants to be different.
  const [revised, setRevised] = useState("");
  const box = useRef<Box>(null);
  const frames = useRef<HTMLDivElement>(null);

  // They came to see and answer, whatever had the keyboard before.
  useEffect(() => {
    if (came > 0) box.current?.focus();
  }, [came]);

  const send = (id: string, text: string) => {
    setSent((sent) => sent + 1);
    void bots.onSay(id, text, isMeant());
  };

  return (
    <>
      <Sidebar
        // What was open in it is of no use to them.
        key={came}
        rows={rows}
        open={making ? null : open}
        making={making}
        onOpen={(id) => void bots.onOpen(id)}
        onMake={() => bots.onAsk(true)}
        onRename={bots.onRename}
        onDelete={bots.onDelete}
        onLeave={() => box.current?.focus()}
      />
      <main data-empty={making || talk?.items.length === 0}>
        {making && (
          <Make
            ref={box}
            mark={bots.nextMark}
            onMake={(name, task) => void bots.onMake(name, task)}
            onCancel={open !== null ? () => bots.onAsk(false) : undefined}
          />
        )}
        {!making && bot && talk && (
          <>
            <Conversation
              key={bot.id}
              talk={talk}
              name={bot.name}
              atWork={bot.atWork}
              toEnd={sent + came}
              covered={height + AROUND}
              onNearTop={() => void bots.onMore(talk)}
              question={question}
              frames={frames}
              onAnswer={(id, question, answer) => void bots.onAnswer(id, question, answer)}
              choosings={choosings}
              onChoosing={({ id, item, shown }, choosing) => {
                if (shown.type !== "choices") return;
                bots.onChoosing(item ?? id, { questions: shown.questions, choosing });
              }}
              onRevise={(question) => {
                setRevised(question);
                box.current?.focus();
              }}
              onBack={() => box.current?.focus()}
            />
            <Composer
              key={`${bot.id}-to`}
              ref={box}
              name={bot.name}
              hint={question && question.id === revised ? "修正してほしいことを入力" : null}
              draft={drafts[bot.id] ?? ""}
              onDraft={(text, took) => {
                onWrite(text);
                bots.onDraft(bot.id, text, took);
              }}
              returned={returned[bot.id] ?? NONE}
              queue={talk.queue}
              runs={talk.runs}
              offers={talk.offers}
              onFind={(typed, first) => bots.onFind(bot.id, typed, first)}
              // Its question can be stopped too.
              atWork={bot.atWork || asks}
              asks={question !== null || talk.asking.length > 0}
              onSend={(text) => send(bot.id, text)}
              onStop={() => void bots.onStop(bot.id)}
              onNow={() => void bots.onNow(bot.id)}
              onTakeOut={(id, back) => void bots.onTakeOut(bot.id, id, back)}
              onChoose={(choice) => void bots.onChoose(bot.id, choice)}
              onHeight={setHeight}
              onAbove={() => enter(frames.current?.lastElementChild)}
            />
          </>
        )}
      </main>
    </>
  );
}
