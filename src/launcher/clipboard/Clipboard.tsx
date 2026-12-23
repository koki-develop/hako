import { type KeyboardEvent, useCallback, useEffect, useRef, useState } from "react";

import { isComposing, selectionStep } from "../../keys";
import { usePointAt } from "../../usePointAt";
import { type Action, Actions } from "../Actions";
import {
  type Clip,
  type Clips,
  deleteAllClips,
  deleteClip,
  hideLauncher,
  type How,
  onLauncherShown,
  searchClips,
  stopTaking,
  takeClip,
} from "../backend";
import { ENTER, isModifier, isPressed, OPEN_ACTIONS, type Shortcut } from "../keys";
import { Listbox } from "../Listbox";
import { useAnnounce } from "../useAnnounce";
import { useKeepFocus } from "../useKeepFocus";
import { usePointerMoved } from "../usePointerMoved";
import { useScrolled } from "../useScrolled";
import { answered, clipsOf, fresh, type Listed, selectedClip } from "./clips";
import { Line } from "./Line";
import { copiedAt } from "./time";
import { useFound } from "./useFound";
import { type First, useWhole } from "./useWhole";
import { Whole } from "./Whole";

import "./style.css";

const LIST_ID = "clips";
const DELETE: Shortcut = { key: "x", name: "⌘X" };
// What takes a clip out of the history, in the order the actions list it.
const TAKES: { how: How; name: string; shortcut: Shortcut }[] = [
  { how: "paste", name: "貼り付け", shortcut: ENTER },
  {
    how: "pasteTextAlone",
    name: "文字だけ貼り付け",
    shortcut: { key: "enter", held: "shift", name: "⇧↵" },
  },
  { how: "copy", name: "コピー", shortcut: { key: "enter", name: "⌘↵" } },
];
// How much of the text in sight stays there when it is scrolled by a page.
const PAGE = 0.9;

// The actions that are open: what can be done with a clip, which stays the one
// that was selected as they opened, styled or not, or whether to delete everything,
// however much that was then.
type Open = { clip: Clip; styled: boolean } & ({ of: "clip" } | { of: "all"; total: number });

type Props = { first: First; changes: number; visible: boolean };

// The clipboard history: what was copied on the left, the whole of the selected
// one on the right. Nothing of it stays in the page once the page turns away, as
// this is then taken out of it. The input is a combobox, as the launcher's is.
// `changes` counts how often the history has changed.
export function Clipboard({ first, changes, visible }: Props) {
  const [query, setQuery] = useState("");
  // Whether an input method is composing what is typed.
  const [composing, setComposing] = useState(false);
  const [listed, setListed] = useState<Listed>(() => fresh("", first.clips));
  const [open, setOpen] = useState<Open>();
  const inputRef = useRef<HTMLInputElement>(null);
  const wholeRef = useRef<HTMLDivElement>(null);
  const { listRef, see } = useScrolled(listed, setListed);
  const { pointerMoved, settle } = usePointerMoved();
  // The query the latest search asked about, read when the history changes.
  const queryRef = useRef("");
  // Counts the searches, so that an answer to an older one is dropped.
  const searchCount = useRef(0);
  // What is being taken out of the history, until it is or the user does something else.
  const taking = useRef<object>(undefined);
  // Whether something is being deleted, until the list is without it.
  const deleting = useRef(false);
  // Whether the user has done anything here. Until then, what was copied just before
  // the page turned is selected once it is kept, as it is most likely what they want.
  const touched = useRef(false);
  const touch = () => {
    touched.current = true;
  };

  const search = useCallback(
    async (text: string) => {
      queryRef.current = text;
      const asked = ++searchCount.current;
      const answer = await searchClips(text);
      if (asked !== searchCount.current) return;
      see();
      const lateUntil = touched.current ? undefined : first.turnedAt;
      setListed((current) => answered(current, text, answer, lateUntil));
    },
    [see, first],
  );

  useEffect(() => {
    const listening = onLauncherShown(() => inputRef.current?.focus());
    return () => void listening.then((stop) => stop());
  }, []);

  useEffect(() => {
    if (changes !== first.changes) void search(queryRef.current);
  }, [changes, first, search]);

  useKeepFocus(inputRef, true);

  const selected = selectedClip(listed);
  const whole = useWhole(listed, first);
  const found = useFound(selected);

  const close = useCallback(() => {
    setOpen(undefined);
    inputRef.current?.focus();
  }, []);

  // The launcher shows until the clip is read, and hides by itself then. Rust says why
  // when nothing comes of it.
  async function take(clip: Clip, how: How) {
    if (taking.current) return;
    const mine = {};
    taking.current = mine;
    await takeClip(clip.id, how).catch(() => {});
    if (taking.current === mine) taking.current = undefined;
  }

  function stop() {
    if (!taking.current) return;
    taking.current = undefined;
    void stopTaking();
  }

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
        { name: "キャンセル", run: () => setOpen({ ...open, of: "clip" }) },
      ];
    }
    const { clip, styled } = open;
    const takes = TAKES.filter(({ how }) => how !== "pasteTextAlone" || styled);
    return [
      ...takes.map(({ how, name, shortcut }) => ({
        name,
        shortcut,
        run: () => {
          close();
          void take(clip, how);
        },
      })),
      { name: "削除", shortcut: DELETE, danger: true, apart: true, run: () => removeClip(clip) },
      {
        name: "すべて削除…",
        danger: true,
        run: () => setOpen({ ...open, of: "all", total: totalOf(listed.answer) }),
      },
    ];
  }

  function toggleActions() {
    touched.current = true;
    stop();
    if (open) close();
    else if (selected) setOpen({ of: "clip", clip: selected, styled: whole?.styled ?? false });
  }

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    settle();
    touched.current = true;
    if (isComposing(event.nativeEvent)) return;

    const pressed = TAKES.find(({ shortcut }) => isPressed(event, shortcut));
    if (pressed) {
      event.preventDefault();
      if (!event.repeat && selected) void take(selected, pressed.how);
      return;
    }
    if (event.key !== "Enter" && !isModifier(event)) stop();

    if (event.key === "Escape") {
      event.preventDefault();
      void hideLauncher();
      return;
    }

    if (event.key === "PageDown" || event.key === "PageUp") {
      event.preventDefault();
      if (wholeRef.current) scrollByPage(wholeRef.current, event.key === "PageDown" ? 1 : -1);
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
  useAnnounce(visible && !composing ? nothing : undefined, query);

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
          touched.current = true;
          stop();
          setQuery(event.target.value);
          void search(event.target.value);
        }}
        onCompositionStart={() => setComposing(true)}
        onCompositionEnd={() => setComposing(false)}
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
        {nothing && <p className="nothing">{nothing}</p>}
        {selected && (
          <>
            <Listbox
              id={LIST_ID}
              label="履歴"
              visible={visible}
              view={listed.view}
              listRef={listRef}
              onScroll={() => {
                touched.current = true;
                see();
              }}
              row={(index) => ({
                id: rowId(clips[index]),
                onClick: () => {
                  touched.current = true;
                  stop();
                  see(index - listed.view.selected);
                },
                content: (
                  <Line
                    clip={clips[index]}
                    isGone={found.get(clips[index].id)?.includes(null) ?? false}
                  />
                ),
              })}
            />
            <div className="selected" onWheel={touch} onPointerDown={touch}>
              {/* Each clip has its own, so that it starts at its top. */}
              <Whole
                key={selected.id}
                clip={whole}
                found={found.get(selected.id)}
                scrollerRef={wholeRef}
              />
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
            onBack={() => (open.of === "all" ? setOpen({ ...open, of: "clip" }) : close())}
            onClose={close}
          />
        )}
      </div>
    </div>
  );
}

// A wide image is scrolled to the side.
function scrollByPage(scroller: HTMLElement, pages: 1 | -1) {
  const { clientHeight, scrollHeight, clientWidth, scrollWidth } = scroller;
  if (scrollHeight <= clientHeight && scrollWidth > clientWidth) {
    scroller.scrollBy(pages * clientWidth * PAGE, 0);
  } else {
    scroller.scrollBy(0, pages * clientHeight * PAGE);
  }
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
