import { invoke } from "@tauri-apps/api/core";
import { type KeyboardEvent, useCallback, useEffect, useRef, useState } from "react";

import { type Action, Actions } from "../Actions";
import {
  type Clip,
  type Clips,
  deleteAllClips,
  deleteClip,
  hideLauncher,
  onClipsChanged,
  onLauncherShown,
  readClip,
  searchClips,
  type WholeClip,
} from "../backend";
import { isComposing, isPressed, OPEN_ACTIONS, selectionStep, type Shortcut } from "../keys";
import { Listbox } from "../Listbox";
import { useKeepFocus } from "../useKeepFocus";
import { usePointAt } from "../usePointAt";
import { usePointerMoved } from "../usePointerMoved";
import { useScrolled } from "../useScrolled";
import { answered, clipsOf, fresh, type Listed, selectedClip } from "./clips";
import { copiedAt } from "./time";
import { Whole } from "./Whole";

import "./style.css";

const LIST_ID = "clips";
const DELETE: Shortcut = { key: "x", name: "⌘X" };
// How much of the text in sight stays there when it is scrolled by a page.
const PAGE = 0.9;

// The whole of a clip, once it is read.
export type Read = { id: number; clip: WholeClip | null };

// What the page has of the history before it turns to it: the list, and the whole
// of the latest.
export type First = { clips: Clips; read: Read | undefined };

// The actions that are open: what can be done with a clip, which stays the one
// that was selected as they opened, or whether to delete everything, however much
// that was then.
type Open = { of: "clip"; clip: Clip } | { of: "all"; clip: Clip; total: number };

// The clipboard history: what was copied on the left, the whole of the selected
// one on the right. Nothing of it stays in the page once the page turns away, as
// this is then taken out of it. The input is a combobox, as the launcher's is.
export function Clipboard({ first, visible }: { first: First; visible: boolean }) {
  const [query, setQuery] = useState("");
  const [listed, setListed] = useState<Listed>(() => fresh("", first.clips));
  const [read, setRead] = useState(first.read);
  const [open, setOpen] = useState<Open>();
  const inputRef = useRef<HTMLInputElement>(null);
  const wholeRef = useRef<HTMLDivElement>(null);
  const { listRef, see } = useScrolled(listed, setListed);
  const { pointerMoved, settle } = usePointerMoved();
  // The query the latest search asked about, read when the history changes.
  const queryRef = useRef("");
  // Counts the searches, so that an answer to an older one is dropped.
  const searchCount = useRef(0);
  // Whether something is being deleted, until the list is without it.
  const deleting = useRef(false);

  const search = useCallback(
    async (text: string) => {
      queryRef.current = text;
      const asked = ++searchCount.current;
      const answer = await searchClips(text);
      if (asked !== searchCount.current) return;
      see();
      setListed((current) => answered(current, text, answer));
    },
    [see],
  );

  useEffect(() => {
    const stopShown = onLauncherShown(() => inputRef.current?.focus());
    const stopChanged = onClipsChanged(() => void search(queryRef.current));

    // The history can have been read between the first answer and now.
    let stopped = false;
    const listening = Promise.all([stopShown, stopChanged]);
    void listening.then(() => {
      if (!stopped && first.clips.state === "reading") void search(queryRef.current);
    });

    return () => {
      stopped = true;
      void listening.then((stops) => stops.forEach((stop) => stop()));
    };
  }, [first, search]);

  useKeepFocus(inputRef, true);

  // TRIAL
  const since = useRef(0);
  const say = useRef((what: string) => {
    const from = since.current;
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        const ms = (performance.now() - from).toFixed(1);
        void invoke("record_page_error", { message: `TRIAL ${what}: ${ms} ms` });
      }),
    );
  });
  useEffect(() => say.current(`listed after a key, text of ${listed.query.length}`), [listed]);
  useEffect(() => say.current(`read after a key, ${read?.clip?.text.length}`), [read]);
  useEffect(() => {
    const stamp = () => (since.current = performance.now());
    document.addEventListener("keydown", stamp, true);
    return () => document.removeEventListener("keydown", stamp, true);
  }, []);

  // Reads the whole of the selected clip, with what the text finds in it marked.
  const selected = selectedClip(listed);
  const selectedId = selected?.id;
  const found = listed.query;
  const readFirst = useRef(first.read?.id);
  useEffect(() => {
    if (selectedId === undefined) return;
    // The page came with it.
    if (readFirst.current === selectedId && found === "") return;
    readFirst.current = undefined;
    let left = false;
    void readClip(selectedId, found).then((clip) => {
      if (!left) setRead({ id: selectedId, clip });
    });
    return () => {
      left = true;
    };
  }, [selectedId, found]);
  // The one read before is not shown for the one selected now.
  const whole = read !== undefined && read.id === selectedId ? read.clip : null;

  const close = useCallback(() => {
    setOpen(undefined);
    inputRef.current?.focus();
  }, []);

  // Deletes with `ask`, and lists what is left, which the text typed meanwhile
  // finds. One thing at a time: the row is there until then, and a key pressed
  // again would delete the one after it.
  async function remove(ask: () => Promise<void>) {
    if (deleting.current) return;
    deleting.current = true;
    close();
    try {
      await ask();
      await search(queryRef.current);
    } catch {
      // Rust records why. What could not be deleted is still listed.
    } finally {
      deleting.current = false;
    }
  }

  function removeClip({ id }: Clip) {
    void remove(() => deleteClip(id));
  }

  // The text that was typed finds nothing more, so it goes too.
  function removeAll() {
    const text = queryRef.current;
    void remove(async () => {
      await deleteAllClips();
      if (queryRef.current !== text) return;
      queryRef.current = "";
      setQuery("");
    });
  }

  function actionsOf(open: Open): Action[] {
    if (open.of === "all") {
      return [
        { name: "すべて削除", danger: true, run: removeAll },
        { name: "キャンセル", run: () => setOpen({ of: "clip", clip: open.clip }) },
      ];
    }
    const { clip } = open;
    return [
      { name: "削除", shortcut: DELETE, danger: true, run: () => removeClip(clip) },
      {
        name: "すべて削除…",
        danger: true,
        run: () => setOpen({ of: "all", clip, total: totalOf(listed.answer) }),
      },
    ];
  }

  function toggleActions() {
    if (open) close();
    else if (selected) setOpen({ of: "clip", clip: selected });
  }

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    settle();
    if (isComposing(event)) return;

    if (event.key === "Escape") {
      event.preventDefault();
      void hideLauncher();
      return;
    }

    if (event.key === "PageDown" || event.key === "PageUp") {
      event.preventDefault();
      const page = (wholeRef.current?.clientHeight ?? 0) * PAGE;
      wholeRef.current?.scrollBy(0, event.key === "PageDown" ? page : -page);
      return;
    }

    if (isPressed(event, OPEN_ACTIONS)) {
      event.preventDefault();
      if (!event.repeat) toggleActions();
      return;
    }

    // With text selected in the input, it is cut as anywhere else.
    const { selectionStart, selectionEnd } = event.currentTarget;
    if (isPressed(event, DELETE) && selectionStart === selectionEnd) {
      event.preventDefault();
      if (!event.repeat && selected) removeClip(selected);
      return;
    }

    const step = selectionStep(event);
    if (step === 0) return;
    event.preventDefault();
    see(step);
  }

  const clips = clipsOf(listed.answer);
  const pointedAt = visible && selected ? rowId(selected) : undefined;
  usePointAt(inputRef, pointedAt);
  const nothing = nothingToShow(listed.answer);

  return (
    <div className="launcher clipboard" data-pointer={pointerMoved ? "" : undefined}>
      <input
        ref={inputRef}
        className="search"
        type="text"
        role="combobox"
        aria-label="クリップボード履歴"
        aria-autocomplete="list"
        aria-expanded={visible && clips.length > 0}
        aria-controls={clips.length > 0 ? LIST_ID : undefined}
        placeholder="クリップボード履歴"
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
          void search(event.target.value);
        }}
        onKeyDown={handleKeyDown}
        // The history is searched by typing into this input.
        // react-doctor-disable-next-line react-doctor/no-autofocus
        autoFocus
        spellCheck={false}
        autoCorrect="off"
        autoComplete="off"
        autoCapitalize="off"
      />
      <div className="clipboard-body" aria-hidden={!visible}>
        <p className="nothing" role="status">
          {nothing}
        </p>
        {selected && (
          <>
            <Listbox
              id={LIST_ID}
              label="履歴"
              visible={visible}
              view={listed.view}
              listRef={listRef}
              onScroll={() => see()}
              row={(index) => ({
                id: rowId(clips[index]),
                onClick: () => see(index - listed.view.selected),
                content: <span className="hit-name">{clips[index].line}</span>,
              })}
            />
            <div className="selected">
              {/* Each clip has its own, so that it starts at its top. */}
              <Whole key={selected.id} clip={whole ?? undefined} scrollerRef={wholeRef} />
              <div className="footer">
                <span className="copied">
                  {whole?.app && <span className="copied-app">{whole.app}</span>}
                  <span>{copiedAt(selected.copiedAt, Date.now())}</span>
                </span>
                <button
                  type="button"
                  className="actions-button"
                  tabIndex={-1}
                  aria-haspopup="menu"
                  aria-expanded={open !== undefined}
                  onClick={toggleActions}
                >
                  アクション<span className="action-key">{OPEN_ACTIONS.name}</span>
                </button>
              </div>
            </div>
          </>
        )}
        {open && (
          <Actions
            key={open.of}
            actions={actionsOf(open)}
            question={
              open.of === "all" ? `${open.total} 件の履歴をすべて削除しますか？` : undefined
            }
            onBack={() => (open.of === "all" ? setOpen({ of: "clip", clip: open.clip }) : close())}
            onClose={close}
          />
        )}
      </div>
    </div>
  );
}

function nothingToShow(answer: Clips): string | undefined {
  if (answer.state === "failed") return "履歴を開けません";
  if (answer.state === "reading" || answer.clips.length > 0) return undefined;
  return answer.total === 0 ? "履歴はありません" : "見つかりません";
}

function totalOf(answer: Clips): number {
  return answer.state === "read" ? answer.total : 0;
}

function rowId(clip: Clip): string {
  return `clip-${clip.id}`;
}
