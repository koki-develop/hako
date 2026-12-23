import { type Action, Actions } from "./Actions";
import { actOnItem, type ItemAction, type TakeAnswer } from "./backend";
import { ANSWER_ACTIONS, type OpenActions } from "./useEntryActions";

const ITEM_ACTIONS: Record<ItemAction, Pick<Action, "name" | "danger">> = {
  quit: { name: "終了" },
  forceQuit: { name: "強制終了", danger: true },
};

type Props = {
  open: OpenActions;
  takeOut: (copied: string, how: TakeAnswer) => Promise<void>;
  onClose: () => void;
};

// What can be done with a row of the launcher. Rust hides the launcher as it does
// one, which closes the list.
export function EntryActions({ open, takeOut, onClose }: Props) {
  const actions: Action[] =
    open.kind === "item"
      ? open.actions.map((action) => ({
          ...ITEM_ACTIONS[action],
          run: () => void actOnItem(open.hit.id, action),
        }))
      : ANSWER_ACTIONS.map(({ how, name, shortcut }) => ({
          name,
          shortcut,
          run: () => void takeOut(open.copied, how),
        }));
  return <Actions actions={actions} onBack={onClose} onClose={onClose} />;
}
