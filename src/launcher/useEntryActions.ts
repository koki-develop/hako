import { useCallback, useRef, useState } from "react";
// The pages have no View Transitions for it to skip.
// react-doctor-disable-next-line react-doctor/no-flush-sync
import { flushSync } from "react-dom";

import {
  actOnItem,
  hotkeyOfItem,
  type ItemAction,
  itemActions,
  type ItemHotkey,
  leaveUninstall,
  type Offer,
  type TakeAnswer,
} from "./backend";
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
export type OpenActions = (Item & { actions: Offer[]; hotkey: ItemHotkey | null }) | Answer;

export function hasActions(entry: Entry): boolean {
  return entry.kind === "answer" || entry.hit.hasActions;
}

// What can be done with the selected row besides what Enter does. For an item, Rust
// is asked for it as it is opened.
export function useEntryActions(selected: Entry | undefined) {
  const [open, setOpen] = useState<OpenActions>();
  // The row Rust was asked for the actions of, until it answers or something else
  // was done meanwhile.
  const asking = useRef<Entry>(undefined);
  // Whether the files of an app are looked for, before the launcher turns to them. The
  // actions stay until then, and do nothing else.
  const looking = useRef(false);

  // The row is gone from the list.
  if (open && open.id !== selected?.id) setOpen(undefined);

  async function openFor(entry: Entry) {
    looking.current = false;
    if (entry.kind === "answer") {
      setOpen(entry);
      return;
    }
    asking.current = entry;
    const { id } = entry.hit;
    const [actions, hotkey] = await Promise.all([itemActions(id), hotkeyOfItem(id)]);
    if (asking.current !== entry) return;
    asking.current = undefined;
    // At once: a key pressed before the list has the keyboard would open the app.
    flushSync(() => setOpen({ ...entry, actions, hotkey }));
  }

  // Closes them, and those that were about to open.
  const close = useCallback(() => {
    asking.current = undefined;
    setOpen(undefined);
  }, []);

  // Closes them for the user, who then does not want the app uninstalled either.
  const leave = useCallback(() => {
    if (looking.current) void leaveUninstall();
    looking.current = false;
    close();
  }, [close]);

  // As it does one, Rust hides the launcher or turns it to another screen, which closes them.
  function act(id: string, action: ItemAction) {
    if (looking.current) return;
    looking.current = action === "uninstall";
    void actOnItem(id, action);
  }

  return {
    open,
    isOpening: () => asking.current !== undefined,
    isLooking: () => looking.current,
    openFor,
    act,
    close,
    leave,
  };
}
