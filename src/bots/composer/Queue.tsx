import {
  type FocusEvent,
  type KeyboardEvent,
  type RefCallback,
  useEffect,
  useLayoutEffect,
  useRef,
} from "react";

import { selectionStep } from "../../shared/keys/keys";
import { fold } from "../../shared/motion/motion";
import { useComing } from "../../shared/motion/useComing";
import { keepKeyboard } from "../../shared/page/keepKeyboard";
import { PushButton } from "../../shared/ui/buttons";
import type { Waiting } from "../backend";
import { Said } from "../conversation/Said";
import { BackMark, CrossMark } from "../marks/marks";
import { wordsOf } from "./parts";

type QueueProps = {
  ref?: RefCallback<HTMLElement>;
  queue: Waiting[];
  // The ID of the one that has the keyboard.
  selected: string | null;
  onSelect: (id: string | null) => void;
  // Gives the keyboard back to the box to write in.
  onLeave: () => void;
  onNow: () => void;
  onBack: (id: string) => void;
  onDrop: (id: string) => void;
};

// What the user said and the Bot did not read yet, on top of the box to write in.
export function Queue({
  ref,
  queue,
  selected,
  onSelect,
  onLeave,
  onNow,
  onBack,
  onDrop,
}: QueueProps) {
  const list = useRef<HTMLUListElement>(null);
  const rows = useComing(fold);
  // Where the selected one was, as it can be read or taken out at any time.
  const place = useRef(0);

  useEffect(() => {
    if (selected === null) return;
    const at = queue.findIndex(({ id }) => id === selected);
    if (at < 0) {
      onSelect(queue[Math.min(place.current, queue.length - 1)].id);
      return;
    }
    place.current = at;
    // Not one that goes out of sight, which is in between for a moment.
    list.current!.querySelectorAll<HTMLElement>(":scope > li:not([data-gone])")[at].focus();
  }, [queue, selected, onSelect]);

  // The one that was said last is in sight.
  const last = queue[queue.length - 1].id;
  useLayoutEffect(() => {
    list.current!.scrollTop = list.current!.scrollHeight;
  }, [last]);

  const onKeyDown = (event: KeyboardEvent, at: number) => {
    // One of the buttons, which VoiceOver can go to, has it.
    if (event.target !== event.currentTarget && ["Enter", " "].includes(event.key)) return;
    const step = selectionStep(event);
    const { id } = queue[at];
    if (step !== 0) {
      const to = queue[at + step];
      if (to) onSelect(to.id);
    } else if (event.key === "Tab" || event.key === "Escape") {
      onLeave();
    } else if (event.key === "Enter" && event.metaKey) {
      if (!event.repeat) onNow();
    } else if (event.key === "Enter") {
      if (!event.repeat) onBack(id);
    } else if (event.key === "Backspace" || event.key === "Delete") {
      if (event.repeat) return;
      // It is there until Claude Code gave it back, and the next press is for another one.
      const next = queue[at + 1] ?? queue[at - 1];
      if (next) onSelect(next.id);
      onDrop(id);
    } else {
      return;
    }
    event.preventDefault();
  };
  const onBlur = ({ relatedTarget }: FocusEvent) => {
    if (!list.current!.contains(relatedTarget)) onSelect(null);
  };

  return (
    <section ref={ref} className="queue" aria-label="送信待ち">
      <div className="queue-head">
        <span>送信待ち</span>
        <PushButton onMouseDown={keepKeyboard} onClick={onNow}>
          今すぐ送信
        </PushButton>
      </div>
      <ul ref={list} role="list" data-long={queue.length > 5} onBlur={onBlur}>
        {/* The next one is under the pointer by the second click of a double click. */}
        {queue.map(({ id, parts }, at) => (
          // Has the keyboard as a whole, with a key for each of its buttons.
          // react-doctor-disable-next-line react-doctor/no-noninteractive-element-interactions
          <li
            key={id}
            ref={rows}
            tabIndex={-1}
            aria-label={wordsOf(parts)}
            onMouseDown={keepKeyboard}
            onFocus={({ target, currentTarget }) => target === currentTarget && onSelect(id)}
            onKeyDown={(event) => onKeyDown(event, at)}
          >
            <span>
              <Said parts={parts} />
            </span>
            <PushButton
              tabIndex={-1}
              aria-label="入力欄に戻す"
              onClick={({ detail }) => detail < 2 && onBack(id)}
            >
              <BackMark />
              <span className="tip" aria-hidden="true">
                入力欄に戻す
              </span>
            </PushButton>
            <PushButton
              tabIndex={-1}
              aria-label="送信を取り消す"
              onClick={({ detail }) => detail < 2 && onDrop(id)}
            >
              <CrossMark />
            </PushButton>
          </li>
        ))}
      </ul>
    </section>
  );
}
