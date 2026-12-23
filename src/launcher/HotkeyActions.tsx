import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

import type { How } from "../backend";
import { useChoosing } from "../useChoosing";
import { type Action, Actions } from "./Actions";
import { hotkeyOfItem, type ItemHotkey } from "./backend";
import { ChooseHotkey } from "./ChooseHotkey";

type Props = {
  // What the app is called.
  name: string;
  hotkey: ItemHotkey;
  // What else can be done with it.
  others: Action[];
  onClose: () => void;
  // Has the keyboard go back to the search while the hotkey chosen is shown.
  onChosen: () => void;
  // Is told each time they are drawn at another height.
  onResize: () => void;
};

// What can be done with an app, its hotkey among it, which is chosen in the place of
// the list.
export function HotkeyActions({ name, hotkey: { id, hotkey }, others, ...props }: Props) {
  const { onClose, onChosen, onResize } = props;
  const [now, setNow] = useState(hotkey);
  const [step, setStep] = useState<"list" | "choosing" | "chosen">("list");
  // Whether the user came back to the list from the hotkey, which is selected then.
  const [back, setBack] = useState(false);
  // The launcher can be hidden while Rust still answers. The answer is not for what
  // is open next.
  const here = useRef(true);

  const update = useCallback(async () => {
    const found = await hotkeyOfItem(id);
    if (found) setNow(found.hotkey);
  }, [id]);
  const { inUse, start, replace, remove } = useChoosing(id, update);

  useEffect(() => {
    here.current = true;
    return () => {
      here.current = false;
    };
  }, []);
  useLayoutEffect(onResize, [onResize, step, inUse]);

  async function choose() {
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
    const apart = others.length > 0;
    const last = {
      name: now === null ? "ホットキーを設定…" : "ホットキーを変更…",
      apart,
      run: () => void choose(),
    };
    return (
      <Actions
        actions={[...others, last]}
        first={back ? others.length : 0}
        onBack={onClose}
        onClose={onClose}
      />
    );
  }
  return (
    <ChooseHotkey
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
