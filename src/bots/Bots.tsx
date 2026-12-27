import { useEffect, useEffectEvent, useRef } from "react";

import { droppedFiles } from "./backend";
import type { Box } from "./Composer";
import { useKeepKeyboard } from "./keyboard";
import { Make } from "./Make";
import { loaded } from "./parts";
import { Setup } from "./Setup";
import { Sidebar } from "./Sidebar";
import { Talking } from "./Talking";
import { useAttaching } from "./useAttaching";
import { useBots } from "./useBots";
import { useDrop } from "./useDrop";
import { useQuestion } from "./useQuestion";
import { whoIs } from "./who";

export function Bots() {
  const bots = useBots();
  const { rows, open, making, setup, isTalking, talk, came } = bots;
  const who = whoIs(rows, open);
  const asked = useQuestion(talk);
  const box = useRef<Box>(null);
  useKeepKeyboard();

  // Before who the conversation is with, as the user can go to another one before what
  // they attached is there.
  const attaching = useAttaching();
  const { found } = attaching;
  // The box of who is open does so by itself, as the user can be converting in it.
  const boxed = isTalking ? open : null;
  const onFound = useEffectEvent(() => {
    for (const [id, draft] of Object.entries(bots.drafts)) {
      const isLoading = draft.some((part) => part.type === "loading" && found[part.key]);
      if (isLoading && id !== boxed) bots.onDraft(id, loaded(draft, found), null);
    }
  });
  useEffect(() => onFound(), [found]);
  const place = useRef<HTMLElement>(null);
  // There can be nobody to give it to.
  const takes = isTalking && who !== null && talk !== null && talk.state.type !== "stopped";
  const isOver = useDrop(takes ? place : null, ({ dataTransfer, clientX: left, clientY: top }) => {
    const files = Array.from(dataTransfer!.files);
    const attached = attaching.attachFiles(who!.id, files, droppedFiles());
    box.current?.attach?.(attached, { left, top });
  });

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
        lively={bots.lively}
        open={setup ? setup.row.id : boxed}
        onOpen={(id) => {
          void bots.onOpen(id);
          // Who is open already has the same box, which the press took the keyboard from.
          box.current?.focus();
        }}
        onExpand={bots.onExpand}
        onMake={() => {
          bots.onAskMake();
          // The place to make one can be there already, and the menu was opened from beside it.
          box.current?.focus();
        }}
        onRename={bots.onRename}
        onSetup={(id) => {
          void bots.onAskSetup(id);
          // What was in its place has it until then, also the setup of the same Bot.
          box.current?.focus();
        }}
        onDelete={bots.onDelete}
        onLeave={() => box.current?.focus()}
      />
      <main
        ref={place}
        data-empty={
          making || (talk?.items.length === 0 && !["failed", "heldUp"].includes(talk.state.type))
        }
      >
        {making && (
          <Make
            ref={box}
            mark={bots.nextMark}
            onMake={(name, mark, task) => void bots.onMake(name, mark, task)}
            onCancel={open !== null ? bots.onBack : undefined}
          />
        )}
        {setup && (
          <Setup
            key={setup.row.id}
            ref={box}
            row={setup.row}
            task={setup.task}
            notes={setup.notes}
            onSave={(changes) => bots.onSetUp(setup.row.id, changes)}
            onClose={bots.onBack}
          />
        )}
        {isTalking && who && talk && (
          <Talking
            bots={bots}
            who={who}
            talk={talk}
            asked={asked}
            box={box}
            attaching={attaching}
            isOver={isOver}
          />
        )}
      </main>
    </>
  );
}
