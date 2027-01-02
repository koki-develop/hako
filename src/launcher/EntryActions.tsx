import { ENTER, type Shortcut } from "../shared/keys/shortcuts";
import type { Action } from "./ActionRow";
import { Actions } from "./Actions";
import { ActionsPlace } from "./ActionsPlace";
import type { Hit, ItemAction, Offer, TakeAnswer } from "./backend";
import { HotkeyActions } from "./HotkeyActions";
import { WITH_COMMAND } from "./keys";
import { COPY, PASTE } from "./matching";
import { enterOn } from "./results";
import type { OpenActions } from "./useEntryActions";

// What can be done with an answer, in the order the actions list it.
const ANSWER_ACTIONS: { how: TakeAnswer; name: string; also: string[]; shortcut: Shortcut }[] = [
  { how: "copy", name: "コピー", also: COPY, shortcut: ENTER },
  { how: "paste", name: "貼り付け", also: PASTE, shortcut: WITH_COMMAND },
];

// What Enter does is found by these too.
const ALSO_ENTER: Record<string, string[]> = {
  開く: ["ひらく", "Open"],
  実行: ["じっこう", "Run"],
  有効化: ["ゆうこうか", "Enable"],
  権限を設定: ["けんげんをせってい", "Set Permission"],
};

const ITEM_ACTIONS: Record<ItemAction, Pick<Action, "name" | "also" | "danger" | "apart">> = {
  quit: { name: "終了", also: ["しゅうりょう", "Quit"] },
  forceQuit: { name: "強制終了", also: ["きょうせいしゅうりょう", "Force Quit"], danger: true },
  uninstall: { name: "アンインストール…", also: ["Uninstall"], danger: true, apart: true },
  uninstallExtension: {
    name: "アンインストール…",
    also: ["Uninstall"],
    danger: true,
    apart: true,
  },
  openSettings: { name: "設定を開く", also: ["せっていをひらく", "Open Settings"] },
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
  // Is told each time they are drawn otherwise, `anew` also where they take as much room.
  onResize: (anew: boolean) => void;
};

// What can be done with a row of the launcher, what Enter does first. The hotkey alone is
// chosen here.
export function EntryActions({ open, isLooking, onEnter, act, takeOut, onClose, ...props }: Props) {
  if (open.kind === "answer") {
    const actions = ANSWER_ACTIONS.map(({ how, ...action }) => ({
      ...action,
      run: () => void takeOut(open.copied, how),
    }));
    return (
      <ActionsPlace>
        <Actions actions={actions} onClose={onClose} onResize={props.onResize} />
      </ActionsPlace>
    );
  }

  const { hit, offers } = open;
  const enterName = enterOn(open);
  const enter: Action = {
    name: enterName,
    also: ALSO_ENTER[enterName],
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
  const pending = offers === undefined;
  const { actions, hotkey } = offers ?? { actions: [], hotkey: null };

  // An app goes at the end, and the settings of a feature have more of it than its hotkey, so they
  // are below that. The input is the same one before they are known and after, or what is composed
  // in it would be cut off.
  const isLast = ({ action }: Offer) => action === "uninstall" || action === "openSettings";
  const last = actions.filter(isLast);
  const others = actions.filter((offer) => !isLast(offer));
  return (
    <ActionsPlace pending={pending}>
      <HotkeyActions
        id={hit.id}
        name={hit.name}
        hotkey={hotkey}
        pending={pending}
        before={[enter, ...ofItem(hit, others)]}
        after={ofItem(hit, last)}
        isFree={() => !isLooking()}
        onClose={onClose}
        {...props}
      />
    </ActionsPlace>
  );
}
