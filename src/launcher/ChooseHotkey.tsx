import { type RefCallback, useEffect, useId, useLayoutEffect, useRef } from "react";

import { hotkeyOf, usedByInWords } from "../shared/keys/actions";
import { inWords } from "../shared/keys/hotkey";
import { HotkeyText } from "../shared/keys/HotkeyText";
import { ShortcutKey } from "../shared/keys/ShortcutKey";
import { ENTER } from "../shared/keys/shortcuts";
import { UsedBy } from "../shared/keys/UsedBy";
import { fold, takesPlace } from "../shared/motion/motion";
import { useComing } from "../shared/motion/useComing";
import type { Action, AppId, InUse } from "../shared/page/backend";
import { usePressElsewhere } from "../shared/page/usePressElsewhere";
import { CrossButton } from "../shared/ui/CrossButton";
import { isModifier, isPressed, OPEN_ACTIONS } from "./keys";
import { useAnnounce } from "./useAnnounce";

import "./hotkey.css";

// How long the hotkey that was chosen is shown, for the user to see that it was.
const CHOSEN_MS = 1000;

type Props = {
  // What the hotkey is of, and what the item is called.
  of: Action | AppId;
  name: string;
  // What its hotkey reads as, if it has one.
  hotkey: string | null;
  // Whether that is what was chosen just now. Until then the next keys become it.
  chosen: boolean;
  // The last keys pressed, when something else has them.
  inUse: InUse | null;
  onReplace: () => void;
  onRemove: () => void;
  onClose: () => void;
};

// Takes the place of the actions of an item while its hotkey is chosen. Rust hears
// the keys meanwhile, the ones that end it too. Then it shows the hotkey for a
// moment, or less when the user goes on: the input has the keyboard again by then,
// or an input method would miss the first letter.
export function ChooseHotkey(props: Props) {
  const { of, name, hotkey, chosen, inUse, onReplace, onRemove, onClose } = props;
  const ref = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const saysId = useId();
  const folds = useComing(fold);
  const [title, rest] = hotkeyOf(of, name);
  const now = hotkey ? inWords(hotkey) : "なし";
  usePressElsewhere(ref, onClose);
  // The name comes first, as VoiceOver may cut the start.
  useAnnounce(chosen ? `${title}${rest} ${now}` : inUse ? usedByInWords(inUse) : undefined);

  // Without a scroll, as for the input of the actions (Actions.tsx).
  useLayoutEffect(() => {
    ref.current!.focus({ preventScroll: true });
    return takesPlace(ref.current!);
  }, []);

  useEffect(() => {
    if (!chosen) return;
    // Before the input hears of the key, which does there what it always does, but for
    // those that only close this.
    function closeOnKey(event: KeyboardEvent) {
      if (isModifier(event)) return;
      if (["Escape", "Enter"].includes(event.key) || isPressed(event, OPEN_ACTIONS)) {
        event.preventDefault();
        event.stopPropagation();
      }
      onClose();
    }

    const timer = setTimeout(onClose, CHOSEN_MS);
    document.addEventListener("keydown", closeOnKey, { capture: true });
    return () => {
      clearTimeout(timer);
      document.removeEventListener("keydown", closeOnKey, { capture: true });
    };
  }, [chosen, onClose]);

  return (
    // Nothing in it takes the keyboard, and the launcher around it stays as it is.
    // react-doctor-disable-next-line react-doctor/prefer-html-dialog
    <div
      ref={ref}
      className="actions hotkey-choice"
      role="dialog"
      aria-labelledby={titleId}
      aria-describedby={saysId}
      tabIndex={-1}
      onMouseDown={chosen ? onClose : undefined}
    >
      <p className="hotkey-title">
        <span id={titleId} className="hotkey-of">
          <span className="hotkey-what">{title}</span>
          <span>{rest}</span>
        </span>
        {!chosen && hotkey && (
          <span className="hotkey-now">
            <HotkeyText hotkey={hotkey} />
          </span>
        )}
      </p>
      <div className={chosen ? "hotkey-chosen" : "hotkey-wait"}>
        <span id={saysId}>
          <HotkeyText hotkey={hotkey} choosing={!chosen} />
        </span>
        {chosen && hotkey && (
          <svg viewBox="0 0 16 16" aria-hidden="true">
            <path d="M3.200 8.500l3.200 3.200 6.400-7.200" />
          </svg>
        )}
        {!chosen && hotkey && (
          <CrossButton tabIndex={-1} aria-label="ホットキーを解除" onClick={onRemove} />
        )}
      </div>
      {!chosen && inUse && <Used ref={folds} inUse={inUse} onReplace={onReplace} />}
    </div>
  );
}

type UsedProps = { ref?: RefCallback<HTMLElement>; inUse: InUse; onReplace: () => void };

function Used({ ref, inUse, onReplace }: UsedProps) {
  return (
    <div ref={ref}>
      <p className="hotkey-used">
        <UsedBy inUse={inUse} />
      </p>
      {inUse.replaceable && (
        <button type="button" className="action hotkey-take" tabIndex={-1} onClick={onReplace}>
          <span className="action-name">置き換える</span>
          <ShortcutKey shortcut={ENTER} />
        </button>
      )}
    </div>
  );
}
