import { useEffect, useRef } from "react";

import type { Box } from "./Composer";
import { Make } from "./Make";
import { Sidebar } from "./Sidebar";
import { Talking } from "./Talking";
import { useBots } from "./useBots";
import { useQuestion } from "./useQuestion";
import { whoIs } from "./who";

export function Bots() {
  const bots = useBots();
  const { rows, open, making, talk, came } = bots;
  const who = whoIs(rows, open);
  const asked = useQuestion(talk);
  const box = useRef<Box>(null);

  // They came to see and answer, whatever had the keyboard before.
  useEffect(() => {
    if (came > 0) box.current?.focus();
  }, [came]);

  return (
    <>
      <Sidebar
        // What was open in it is of no use to them.
        key={came}
        rows={rows}
        open={making ? null : open}
        making={making}
        onOpen={(id) => void bots.onOpen(id)}
        onExpand={bots.onExpand}
        onMake={() => bots.onAsk(true)}
        onRename={bots.onRename}
        onDelete={bots.onDelete}
        onLeave={() => box.current?.focus()}
      />
      <main
        data-empty={
          making || (talk?.items.length === 0 && !["failed", "heldUp"].includes(talk.state.type))
        }
      >
        {making && (
          <Make
            ref={box}
            mark={bots.nextMark}
            onMake={(name, task) => void bots.onMake(name, task)}
            onCancel={open !== null ? () => bots.onAsk(false) : undefined}
          />
        )}
        {!making && who && talk && (
          <Talking bots={bots} who={who} talk={talk} asked={asked} box={box} />
        )}
      </main>
    </>
  );
}
