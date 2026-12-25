import { type Ref, useEffect, useEffectEvent, useImperativeHandle, useRef } from "react";

import { isComposing } from "../keys";
import type { Box } from "./Composer";
import { keepKeyboard } from "./keyboard";
import { MarkPicker } from "./MarkPicker";
import { NameField } from "./NameField";

const TASK = "この Bot の役割、ルール、返答のスタイルなど";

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
  const focus = () => form.current!.querySelector("input")!.focus();
  useImperativeHandle(ref, () => ({ focus }), []);
  useEffect(() => {
    focus();
    // To write on after the name that is there.
    const field = form.current!.querySelector("input")!;
    field.setSelectionRange(field.value.length, field.value.length);
  }, []);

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
        if (acts) onAct();
      }}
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
      <label className="task grows" data-text={task}>
        <textarea
          placeholder={TASK}
          aria-label={TASK}
          value={task}
          onChange={({ target }) => onTask(target.value)}
        />
      </label>
      <button type="submit" className="do" disabled={!acts} onMouseDown={keepKeyboard}>
        {action}
      </button>
    </form>
  );
}
