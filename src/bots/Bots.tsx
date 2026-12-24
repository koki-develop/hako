import { useState } from "react";

import { Composer } from "./Composer";
import { Conversation } from "./Conversation";
import { Sidebar } from "./Sidebar";
import { useBots } from "./useBots";

// How much room there is between the conversation and the box to write in, and below it.
const AROUND = 36 + 16;

export function Bots() {
  const { rows, open, talk, drafts, onOpen, onMore, onDraft, onSay } = useBots();
  const [sent, setSent] = useState(0);
  const [height, setHeight] = useState(0);
  const bot = rows.find(({ id }) => id === open);

  const send = async (id: string, text: string) => {
    const said = await onSay(id, text);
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
            />
            <Composer
              key={`${bot.id}-to`}
              name={bot.name}
              draft={drafts[bot.id] ?? ""}
              onDraft={(text) => onDraft(bot.id, text)}
              busy={bot.atWork}
              onSend={(text) => send(bot.id, text)}
              onHeight={setHeight}
            />
          </>
        )}
      </main>
    </>
  );
}
