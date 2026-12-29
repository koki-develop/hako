import { type ReactNode, type Ref, useEffect, useEffectEvent, useRef } from "react";

import { isComposing } from "../keys/keys";
import { ShortcutKey } from "../keys/ShortcutKey";
import { ENTER, ESCAPE } from "../keys/shortcuts";
import { useSeen } from "../page/useSeen";
import { Button } from "./parts";

import "./asking.css";

type AskingProps = {
  ref?: Ref<HTMLElement>;
  // VoiceOver reads it, unless it hides itself as one that adds nothing.
  picture?: ReactNode;
  // What it asks, or what went wrong.
  says: string;
  // Under it, in one line.
  more?: string;
  // What the button says that Enter presses.
  action: string;
  onAct: () => void;
  onLeave: () => void;
  // Whether there is nothing to agree to: the action only leaves.
  told?: boolean;
};

// All of a window that asks the user one thing and has nothing else in it. It can show by
// itself, so Enter agrees to nothing until the user had the time to see it.
export function Asking({ ref, picture, says, more, action, onAct, onLeave, told }: AskingProps) {
  const { see, isSeen } = useSeen(says);
  useEffect(() => {
    addEventListener("focus", see);
    return () => removeEventListener("focus", see);
  }, [see]);

  const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
    if (event.key !== "Escape" || isComposing(event)) return;
    event.preventDefault();
    if (!event.repeat) onLeave();
  });
  useEffect(() => {
    addEventListener("keydown", onKeyDown);
    return () => removeEventListener("keydown", onKeyDown);
  }, []);

  // It gets the keyboard each time it says something else, so that VoiceOver reads it, and no
  // button is pressed by a key meant for something else.
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus(), [says]);

  return (
    <main ref={ref}>
      <div className="title-bar" data-tauri-drag-region />
      {picture && <div className="picture">{picture}</div>}
      <div className="words">
        <h1 ref={heading} tabIndex={-1} data-quotes={says.startsWith("「") ? "" : undefined}>
          {says}
        </h1>
        {more && <p>{more}</p>}
      </div>
      <div className="buttons">
        {!told && (
          <Button onPress={onLeave}>
            キャンセル
            <ShortcutKey shortcut={ESCAPE} />
          </Button>
        )}
        <Button main onPress={() => isSeen() && onAct()}>
          {action}
          <ShortcutKey shortcut={ENTER} />
        </Button>
      </div>
    </main>
  );
}
