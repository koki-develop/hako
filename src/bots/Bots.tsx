import { useRef, useState } from "react";

import { type Box, Composer } from "./Composer";
import { type Asked, Conversation } from "./Conversation";
import { Sidebar } from "./Sidebar";
import { useBots } from "./useBots";
import { useQuestion } from "./useQuestion";

// How much room there is between the conversation and the box to write in, and below it.
const AROUND = 36 + 16;

export function Bots() {
  const { rows, open, talk, drafts, onOpen, onMore, onDraft, onSay, onAnswer } = useBots();
  const [sent, setSent] = useState(0);
  const [height, setHeight] = useState(0);
  const bot = rows.find(({ id }) => id === open);

  const { asks, question, onWrite } = useQuestion(talk);
  // The plan that the user wants to be different.
  const [revised, setRevised] = useState("");
  const [choosings, setChoosings] = useState<Record<string, Asked>>({});
  const box = useRef<Box>(null);
  const frame = useRef<HTMLFormElement>(null);

  const send = async (id: string, text: string) => {
    const said = await onSay(id, text, question !== null);
    if (said) setSent((sent) => sent + 1);
    return said;
  };

  return (
    <>
      <Sidebar rows={rows} open={open} onOpen={(id) => void onOpen(id)} />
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
              onNearTop={() => void onMore(talk)}
              question={question}
              frame={frame}
              onAnswer={(question, answer) => void onAnswer(bot.id, question, answer)}
              choosings={choosings}
              onChoosing={({ id, item, shown }, choosing) => {
                if (shown.type !== "choices") return;
                const { questions } = shown;
                setChoosings((all) => ({ ...all, [item ?? id]: { questions, choosing } }));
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
              onDraft={(text) => {
                onWrite(text);
                onDraft(bot.id, text);
              }}
              // What is sent answers the question, so not before the user sees it.
              busy={bot.atWork || (asks && question === null)}
              onSend={(text) => send(bot.id, text)}
              onHeight={setHeight}
              onUp={() => {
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
