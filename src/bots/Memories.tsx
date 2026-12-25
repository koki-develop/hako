import { useEffect, useId, useRef, useState } from "react";

import { Question } from "../Question";
import type { Memory } from "./backend";
import { day } from "./day";
import { keepKeyboard } from "./keyboard";
import { Markdown } from "./Markdown";
import { Chevron, CrossMark } from "./marks";

type MemoriesProps = {
  memories: Memory[];
  onForget: (file: string) => void;
};

// What a Bot remembers, to read and to delete. The Bot itself writes it.
export function Memories({ memories, onForget }: MemoriesProps) {
  const [asked, setAsked] = useState<string | null>(null);
  const deleted = memories.find(({ file }) => file === asked);
  const section = useRef<HTMLElement>(null);
  const heading = useId();

  // Where the one that is to go was, if the keyboard was in the list and not where the
  // user writes. It goes to the one that is there then, or to the one above.
  const place = useRef<number | null>(null);
  const ask = (at: number) => {
    place.current = section.current!.contains(document.activeElement) ? at : null;
    setAsked(memories[at].file);
  };
  useEffect(() => {
    // It can have it elsewhere by now.
    if (place.current === null || document.activeElement !== document.body) return;
    const rows = section.current!.querySelectorAll<HTMLElement>("button.memory");
    (rows[Math.min(place.current, rows.length - 1)] ?? section.current).focus();
    place.current = null;
  }, [memories]);

  return (
    <section ref={section} className="memories" aria-labelledby={heading} tabIndex={-1}>
      <h2 id={heading}>メモリー</h2>
      {memories.length === 0 ? (
        <p>メモリーはありません</p>
      ) : (
        // Safari takes a list without marks for none.
        // oxlint-disable-next-line jsx-a11y/no-redundant-roles
        <ul role="list">
          {memories.map((memory, at) => (
            <OneMemory key={memory.file} memory={memory} onDelete={() => ask(at)} />
          ))}
        </ul>
      )}
      {deleted && (
        <Question
          fact={`「${deleted.about}」を削除しますか？`}
          question="この操作は取り消せません。"
          action="削除"
          onAct={() => {
            setAsked(null);
            onForget(deleted.file);
          }}
          onCancel={() => setAsked(null)}
        />
      )}
    </section>
  );
}

function OneMemory({ memory, onDelete }: { memory: Memory; onDelete: () => void }) {
  const [isOpen, setIsOpen] = useState(false);
  return (
    <li>
      <div className="head">
        <button
          type="button"
          className="memory"
          aria-expanded={isOpen}
          onClick={() => setIsOpen(!isOpen)}
          onKeyDown={({ key, repeat }) => {
            if ((key === "Delete" || key === "Backspace") && !repeat) onDelete();
          }}
        >
          <Chevron />
          <span>{memory.about}</span> <time>{day(memory.at)}</time>
        </button>
        <button
          type="button"
          className="forget"
          aria-label={`「${memory.about}」を削除`}
          onMouseDown={keepKeyboard}
          onClick={onDelete}
        >
          <CrossMark />
        </button>
      </div>
      {isOpen && (
        <div className="answer">
          <Markdown text={memory.text} lines />
        </div>
      )}
    </li>
  );
}
