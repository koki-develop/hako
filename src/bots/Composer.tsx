import {
  type MouseEvent,
  type ReactNode,
  type Ref,
  useCallback,
  useEffect,
  useEffectEvent,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { isComposing } from "../keys";
import { named } from "./asks";
import type { Choice, Command, Returned, Runs, Waiting } from "./backend";
import { ChoiceMenu } from "./ChoiceMenu";
import { edit, type Editor } from "./editor";
import { keepKeyboard } from "./keyboard";
import { SendMark, StopMark } from "./marks";
import { Offers } from "./Offers";
import { wordsOf } from "./parts";
import { Queue } from "./Queue";
import { choicesOf } from "./runs";
import type { Slash } from "./slash";
import { useOffers } from "./useOffers";

// Gives it the keyboard.
export type Box = { focus: () => void };

// How long the second press of a double click takes at most, in milliseconds.
const TWICE = 500;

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
  // Another one each time that there is something else to find.
  offers: number;
  // Finds the commands and skills for what is typed after a slash.
  onFind: (typed: string, first: boolean) => Promise<Command[]>;
  atWork: boolean;
  // Whether nobody is there to read it.
  closed: boolean;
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
  offers,
  onFind,
  atWork,
  closed,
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
  // When the button was pressed last, unless the user wrote something since.
  const pressed = useRef(-TWICE);
  // What had the keyboard last in here.
  const held = useRef<Element>(null);
  const [composing, setComposing] = useState(false);
  const [selected, setSelected] = useState<string | null>(null);
  const label = `${named(name)}にメッセージ`;
  useImperativeHandle(ref, () => ({ focus: () => editor.current?.focus() }), []);

  const empty = draft.trim() === "";
  const stops = atWork && empty;
  const sends = !closed && !empty;
  const send = () => {
    const written = editor.current!.text();
    if (closed || written.trim() === "") return;
    // First, so that Rust has it before the draft is gone.
    onSend(written);
    editor.current!.begin("");
  };
  const { list, shown, picked, pick, select, onSlash, onKey, onWritten } = useOffers({
    editor,
    onFind,
    offers,
    onSend: send,
  });
  // What the button does can have changed by the second press.
  const again = () => performance.now() - pressed.current < TWICE;
  const onClick = ({ detail }: MouseEvent) => {
    if (detail > 1 || again()) return;
    if (stops) onStop();
    else send();
    pressed.current = performance.now();
    // The button can be dimmed now, and would keep the keyboard from everything.
    editor.current!.focus();
  };
  // The buttons, the queue and the menus see to it themselves.
  const onPress = (event: MouseEvent) => {
    const target = event.target as Element;
    if (place.current!.contains(target) || target.closest("button, li, [role=menu]")) return;
    event.preventDefault();
    editor.current!.focus();
  };
  const onEnter = useEffectEvent(() => {
    if (!again()) send();
  });
  const onWord = useEffectEvent((now: Slash | null) => onSlash(now));
  const onWordKey = useEffectEvent((event: KeyboardEvent, now: Slash) => onKey(event, now));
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
  // From anywhere in the window, unless Escape was for something there.
  const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    if (!event.repeat && !isComposing(event) && onEscape()) event.preventDefault();
  });
  const onText = useEffectEvent((now: string) => {
    if (took.current === null) pressed.current = -TWICE;
    onWritten();
    if (now !== draft || took.current !== null) onDraft(now, took.current);
    took.current = null;
  });

  useEffect(() => {
    const made = edit(place.current!, {
      label,
      onText,
      onSlash: onWord,
      onSlashKey: onWordKey,
      onComposing: setComposing,
      onSend: onEnter,
      onNow: onReadNow,
      onEscape,
      onUp,
      onAbove: onArrowUp,
    });
    editor.current = made;
    made.begin(draft);
    // Not while the user gives a Bot another name, or has a menu or a question open.
    const elsewhere = "input, [role=menu], [role=alertdialog]";
    if (!document.activeElement?.closest(elsewhere)) made.focus();
    return () => {
      made.destroy();
      editor.current = null;
    };
    // The draft is what it begins with, and comes from it after that.
    // oxlint-disable-next-line react/exhaustive-deps
  }, [label]);

  useEffect(() => editor.current?.hint(hint), [hint, label]);

  useEffect(() => {
    const listener = (event: KeyboardEvent) => onKeyDown(event);
    document.addEventListener("keydown", listener);
    return () => document.removeEventListener("keydown", listener);
  }, []);

  // Not in the middle of a conversion, which it would break off.
  useEffect(() => {
    if (composing) return;
    for (const { number, parts } of returned) {
      took.current = number;
      editor.current!.putAbove(wordsOf(parts));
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
  }, [gone]);
  // What has the keyboard can go away at any time. Another one of the queue gets it then,
  // or else the box.
  useEffect(() => {
    if (held.current?.isConnected !== false || (selected !== null && !gone)) return;
    held.current = null;
    if (document.activeElement === document.body) onLeave();
  });

  return (
    // For the pointer alone: what is written in it takes the keyboard by itself.
    // react-doctor-disable-next-line react-doctor/no-static-element-interactions
    <div
      className="composer"
      ref={box}
      onMouseDown={onPress}
      onFocus={({ target }) => (held.current = target)}
    >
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
        {shown && (
          <Offers
            id={list}
            commands={shown.commands}
            selected={shown.selected}
            onSelect={select}
            // What is converted would be left in the middle.
            onPick={composing ? undefined : pick}
          />
        )}
        <div className="written" ref={place}>
          {draft === "" && (
            <span className="placeholder" aria-hidden="true">
              {hint ?? label}
            </span>
          )}
          <Wants picked={picked} written={draft} />
        </div>
        <Controls runs={closed ? null : runs} onChoose={onChoose} onLeave={onLeave}>
          <button
            type="button"
            className="send"
            data-quiet={stops && asks}
            aria-label={stops ? "停止" : "送信"}
            disabled={!stops && !sends}
            // A conversion ends as the box loses the keyboard, and is sent as it is then.
            onMouseDown={composing ? undefined : keepKeyboard}
            onKeyDown={(event) => event.repeat && event.preventDefault()}
            onClick={onClick}
          >
            {stops ? <StopMark /> : <SendMark />}
          </button>
        </Controls>
      </div>
    </div>
  );
}

type ControlsProps = {
  // None when nothing of it runs any more.
  runs: Runs | null;
  onChoose: (choice: Choice) => void;
  onLeave: () => void;
  children: ReactNode;
};

function Controls({ runs, onChoose, onLeave, children }: ControlsProps) {
  const { model = null, effort = null } = runs ? choicesOf(runs) : {};
  return (
    <div className="controls">
      {model && <ChoiceMenu label="モデル" choices={model} onChoose={onChoose} onLeave={onLeave} />}
      {effort && (
        <ChoiceMenu label="effort" choices={effort} onChoose={onChoose} onLeave={onLeave} />
      )}
      {children}
    </div>
  );
}

// What to write after the command that was picked, until something is. Only what the text
// starts with takes something.
function Wants({ picked, written }: { picked: Command | null; written: string }) {
  if (!picked?.hint || written !== `/${picked.name} `) return null;
  return (
    <span className="wants" aria-hidden="true">
      <span>{written}</span>
      {picked.hint}
    </span>
  );
}
