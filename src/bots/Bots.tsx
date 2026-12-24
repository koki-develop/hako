import { useRef, useState } from "react";

import type { Returned } from "./backend";
import { type Box, Composer } from "./Composer";
import { Conversation } from "./Conversation";
import { enter } from "./frames";
import { Sidebar } from "./Sidebar";
import { type BotsNow, useBots } from "./useBots";
import { useQuestion } from "./useQuestion";
import { whoIs } from "./who";

// How much room there is between the conversation and the box to write in, and below it.
const AROUND = 36 + 16;
// How much there is below the conversation without the box.
const BELOW = 44;

const NONE: Returned[] = [];

export function Bots() {
  const bots = useBots();
  const { rows, open, talk, drafts, choosings, returned } = bots;
  const [sent, setSent] = useState(0);
  const [height, setHeight] = useState(0);
  const who = whoIs(rows, open);

  const { asks, question, isMeant, onWrite } = useQuestion(talk);
  // The plan that the user wants to be different.
  const [revised, setRevised] = useState("");
  const box = useRef<Box>(null);
  const frames = useRef<HTMLDivElement>(null);

  // Who is not there any more gets nothing, but what is written is still the user's.
  const closed = talk?.state.type === "stopped";
  const writes = !closed || (who !== null && hasDraft(bots, who.id));

  const send = (id: string, text: string) => {
    setSent((sent) => sent + 1);
    void bots.onSay(id, text, isMeant());
  };

  return (
    <>
      <Sidebar
        rows={rows}
        open={open}
        onOpen={(id) => void bots.onOpen(id)}
        onExpand={bots.onExpand}
      />
      <main data-empty={talk?.items.length === 0}>
        {who && talk && (
          <>
            <Conversation
              key={who.id}
              talk={talk}
              bot={who.bot}
              name={who.name}
              atWork={who.atWork}
              sent={sent}
              covered={writes ? height + AROUND : BELOW}
              onNearTop={() => void bots.onMore(talk)}
              question={question}
              frames={frames}
              onAnswer={(of, question, answer) => void bots.onAnswer(of, question, answer)}
              choosings={choosings}
              onChoosing={({ id: asked, item, shown }, choosing) => {
                if (shown.type !== "choices") return;
                bots.onChoosing(item ?? asked, { questions: shown.questions, choosing });
              }}
              onRevise={(question) => {
                setRevised(question);
                box.current?.focus();
              }}
              onBack={() => box.current?.focus()}
            />
            {writes && (
              <Composer
                key={`${who.id}-to`}
                ref={box}
                name={who.name}
                hint={question && question.id === revised ? "修正してほしいことを入力" : null}
                draft={drafts[who.id] ?? ""}
                onDraft={(text, took) => {
                  onWrite(text);
                  bots.onDraft(who.id, text, took);
                }}
                returned={returned[who.id] ?? NONE}
                queue={talk.queue}
                runs={talk.runs}
                offers={talk.offers}
                onFind={(typed, first) => bots.onFind(who.id, typed, first)}
                // Its question can be stopped too.
                atWork={who.atWork || asks}
                closed={closed}
                asks={question !== null || talk.asking.length > 0}
                onSend={(text) => send(who.id, text)}
                onStop={() => void bots.onStop(who.id)}
                onNow={() => void bots.onNow(who.id)}
                onTakeOut={(said, back) => void bots.onTakeOut(who.id, said, back)}
                onChoose={(choice) => void bots.onChoose(who.id, choice)}
                onHeight={setHeight}
                onAbove={() => enter(frames.current?.lastElementChild)}
              />
            )}
          </>
        )}
      </main>
    </>
  );
}

function hasDraft({ drafts, returned }: BotsNow, id: string): boolean {
  return Boolean(drafts[id]) || (returned[id] ?? NONE).length > 0;
}
