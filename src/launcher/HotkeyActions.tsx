import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

import { useChoosing } from "../shared/keys/useChoosing";
import type { How } from "../shared/page/backend";
import type { Action } from "./ActionRow";
import { Actions } from "./Actions";
import { hotkeyOfItem, type ItemHotkey } from "./backend";
import { ChooseHotkey } from "./ChooseHotkey";

const SET_HOTKEY = {
  name: "ホットキーを設定…",
  also: ["ほっときーをせってい", "Set Hotkey"],
};
const CHANGE_HOTKEY = {
  name: "ホットキーを変更…",
  also: ["ほっときーをへんこう", "Change Hotkey"],
};

type Props = {
  // The id of the item, and what it is called.
  id: string;
  name: string;
  // Nothing when it can have none.
  hotkey: ItemHotkey | null;
  // Whether what can be done is not known yet, and nothing of it is there.
  pending: boolean;
  // What else can be done with it, listed before its hotkey and after.
  before: Action[];
  after: Action[];
  // Whether the hotkey can be chosen now.
  isFree: () => boolean;
  onClose: () => void;
  // Has the keyboard go back to the search while the hotkey chosen is shown.
  onChosen: () => void;
  // Is told each time they are drawn otherwise, `anew` also where they take as much room.
  onResize: (anew: boolean) => void;
};

// What can be done with an item, its hotkey among it, which is chosen in the place of
// the list.
export function HotkeyActions({ id, name, hotkey: first, pending, ...props }: Props) {
  const { before, after, isFree, onClose, onChosen, onResize } = props;
  // What it became since.
  const [became, setBecame] = useState<string | null>();
  const now = became === undefined ? (first?.hotkey ?? null) : became;
  const [step, setStep] = useState<"list" | "choosing" | "chosen">("list");
  // Whether the user came back to the list from the hotkey, which is selected then.
  const [back, setBack] = useState(false);
  // The launcher can be hidden while Rust still answers. The answer is not for what
  // is open next.
  const here = useRef(true);

  const update = useCallback(async () => {
    const found = await hotkeyOfItem(id);
    if (found) setBecame(found.hotkey);
  }, [id]);
  // Without one there is no row to choose it from, so the id of the item is asked about never.
  const of = first?.id ?? (id as ItemHotkey["id"]);
  const { inUse, start, replace, remove } = useChoosing(of, update);

  useEffect(() => {
    here.current = true;
    return () => {
      here.current = false;
    };
  }, []);
  // The window goes by what is drawn.
  // react-doctor-disable-next-line react-doctor/no-prop-callback-in-effect
  useLayoutEffect(() => onResize(true), [onResize, step, inUse]);

  async function choose() {
    if (!isFree()) return;
    setStep("choosing");
    setBack(true);
    ended(await start());
  }

  function ended(how: How | undefined) {
    if (!here.current) return;
    if (how === "left") onClose();
    else setStep(how === "chosen" ? "chosen" : "list");
    if (how === "chosen") onChosen();
  }

  if (step === "list") {
    const own = {
      ...(now === null ? SET_HOTKEY : CHANGE_HOTKEY),
      apart: true,
      run: () => void choose(),
    };
    return (
      <Actions
        actions={[...before, ...(first ? [own] : []), ...after]}
        pending={pending}
        first={back ? before.length : 0}
        onClose={onClose}
        onResize={onResize}
      />
    );
  }
  return (
    <ChooseHotkey
      of={of}
      name={name}
      hotkey={now}
      chosen={step === "chosen"}
      inUse={inUse}
      onReplace={replace}
      onRemove={remove}
      onClose={onClose}
    />
  );
}
