import { type Ref, useEffect, useEffectEvent, useImperativeHandle, useRef, useState } from "react";

import { isComposing } from "../keys";
import type { Box } from "./Composer";
import { MarkPicker } from "./MarkPicker";
import { NameField } from "./NameField";

type MakeProps = {
  ref: Ref<Box>;
  // The mark it gets when the user chooses no other.
  mark: number;
  onMake: (name: string, mark: number, task: string) => void;
  // Nothing when there is no Bot to go back to.
  onCancel?: () => void;
};

// Where the user makes a Bot, in the place of a conversation.
export function Make({ ref, mark, onMake, onCancel }: MakeProps) {
  const [name, setName] = useState("");
  const [task, setTask] = useState("");
  const [chosen, setChosen] = useState<number | null>(null);
  const shown = chosen ?? mark;
  const field = useRef<HTMLFormElement>(null);
  const focus = () => field.current!.querySelector("input")!.focus();
  useImperativeHandle(ref, () => ({ focus }), []);
  useEffect(focus, []);

  const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
    if (event.key !== "Escape" || event.defaultPrevented || isComposing(event)) return;
    // A key held down may have closed something first.
    if (!event.repeat) onCancel?.();
  });
  useEffect(() => {
    const listener = (event: KeyboardEvent) => onKeyDown(event);
    document.addEventListener("keydown", listener);
    return () => document.removeEventListener("keydown", listener);
  }, []);

  const isNamed = name.trim() !== "";
  return (
    <form
      ref={field}
      className="make box"
      onSubmit={(event) => {
        event.preventDefault();
        if (isNamed) onMake(name, shown, task);
      }}
    >
      <div className="named">
        <MarkPicker mark={shown} onMark={setChosen} onLeave={focus} />
        <NameField
          placeholder="Bot の名前"
          value={name}
          onValue={setName}
          onKeyDown={(event) => {
            // The Return that ends a conversion would send the form too.
            if (event.key === "Enter" && isComposing(event.nativeEvent)) event.preventDefault();
          }}
        />
      </div>
      <label className="task grows" data-text={task}>
        <textarea
          placeholder="この Bot の役割、ルール、返答のスタイルなど"
          aria-label="この Bot の役割、ルール、返答のスタイルなど"
          value={task}
          onChange={({ target }) => setTask(target.value)}
        />
      </label>
      <button type="submit" className="do" disabled={!isNamed}>
        Bot を作成
      </button>
    </form>
  );
}
