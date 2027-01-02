import { type Ref, useEffect, useEffectEvent, useImperativeHandle, useRef, useState } from "react";

import { isComposing } from "../../shared/keys/keys";
import { keepKeyboard } from "../../shared/page/keepKeyboard";
import { PushButton } from "../../shared/ui/buttons";
import type { Box } from "../composer/Composer";
import { FieldCopy } from "../FieldCopy";
import { MarkPicker } from "./MarkPicker";
import { NameField } from "./NameField";

type BotFormProps = {
  ref: Ref<Box>;
  name: string;
  mark: number;
  // What the Bot is to do.
  task: string;
  onName: (name: string) => void;
  onMark: (mark: number) => void;
  onTask: (task: string) => void;
  // What the button says.
  action: string;
  // Whether there is something to do for it. There never is without a name.
  isReady: boolean;
  onAct: () => void;
  // Escape. Nothing when there is nowhere to go back to.
  onClose?: () => void;
};

// What the user gives a Bot, whether it is there already or not.
export function BotForm(props: BotFormProps) {
  const { ref, name, mark, task, onName, onMark, onTask, action, isReady, onAct, onClose } = props;
  const form = useRef<HTMLFormElement>(null);
  // Where the user wrote last, which is in the name at first.
  const field = useRef<HTMLElement>(null);
  // Who presses something further down stays there.
  const focus = () => field.current!.focus({ preventScroll: true });
  useImperativeHandle(ref, () => ({ focus }), []);
  useEffect(() => {
    const input = form.current!.querySelector("input")!;
    field.current = input;
    focus();
    // To write on after the name that is there.
    input.setSelectionRange(input.value.length, input.value.length);
  }, []);
  const [composing, setComposing] = useState(false);

  const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
    if (event.key !== "Escape" || event.defaultPrevented || isComposing(event)) return;
    // A key held down may have closed something first.
    if (!event.repeat) onClose?.();
  });
  useEffect(() => {
    const listener = (event: KeyboardEvent) => onKeyDown(event);
    document.addEventListener("keydown", listener);
    return () => document.removeEventListener("keydown", listener);
  }, []);

  const acts = isReady && name.trim() !== "";
  return (
    <form
      ref={form}
      className="bot-form box"
      onSubmit={(event) => {
        event.preventDefault();
        if (!acts) return;
        onAct();
        // The button can be dimmed now, and would keep the keyboard from everything.
        focus();
      }}
      onFocus={({ target }) => {
        if (target.matches("input, textarea")) field.current = target;
      }}
      onCompositionStart={() => setComposing(true)}
      onCompositionEnd={() => setComposing(false)}
    >
      <div className="named">
        <MarkPicker mark={mark} onMark={onMark} onLeave={focus} />
        <NameField
          placeholder="Bot の名前"
          value={name}
          onValue={onName}
          onKeyDown={(event) => {
            // The Return that ends a conversion would send the form too.
            if (event.key === "Enter" && isComposing(event.nativeEvent)) event.preventDefault();
          }}
        />
      </div>
      <label className="task grows">
        <textarea
          placeholder="この Bot の役割、ルール、返答のスタイルなど"
          aria-label="役割とルール"
          value={task}
          onChange={({ target }) => onTask(target.value)}
        />
        <FieldCopy text={task} />
      </label>
      <PushButton
        type="submit"
        className="do"
        disabled={!acts}
        // A conversion ends as the field loses the keyboard, and is part of it then.
        onMouseDown={composing ? undefined : keepKeyboard}
      >
        {action}
      </PushButton>
    </form>
  );
}
