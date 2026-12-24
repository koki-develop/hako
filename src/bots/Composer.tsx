import {
  type MouseEvent,
  type Ref,
  useCallback,
  useEffect,
  useEffectEvent,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { named } from "./asks";
import type { Choice, Returned, Runs, Waiting } from "./backend";
import { ChoiceMenu } from "./ChoiceMenu";
import { edit, type Editor } from "./editor";
import { keepKeyboard } from "./keyboard";
import { SendMark, StopMark } from "./marks";
import { Queue } from "./Queue";
import { choicesOf } from "./runs";

// Gives it the keyboard.
export type Box = { focus: () => void };

type ComposerProps = {
  ref: Ref<Box>;
  name: string;
  // What the empty box says in the place of whom it is to.
  hint: string | null;
  // What is written.
  draft: string;
  // What came back up to the number `took` is in it now.
  onDraft: (text: string, took: number | null) => void;
  // What goes back into the draft, in the order it came.
  returned: Returned[];
  queue: Waiting[];
  runs: Runs;
  atWork: boolean;
  // Whether there is something to answer above it, which has a button of its own.
  asks: boolean;
  onSend: (text: string) => void;
  onStop: () => void;
  onNow: () => void;
  onTakeOut: (id: string, back: boolean) => void;
  onChoose: (choice: Choice) => void;
  onHeight: (height: number) => void;
  // The up arrow in the empty box.
  onAbove: () => void;
};

// The box to write to a Bot in, one for each, with what the Bot did not read yet.
export function Composer({
  ref,
  name,
  hint,
  draft,
  onDraft,
  returned,
  queue,
  runs,
  atWork,
  asks,
  onSend,
  onStop,
  onNow,
  onTakeOut,
  onChoose,
  onHeight,
  onAbove,
}: ComposerProps) {
  const box = useRef<HTMLDivElement>(null);
  const place = useRef<HTMLDivElement>(null);
  const editor = useRef<Editor>(null);
  const took = useRef<number>(null);
  const [composing, setComposing] = useState(false);
  const [selected, setSelected] = useState<string | null>(null);
  const label = `${named(name)}にメッセージ`;
  useImperativeHandle(ref, () => ({ focus: () => editor.current?.focus() }), []);

  const empty = draft.trim() === "";
  const stops = atWork && empty;
  const send = () => {
    const written = editor.current!.text();
    if (written.trim() === "") return;
    // First, so that Rust has it before the draft is gone.
    onSend(written);
    editor.current!.begin("");
  };
  const onClick = ({ detail }: MouseEvent) => {
    // The button is for something else by the second click of a double click.
    if (detail > 1) return;
    if (stops) onStop();
    else send();
  };
  const onEnter = useEffectEvent(send);
  const onReadNow = useEffectEvent(() => {
    if (empty && queue.length > 0) onNow();
  });
  const onEscape = useEffectEvent(() => {
    if (atWork) onStop();
    return atWork;
  });
  const onUp = useEffectEvent(() => {
    const last = queue[queue.length - 1];
    if (last) setSelected(last.id);
    return last !== undefined;
  });
  const onArrowUp = useEffectEvent(() => onAbove());
  const onText = useEffectEvent((now: string) => {
    if (now !== draft || took.current !== null) onDraft(now, took.current);
    took.current = null;
  });

  useEffect(() => {
    const made = edit(place.current!, {
      label,
      onText,
      onComposing: setComposing,
      onSend: onEnter,
      onNow: onReadNow,
      onEscape,
      onUp,
      onAbove: onArrowUp,
    });
    editor.current = made;
    made.begin(draft);
    made.focus();
    return () => {
      made.destroy();
      editor.current = null;
    };
    // The draft is what it begins with, and comes from it after that.
    // oxlint-disable-next-line react/exhaustive-deps
  }, [label]);

  useEffect(() => editor.current?.hint(hint), [hint, label]);
  // Not in the middle of a conversion, which it would break off.
  useEffect(() => {
    if (composing) return;
    for (const { number, text } of returned) {
      took.current = number;
      editor.current!.putAbove(text);
    }
  }, [returned, composing]);

  const onSize = useEffectEvent(() => onHeight(box.current!.offsetHeight));
  useLayoutEffect(() => {
    onSize();
    const observer = new ResizeObserver(() => onSize());
    observer.observe(box.current!);
    return () => observer.disconnect();
  }, []);

  const onLeave = useCallback(() => editor.current!.focus(), []);
  // The one that had the keyboard was the last.
  const gone = selected !== null && queue.length === 0;
  useEffect(() => {
    if (!gone) return;
    // Goes with the keyboard, which only an effect can move.
    // react-doctor-disable-next-line react-doctor/no-adjust-state-on-prop-change
    setSelected(null);
    onLeave();
  }, [gone, onLeave]);

  const { model, effort } = choicesOf(runs);
  return (
    <div className="composer" ref={box}>
      {queue.length > 0 && (
        <Queue
          queue={queue}
          selected={selected}
          onSelect={setSelected}
          onLeave={onLeave}
          onNow={onNow}
          onBack={(id) => {
            onTakeOut(id, true);
            onLeave();
          }}
          onDrop={(id) => onTakeOut(id, false)}
        />
      )}
      <div className="box">
        <div className="written" ref={place}>
          {draft === "" && (
            <span className="placeholder" aria-hidden="true">
              {hint ?? label}
            </span>
          )}
        </div>
        <div className="controls">
          {model && <ChoiceMenu label="モデル" choices={model} onChoose={onChoose} />}
          {effort && <ChoiceMenu label="effort" choices={effort} onChoose={onChoose} />}
          <button
            type="button"
            className="send"
            data-quiet={stops && asks}
            aria-label={stops ? "停止" : "送信"}
            disabled={empty && !stops}
            onMouseDown={keepKeyboard}
            onClick={onClick}
          >
            {stops ? <StopMark /> : <SendMark />}
          </button>
        </div>
      </div>
    </div>
  );
}
