import { useRef } from "react";

import { type Action, Actions } from "./Actions";
import { actOnItem, type ItemAction, leaveUninstall, type TakeAnswer } from "./backend";
import { ANSWER_ACTIONS, type OpenActions } from "./useEntryActions";

const ITEM_ACTIONS: Record<ItemAction, Pick<Action, "name" | "danger" | "apart">> = {
  quit: { name: "終了" },
  forceQuit: { name: "強制終了", danger: true },
  uninstall: { name: "アンインストール…", danger: true, apart: true },
};

type Props = {
  open: OpenActions;
  takeOut: (copied: string, how: TakeAnswer) => Promise<void>;
  onClose: () => void;
};

// What can be done with a row of the launcher. As it does one, Rust hides the
// launcher or turns it to another screen, which closes the list.
export function EntryActions({ open, takeOut, onClose }: Props) {
  // The files of an app are looked for before the launcher turns to them, and the list
  // stays until then.
  const isLooking = useRef(false);

  function act(id: string, action: ItemAction) {
    if (isLooking.current) return;
    isLooking.current = action === "uninstall";
    void actOnItem(id, action);
  }

  function close() {
    if (isLooking.current) void leaveUninstall();
    onClose();
  }

  const actions: Action[] =
    open.kind === "item"
      ? open.actions.map(({ action, permitted }) => ({
          ...ITEM_ACTIONS[action],
          permitted,
          run: () => act(open.hit.id, action),
        }))
      : ANSWER_ACTIONS.map(({ how, name, shortcut }) => ({
          name,
          shortcut,
          run: () => void takeOut(open.copied, how),
        }));
  return <Actions actions={actions} onBack={close} onClose={close} />;
}
