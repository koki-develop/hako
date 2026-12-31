import { type KeyboardEvent, useId, useRef, useState } from "react";

import { isComposing } from "../../shared/keys/keys";
import { fold } from "../../shared/motion/motion";
import { useComing } from "../../shared/motion/useComing";
import { RowButton } from "../../shared/ui/buttons";
import { SearchField } from "../../shared/ui/SearchField";
import type { Note } from "../backend";
import { Address } from "../conversation/Address";
import { Markdown } from "../conversation/Markdown";
import { siteOf } from "../conversation/work";
import { Chevron } from "../marks/marks";
import { day } from "./day";
import { folderOf, found } from "./finding";

// What a Bot noted down, to read. The Bot alone changes it, so that it knows of each change:
// the user asks it to.
export function Notes({ notes }: { notes: Note[] }) {
  const [typed, setTyped] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const [heading, list] = [useId(), useId()];
  const shown = found(notes, typed);

  // The next one closes the page.
  const clear = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || typed === "" || isComposing(event.nativeEvent)) return;
    event.preventDefault();
    setTyped("");
  };

  return (
    <section className="notes" aria-labelledby={heading}>
      <div className="top">
        <h2 id={heading}>メモ</h2>
        {notes.length > 0 && (
          <SearchField
            ref={search}
            label="メモを検索"
            value={typed}
            onChange={setTyped}
            onKeyDown={clear}
            list={list}
          />
        )}
      </div>
      {/* Safari takes a list without marks for none. */}
      {/* oxlint-disable-next-line jsx-a11y/no-redundant-roles */}
      <ul role="list" id={list}>
        {shown.map((note) => (
          <OneNote key={note.file} note={note} />
        ))}
      </ul>
      {/* Always there, as assistive technology tells of what comes into one that is. */}
      <div role="status">
        {shown.length === 0 && (
          <p>{notes.length === 0 ? "Bot が保存したメモはありません" : "見つかりません"}</p>
        )}
      </div>
    </section>
  );
}

function OneNote({ note }: { note: Note }) {
  const [isOpen, setIsOpen] = useState(false);
  const folds = useComing(fold);
  const { about, text, when, source, at } = note;
  const folder = folderOf(note);
  return (
    <li>
      <RowButton className="note" aria-expanded={isOpen} onClick={() => setIsOpen(!isOpen)}>
        <Chevron />
        <span>{about}</span> <time>{day(at)}</time>
      </RowButton>
      {isOpen && (
        <div ref={folds} className="answer">
          <Markdown text={text} lines />
          {(when || source || folder) && (
            <dl>
              {when && (
                <>
                  <dt>Bot が使う場面</dt>
                  <dd>{when}</dd>
                </>
              )}
              {source && (
                <>
                  <dt>出典</dt>
                  <dd>
                    <Address href={source}>{siteOf(source)}</Address>
                  </dd>
                </>
              )}
              {folder && (
                <>
                  <dt>フォルダ</dt>
                  <dd>{folder}</dd>
                </>
              )}
            </dl>
          )}
        </div>
      )}
    </li>
  );
}
