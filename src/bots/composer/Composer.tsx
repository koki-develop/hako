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

import { isComposing } from "../../shared/keys/keys";
import { fold, isMoving, isThere, whenStill } from "../../shared/motion/motion";
import { useComing } from "../../shared/motion/useComing";
import { keepKeyboard } from "../../shared/page/keepKeyboard";
import { PushButton } from "../../shared/ui/buttons";
import {
  type Choice,
  chooseFiles,
  type Command,
  type Part,
  type Returned,
  type Runs,
  type Waiting,
} from "../backend";
import { AddMark, SendMark, StopMark } from "../marks/marks";
import { named } from "../who";
import { Attachments } from "./Attachments";
import { ChoiceMenu } from "./ChoiceMenu";
import { edit, type Editor, type Point } from "./editor";
import { Held } from "./Held";
import { Offers } from "./Offers";
import { type Draft, isBlank, type Loading } from "./parts";
import { Queue } from "./Queue";
import { choicesOf } from "./runs";
import type { Slash } from "./slash";
import { useAttached } from "./useAttached";
import { useOffers } from "./useOffers";

export type Box = {
  // Gives it the keyboard.
  focus: () => void;
  // Puts these where they were dropped.
  attach?: (attached: Loading[], at: Point) => void;
};

// How long the second press of a double click takes at most, in milliseconds.
const TWICE = 500;

type ComposerProps = {
  ref: Ref<Box>;
  name: string;
  // What is right above it, and goes up as it gets higher.
  above: ReactNode;
  // What the empty box says in the place of whom it is to.
  hint: string | null;
  // What is written.
  draft: Draft;
  // What came back up to the number `took` is in it now.
  onDraft: (draft: Draft, took: number | null) => void;
  // What there is in the place of what was loading, by its key.
  found: Record<string, Part[]>;
  // Whether files are dragged over the conversation.
  isOver: boolean;
  // Load what the user pasted or chose.
  onFiles: (files: File[]) => Loading[];
  onUrls: (urls: string[]) => Loading[];
  // What goes back into the draft, in the order it came.
  returned: Returned[];
  queue: Waiting[];
  // Why hooks of the user held back what came back last.
  held: string[] | null;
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
  // The question that the user sees.
  question: string | null;
  // Whether what is sent now is meant for what the Bot asks.
  isMeant: () => boolean;
  onSend: (parts: Part[], answers: boolean) => void;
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
  above,
  hint,
  draft,
  onDraft,
  found,
  isOver,
  onFiles,
  onUrls,
  returned,
  queue,
  held,
  runs,
  offers,
  onFind,
  atWork,
  closed,
  asks,
  question,
  isMeant,
  onSend,
  onStop,
  onNow,
  onTakeOut,
  onChoose,
  onHeight,
  onAbove,
}: ComposerProps) {
  const folds = useComing(fold);
  const box = useRef<HTMLDivElement>(null);
  const place = useRef<HTMLDivElement>(null);
  const editor = useRef<Editor>(null);
  const took = useRef<number>(null);
  // When the button was pressed last, unless the user wrote something since.
  const pressed = useRef(-TWICE);
  // What had the keyboard last in here.
  const focused = useRef<Element>(null);
  const [selected, setSelected] = useState<string | null>(null);
  // Where each of what is attached is drawn, and the one that the arrow keys went to.
  const [places, setPlaces] = useState<HTMLElement[]>([]);
  const [reached, setReached] = useState<HTMLElement | null>(null);
  const label = `${named(name)}にメッセージ`;
  const empty = isBlank(draft);
  const stops = atWork && empty;
  const sends = !closed && !empty;
  // Whether it answers what a Bot asks is as it was when the user sent it.
  const send = (answers = isMeant()) => {
    const written = editor.current!.draft();
    const parts = closed || isBlank(written) ? null : ready(written, answers);
    if (parts === null) return;
    // First, so that Rust has it before the draft is gone.
    onSend(parts, answers);
    editor.current!.begin([]);
  };
  const { composing, onConverting, unlessConverting, ready, isWritten } = useAttached({
    editor,
    draft,
    places,
    found,
    question,
    onSend: send,
  });
  const attach = (attached: Loading[], at?: Point) =>
    unlessConverting(() => editor.current?.attach(attached, at));
  useImperativeHandle(ref, () => ({ focus: () => editor.current?.focus(), attach }));

  const { list, shown, picked, pick, select, onSlash, onKey, onWritten } = useOffers({
    editor,
    onFind,
    offers,
    onSend: () => send(),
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
  // The buttons, the queue and the menus see to it themselves, and what a hook says can be
  // selected.
  const onPress = (event: MouseEvent) => {
    const target = event.target as Element;
    if (place.current!.contains(target) || target.closest("button, li, dialog, .held, [role=menu]"))
      return;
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
  const onChange = useEffectEvent((now: Draft, places: HTMLElement[]) => {
    setPlaces(places);
    if (isWritten() && took.current === null) pressed.current = -TWICE;
    onWritten();
    const isOther = JSON.stringify(now) !== JSON.stringify(draft);
    if (isOther || took.current !== null) onDraft(now, took.current);
    took.current = null;
  });
  const onConversion = useEffectEvent((now: boolean) => onConverting(now));
  const onPaste = useEffectEvent((files: File[]) => onFiles(files));

  useEffect(() => {
    const made = edit(place.current!, {
      onDraft: onChange,
      onFiles: onPaste,
      onSelected: setReached,
      onSlash: onWord,
      onSlashKey: onWordKey,
      onComposing: onConversion,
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
  }, []);

  // They change while the user writes, too: a Bot can get another name at any time.
  useEffect(() => editor.current?.label(label), [label]);
  useEffect(() => editor.current?.hint(hint), [hint]);
  useLayoutEffect(() => editor.current?.fit(), [draft, places]);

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
      editor.current!.putAbove(parts);
    }
  }, [returned, composing]);
  const onSize = useEffectEvent(() => onHeight(box.current!.offsetHeight));
  useLayoutEffect(() => {
    onSize();
    const observer = new ResizeObserver(async ([{ target }]) => {
      // The conversation is laid out for each height, so not for those on the way.
      if (isMoving(target)) await whenStill(target);
      if (target.isConnected) onSize();
    });
    observer.observe(box.current!);
    return () => observer.disconnect();
  }, []);
  // As high as it will be with them, right as they come and go.
  useLayoutEffect(() => onSize(), [queue, held]);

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
    if (focused.current === null || isThere(focused.current)) return;
    if (selected !== null && !gone) return;
    focused.current = null;
    if (document.activeElement === document.body) onLeave();
  });

  const choosing = useRef(false);
  const choose = async () => {
    if (choosing.current) return;
    choosing.current = true;
    const urls = await chooseFiles().finally(() => (choosing.current = false));
    attach(onUrls(urls));
  };
  return (
    // For the pointer alone: what is written in it takes the keyboard by itself.
    // react-doctor-disable-next-line react-doctor/no-static-element-interactions
    <div
      className="composer"
      ref={box}
      onMouseDown={onPress}
      onFocus={({ target }) => (focused.current = target)}
    >
      {above}
      {queue.length > 0 && (
        <Queue
          ref={folds}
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
      <Held whys={held} />
      <div className="box" data-over={isOver}>
        {shown && (
          <Offers
            id={list}
            commands={shown.commands}
            selected={shown.selected}
            isNew={shown.slash.typed === ""}
            onSelect={select}
            // What is converted would be left in the middle.
            onPick={composing ? undefined : pick}
          />
        )}
        <div className="written" ref={place}>
          {draft.length === 0 && (
            <span className="placeholder" aria-hidden="true">
              {hint ?? label}
            </span>
          )}
          <Wants picked={picked} written={draft} />
        </div>
        <Attachments
          draft={draft}
          places={places}
          reached={reached}
          onGone={(id) => unlessConverting(() => editor.current?.forget(id))}
        />
        <Controls
          runs={closed ? null : runs}
          onAdd={() => void choose()}
          onChoose={onChoose}
          onLeave={onLeave}
        >
          <PushButton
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
          </PushButton>
        </Controls>
      </div>
    </div>
  );
}

type ControlsProps = {
  // None when nothing of it runs any more.
  runs: Runs | null;
  // Adds files to what is written.
  onAdd: () => void;
  onChoose: (choice: Choice) => void;
  onLeave: () => void;
  children: ReactNode;
};

function Controls({ runs, onAdd, onChoose, onLeave, children }: ControlsProps) {
  const { model = null, effort = null } = runs ? choicesOf(runs) : {};
  return (
    <div className="controls">
      {runs && (
        <PushButton
          className="add"
          aria-label="ファイルを追加"
          onMouseDown={keepKeyboard}
          onClick={onAdd}
        >
          <AddMark />
        </PushButton>
      )}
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
export function Wants({ picked, written }: { picked: Command | null; written: Draft }) {
  const command = picked && `/${picked.name} `;
  const [first] = written;
  if (!picked?.hint || written.length !== 1) return null;
  if (first.type !== "text" || first.value !== command) return null;
  return (
    <span className="wants" aria-hidden="true">
      <span>{command}</span>
      {picked.hint}
    </span>
  );
}
