import { useCallback, useRef, useState } from "react";
// The pages have no View Transitions for it to skip.
// react-doctor-disable-next-line react-doctor/no-flush-sync
import { flushSync } from "react-dom";

import { type Hit, hotkeyOfItem, type ItemAction, itemActions, type ItemHotkey } from "./backend";

// The actions that are open, and the item they are for. It is the selected one for
// as long as they are open, whatever the list does under them.
export type OpenActions = { hit: Hit; actions: ItemAction[]; hotkey: ItemHotkey | null };

// What can be done with the selected item besides running it, which Rust is asked
// for as it is opened.
export function useItemActions(selected: Hit | undefined) {
  const [open, setOpen] = useState<OpenActions>();
  // The item Rust was asked for the actions of, until it answers or something else
  // was done meanwhile.
  const asking = useRef<Hit>(undefined);

  // The app is gone from the list.
  if (open && open.hit.id !== selected?.id) setOpen(undefined);

  async function openFor(hit: Hit) {
    asking.current = hit;
    const [actions, hotkey] = await Promise.all([itemActions(hit.id), hotkeyOfItem(hit.id)]);
    if (asking.current !== hit) return;
    asking.current = undefined;
    // At once: a key pressed before the list has the keyboard would open the app.
    flushSync(() => setOpen({ hit, actions, hotkey }));
  }

  // Closes them, and those that were about to open.
  const close = useCallback(() => {
    asking.current = undefined;
    setOpen(undefined);
  }, []);

  return { open, isOpening: () => asking.current !== undefined, openFor, close };
}
