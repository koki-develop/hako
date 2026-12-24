import { useRef, useState } from "react";

import type { Returned } from "./backend";
import { type Box, Composer } from "./Composer";
import { Conversation } from "./Conversation";
import { Sidebar } from "./Sidebar";
import { useBots } from "./useBots";
import { useQuestion } from "./useQuestion";

// How much room there is between the conversation and the box to write in, and below it.
const AROUND = 36 + 16;

const NONE: Returned[] = [];

export function Bots() {
  const bots = useBots();
  const { rows, open, talk, drafts, choosings, returned } = bots;
  const [sent, setSent] = useState(0);
  const [height, setHeight] = useState(0);
  const bot = rows.find(({ id }) => id === open);

  const { asks, question, isMeant, onWrite } = useQuestion(talk);
  // The plan that the user wants to be different.
  const [revised, setRevised] = useState("");
  const box = useRef<Box>(null);
  const frame = useRef<HTMLFormElement>(null);

  const send = (id: string, text: string) => {
    setSent((sent) => sent + 1);
    void bots.onSay(id, text, isMeant());
  };

  return (
    <>
      <Sidebar rows={rows} open={open} onOpen={(id) => void bots.onOpen(id)} />
      <main data-empty={talk?.items.length === 0}>
        {bot && talk && (
          <>
            <Conversation
              key={bot.id}
              talk={talk}
              name={bot.name}
              atWork={bot.atWork}
              sent={sent}
              covered={height + AROUND}
              onNearTop={() => void bots.onMore(talk)}
              question={question}
              frame={frame}
              onAnswer={(question, answer) => void bots.onAnswer(bot.id, question, answer)}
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
              // Its question can be stopped too.
              atWork={bot.atWork || asks}
              asks={question !== null}
              onSend={(text) => send(bot.id, text)}
              onStop={() => void bots.onStop(bot.id)}
              onNow={() => void bots.onNow(bot.id)}
              onTakeOut={(id, back) => void bots.onTakeOut(bot.id, id, back)}
              onChoose={(choice) => void bots.onChoose(bot.id, choice)}
              onHeight={setHeight}
              onAbove={() => {
                // The one that is the closest: the answers, or what can be written.
                const { current } = frame;
                const yes = current?.querySelector<HTMLElement>(".yes:enabled");
                (yes ?? current?.querySelector("textarea"))?.focus();
              }}
            />
          </>
        )}
      </main>
    </>
  );
}
