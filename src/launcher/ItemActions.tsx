import { type Action, Actions } from "./Actions";
import { actOnItem, type ItemAction } from "./backend";
import type { OpenActions } from "./useItemActions";

const ACTIONS: Record<ItemAction, Pick<Action, "name" | "danger">> = {
  quit: { name: "終了" },
  forceQuit: { name: "強制終了", danger: true },
};

type Props = { open: OpenActions; onClose: () => void };

// What can be done with an item of the launcher. Rust hides the launcher as it does
// one, which closes the list.
export function ItemActions({ open: { hit, actions }, onClose }: Props) {
  return (
    <Actions
      actions={actions.map((action) => ({
        ...ACTIONS[action],
        run: () => void actOnItem(hit.id, action),
      }))}
      onBack={onClose}
      onClose={onClose}
    />
  );
}
