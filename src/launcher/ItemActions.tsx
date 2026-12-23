import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

import type { How } from "../backend";
import { useChoosing } from "../useChoosing";
import { type Action, Actions } from "./Actions";
import { actOnItem, hotkeyOfItem, type ItemAction, type ItemHotkey } from "./backend";
import { ChooseHotkey } from "./ChooseHotkey";
import type { OpenActions } from "./useItemActions";

const ACTIONS: Record<ItemAction, Pick<Action, "name" | "danger">> = {
  quit: { name: "終了" },
  forceQuit: { name: "強制終了", danger: true },
};

type Props = {
  open: OpenActions;
  onClose: () => void;
  // Has the keyboard go back to the search while the hotkey chosen is shown.
  onChosen: () => void;
  // Is told each time they are drawn at another height.
  onResize: () => void;
};

// What can be done with an item of the launcher. Rust hides the launcher as it does
// one, which closes the list. The hotkey alone is chosen here.
export function ItemActions({ open: { hit, actions, hotkey }, ...props }: Props) {
  const { onClose } = props;
  const listed = actions.map((action) => ({
    ...ACTIONS[action],
    run: () => void actOnItem(hit.id, action),
  }));
  if (hotkey) return <WithHotkey name={hit.name} hotkey={hotkey} listed={listed} {...props} />;
  return <Actions actions={listed} onBack={onClose} onClose={onClose} />;
}

type WithHotkeyProps = Omit<Props, "open"> & {
  name: string;
  hotkey: ItemHotkey;
  listed: Action[];
};

function WithHotkey({ name, hotkey: { id, hotkey }, listed, ...props }: WithHotkeyProps) {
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
    const apart = listed.length > 0;
    const last = {
      name: now === null ? "ホットキーを設定…" : "ホットキーを変更…",
      apart,
      run: () => void choose(),
    };
    return (
      <Actions
        actions={[...listed, last]}
        first={back ? listed.length : 0}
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
