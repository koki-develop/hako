import { ENTER, type Shortcut } from "../shared/keys/shortcuts";
import { type Action, Actions } from "./Actions";
import type { Hit, ItemAction, Offer, TakeAnswer } from "./backend";
import { HotkeyActions } from "./HotkeyActions";
import { WITH_COMMAND } from "./keys";
import { enterOn } from "./results";
import type { OpenActions } from "./useEntryActions";

// What can be done with an answer, in the order the actions list it.
const ANSWER_ACTIONS: { how: TakeAnswer; name: string; shortcut: Shortcut }[] = [
  { how: "copy", name: "コピー", shortcut: ENTER },
  { how: "paste", name: "貼り付け", shortcut: WITH_COMMAND },
];

const ITEM_ACTIONS: Record<ItemAction, Pick<Action, "name" | "danger" | "apart">> = {
  quit: { name: "終了" },
  forceQuit: { name: "強制終了", danger: true },
  uninstall: { name: "アンインストール…", danger: true, apart: true },
  uninstallExtension: { name: "アンインストール…", danger: true, apart: true },
};

type Props = {
  open: OpenActions;
  // Whether the files of the app are looked for, as it is to be uninstalled.
  isLooking: () => boolean;
  // What Enter does with the row.
  onEnter: () => void;
  act: (id: string, action: ItemAction) => void;
  takeOut: (copied: string, how: TakeAnswer) => Promise<void>;
  onClose: () => void;
  // Has the keyboard go back to the search while the hotkey chosen is shown.
  onChosen: () => void;
  // Is told each time they are drawn at another height.
  onResize: () => void;
};

// What can be done with a row of the launcher, what Enter does first. The hotkey alone is
// chosen here.
export function EntryActions({ open, isLooking, onEnter, act, takeOut, onClose, ...props }: Props) {
  if (open.kind === "answer") {
    const actions = ANSWER_ACTIONS.map(({ how, name, shortcut }) => ({
      name,
      shortcut,
      run: () => void takeOut(open.copied, how),
    }));
    return <Actions actions={actions} onBack={onClose} onClose={onClose} />;
  }

  const { hit, hotkey, actions } = open;
  const enter: Action = {
    name: enterOn(open),
    shortcut: ENTER,
    run: () => {
      if (!isLooking()) onEnter();
    },
  };
  const ofItem = ({ id }: Hit, offers: Offer[]): Action[] =>
    offers.map(({ action, permitted }) => ({
      ...ITEM_ACTIONS[action],
      permitted,
      run: () => act(id, action),
    }));
  if (!hotkey) {
    return (
      <Actions actions={[enter, ...ofItem(hit, actions)]} onBack={onClose} onClose={onClose} />
    );
  }

  // An app goes at the end.
  const goes = actions.filter(({ action }) => action === "uninstall");
  const others = actions.filter(({ action }) => action !== "uninstall");
  return (
    <HotkeyActions
      name={hit.name}
      hotkey={hotkey}
      before={[enter, ...ofItem(hit, others)]}
      after={ofItem(hit, goes)}
      isFree={() => !isLooking()}
      onClose={onClose}
      {...props}
    />
  );
}
