import { useState } from "react";

import type { Returned } from "./backend";
import { Composer } from "./Composer";
import { Conversation } from "./Conversation";
import { Sidebar } from "./Sidebar";
import { useBots } from "./useBots";

// How much room there is between the conversation and the box to write in, and below it.
const AROUND = 36 + 16;

const NONE: Returned[] = [];

export function Bots() {
  const bots = useBots();
  const { rows, open, talk, drafts, returned } = bots;
  const [sent, setSent] = useState(0);
  const [height, setHeight] = useState(0);
  const bot = rows.find(({ id }) => id === open);

  const send = (id: string, text: string) => {
    setSent((sent) => sent + 1);
    void bots.onSay(id, text);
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
            />
            <Composer
              key={`${bot.id}-to`}
              name={bot.name}
              draft={drafts[bot.id] ?? ""}
              onDraft={(text, took) => bots.onDraft(bot.id, text, took)}
              returned={returned[bot.id] ?? NONE}
              queue={talk.queue}
              runs={talk.runs}
              atWork={bot.atWork}
              onSend={(text) => send(bot.id, text)}
              onStop={() => void bots.onStop(bot.id)}
              onNow={() => void bots.onNow(bot.id)}
              onTakeOut={(id, back) => void bots.onTakeOut(bot.id, id, back)}
              onChoose={(choice) => void bots.onChoose(bot.id, choice)}
              onHeight={setHeight}
            />
          </>
        )}
      </main>
    </>
  );
}
