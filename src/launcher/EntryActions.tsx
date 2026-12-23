import { useCallback, useRef } from "react";

import { type Action, Actions } from "./Actions";
import {
  actOnItem,
  type Hit,
  type ItemAction,
  leaveUninstall,
  type Offer,
  type TakeAnswer,
} from "./backend";
import { HotkeyActions } from "./HotkeyActions";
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
  // Has the keyboard go back to the search while the hotkey chosen is shown.
  onChosen: () => void;
  // Is told each time they are drawn at another height.
  onResize: () => void;
};

// What can be done with a row of the launcher. As it does one, Rust hides the
// launcher or turns it to another screen, which closes the list. The hotkey alone is
// chosen here.
export function EntryActions({ open, takeOut, onClose, ...props }: Props) {
  // The files of an app are looked for before the launcher turns to them, and the list
  // stays until then.
  const isLooking = useRef(false);

  function act(id: string, action: ItemAction) {
    if (isLooking.current) return;
    isLooking.current = action === "uninstall";
    void actOnItem(id, action);
  }

  const close = useCallback(() => {
    if (isLooking.current) void leaveUninstall();
    onClose();
  }, [onClose]);

  const ofItem = ({ id }: Hit, offers: Offer[]): Action[] =>
    offers.map(({ action, permitted }) => ({
      ...ITEM_ACTIONS[action],
      permitted,
      run: () => act(id, action),
    }));

  if (open.kind === "item" && open.hotkey) {
    const { hit, hotkey, actions } = open;
    // An app goes at the end.
    const goes = actions.filter(({ action }) => action === "uninstall");
    const others = actions.filter(({ action }) => action !== "uninstall");
    return (
      <HotkeyActions
        name={hit.name}
        hotkey={hotkey}
        before={ofItem(hit, others)}
        after={ofItem(hit, goes)}
        isFree={() => !isLooking.current}
        onClose={close}
        {...props}
      />
    );
  }

  const actions: Action[] =
    open.kind === "item"
      ? ofItem(open.hit, open.actions)
      : ANSWER_ACTIONS.map(({ how, name, shortcut }) => ({
          name,
          shortcut,
          run: () => void takeOut(open.copied, how),
        }));
  return <Actions actions={actions} onBack={close} onClose={close} />;
}
