import { useCallback, useRef, useState } from "react";
// The pages have no View Transitions for it to skip.
// react-doctor-disable-next-line react-doctor/no-flush-sync
import { flushSync } from "react-dom";

import { type ItemAction, itemActions, type TakeAnswer } from "./backend";
import { ENTER, type Shortcut, WITH_COMMAND } from "./keys";
import type { Entry } from "./results";

type Item = Extract<Entry, { kind: "item" }>;
type Answer = Extract<Entry, { kind: "answer" }>;

// What can be done with an answer, in the order the actions list it.
export const ANSWER_ACTIONS: { how: TakeAnswer; name: string; shortcut: Shortcut }[] = [
  { how: "copy", name: "コピー", shortcut: ENTER },
  { how: "paste", name: "貼り付け", shortcut: WITH_COMMAND },
];

// The actions that are open, and the row they are for. It is the selected one for
// as long as they are open, whatever the list does under them.
export type OpenActions = (Item & { actions: ItemAction[] }) | Answer;

// What can be done with the selected row besides what Enter does. For an item, Rust
// is asked for it as it is opened.
export function useEntryActions(selected: Entry | undefined) {
  const [open, setOpen] = useState<OpenActions>();
  // The row Rust was asked for the actions of, until it answers or something else
  // was done meanwhile.
  const asking = useRef<Entry>(undefined);

  // The row is gone from the list.
  if (open && open.id !== selected?.id) setOpen(undefined);

  async function openFor(entry: Entry) {
    if (entry.kind === "answer") {
      setOpen(entry);
      return;
    }
    asking.current = entry;
    const actions = await itemActions(entry.hit.id);
    if (asking.current !== entry) return;
    asking.current = undefined;
    // At once: a key pressed before the list has the keyboard would open the app.
    flushSync(() => setOpen({ ...entry, actions }));
  }

  // Closes them, and those that were about to open.
  const close = useCallback(() => {
    asking.current = undefined;
    setOpen(undefined);
  }, []);

  // How many rows they take: with nothing to do, they say so in one.
  const actionCount =
    open && (open.kind === "item" ? Math.max(open.actions.length, 1) : ANSWER_ACTIONS.length);

  return { open, actionCount, isOpening: () => asking.current !== undefined, openFor, close };
}
