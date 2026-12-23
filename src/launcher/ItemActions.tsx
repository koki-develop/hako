import { useRef } from "react";

import { type Action, Actions } from "./Actions";
import { actOnItem, type ItemAction, leaveUninstall } from "./backend";
import type { OpenActions } from "./useItemActions";

const ACTIONS: Record<ItemAction, Pick<Action, "name" | "danger" | "apart">> = {
  quit: { name: "終了" },
  forceQuit: { name: "強制終了", danger: true },
  uninstall: { name: "アンインストール…", danger: true, apart: true },
};

type Props = { open: OpenActions; onClose: () => void };

// What can be done with an item of the launcher. As it does one, Rust hides the
// launcher or turns it to another screen, which closes the list.
export function ItemActions({ open: { hit, actions }, onClose }: Props) {
  // The files of an app are looked for before the launcher turns to them, and the list
  // stays until then.
  const isLooking = useRef(false);

  function run(action: ItemAction) {
    if (isLooking.current) return;
    isLooking.current = action === "uninstall";
    void actOnItem(hit.id, action);
  }

  function close() {
    if (isLooking.current) void leaveUninstall();
    onClose();
  }

  return (
    <Actions
      actions={actions.map(({ action, permitted }) => ({
        ...ACTIONS[action],
        permitted,
        run: () => run(action),
      }))}
      onBack={close}
      onClose={close}
    />
  );
}
