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
} from "./backend";
import type { Entry } from "./results";

type Item = Extract<Entry, { kind: "item" }>;
type Answer = Extract<Entry, { kind: "answer" }>;

// The actions that are open, and the row they are for. It is the selected one for
// as long as they are open, whatever the list does under them. What an item offers is not there
// until Rust answers.
export type OpenActions = (Item & { offers?: Offers }) | Answer;
type Offers = { actions: Offer[]; hotkey: ItemHotkey | null };

export function hasActions(entry: Entry): boolean {
  return entry.kind === "answer" || entry.hit.hasActions;
}

// Whether the actions are in sight.
export function isListed(open: OpenActions | undefined): boolean {
  return open !== undefined && (open.kind === "answer" || open.offers !== undefined);
}

// What can be done with the selected row besides what Enter does. For an item, Rust
// is asked for it as it is opened.
export function useEntryActions(selected: Entry | undefined) {
  const [open, setOpen] = useState<OpenActions>();
  // The row Rust was asked for the actions of, until it answers or they are closed.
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
    // At once: what is typed from now on is for the actions.
    flushSync(() => setOpen(entry));
    const { id } = entry.hit;
    // Rust records its failures.
    const offers = await Promise.all([itemActions(id), hotkeyOfItem(id)]).catch(() => null);
    if (asking.current !== entry) return;
    asking.current = undefined;
    if (!offers) {
      setOpen(undefined);
      return;
    }
    const [actions, hotkey] = offers;
    flushSync(() => setOpen({ ...entry, offers: { actions, hotkey } }));
  }

  // Closes them, also while Rust is asked.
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
    isLooking: () => looking.current,
    openFor,
    act,
    close,
    leave,
  };
}
