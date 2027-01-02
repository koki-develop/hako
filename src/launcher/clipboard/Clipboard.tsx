import { type KeyboardEvent, useCallback, useEffect, useRef, useState } from "react";

import { isComposing, selectionStep } from "../../shared/keys/keys";
import { ENTER, type Shortcut } from "../../shared/keys/shortcuts";
import { usePointAt } from "../../shared/page/usePointAt";
import type { Action } from "../ActionRow";
import { Actions } from "../Actions";
import { ActionsPlace } from "../ActionsPlace";
import { ActionsQuestion } from "../ActionsQuestion";
import { Back } from "../Back";
import {
  type Clip,
  type Clips,
  deleteAllClips,
  deleteClip,
  type How,
  searchClips,
  takeClip,
} from "../backend";
import { Footer } from "../Footer";
import { isModifier, isPressed, OPEN_ACTIONS, WITH_COMMAND } from "../keys";
import { seen } from "../list";
import { Listbox } from "../Listbox";
import { COPY, PASTE } from "../matching";
import { SearchInput } from "../SearchInput";
import { useAnnounce } from "../useAnnounce";
import { useKeepFocus } from "../useKeepFocus";
import { usePointerMoved } from "../usePointerMoved";
import { useScrolled } from "../useScrolled";
import { useTaking } from "../useTaking";
import { answered, clipsOf, fresh, type Listed, selectedClip } from "./clips";
import { Line } from "./Line";
import { copiedAt } from "./time";
import { useFound } from "./useFound";
import { type First, useWhole } from "./useWhole";
import { Whole } from "./Whole";

import "./style.css";

const LIST_ID = "clips";
const DELETE: Shortcut = { key: "x" };
// What takes a clip out of the history, in the order the actions list it.
const TAKES: { how: How; name: string; also: string[]; shortcut: Shortcut }[] = [
  { how: "paste", name: "貼り付け", also: PASTE, shortcut: ENTER },
  {
    how: "pasteTextAlone",
    name: "書式なしで貼り付け",
    also: ["しょしきなしではりつけ", "Paste Without Formatting"],
    shortcut: { key: "enter", held: "shift" },
  },
  { how: "copy", name: "コピー", also: COPY, shortcut: WITH_COMMAND },
];
// Where what is pasted goes: the app the user came from, or the input of the launcher
// under the history, which takes a text without its styles anyway.
export type Into = "app" | "launcher";
const TAKES_INTO = {
  app: TAKES,
  launcher: TAKES.filter(({ how }) => how !== "pasteTextAlone"),
};
// How much of the text in sight stays there when it is scrolled by a page.
const PAGE = 0.9;

// The actions that are open: what can be done with a clip, which stays the one
// that was selected as they opened, styled or not, or whether to delete everything,
// however much that was then.
type Open = { clip: Clip; styled: boolean } & ({ of: "clip" } | { of: "all"; total: number });

type Props = {
  first: First;
  // How often the history has changed.
  changes: number;
  // Whether its window is on the screen.
  visible: boolean;
  // How often a window that stays on the screen has shown: each time gives the input
  // the keyboard.
  shows?: number;
  // What Escape does, which is up to where the history shows.
  onEscape: () => void;
  // Whether Escape goes back to where the user came from, which a button does then too.
  back?: boolean;
  into?: Into;
};

// The clipboard history: what was copied on the left, the whole of the selected
// one on the right. Nothing of it stays in the page once the page turns away, as
// this is then taken out of it.
export function Clipboard({
  first,
  changes,
  visible,
  shows,
  onEscape,
  back = false,
  into = "app",
}: Props) {
  const [query, setQuery] = useState("");
  // Whether an input method is composing what is typed.
  const [composing, setComposing] = useState(false);
  const [listed, setListed] = useState<Listed>(() => fresh("", first.clips));
  const [open, setOpen] = useState<Open>();
  const inputRef = useRef<HTMLInputElement>(null);
  const wholeRef = useRef<HTMLDivElement>(null);
  const { listRef, see } = useScrolled(listed, setListed, seen<Listed>);
  const { pointerMoved, settle } = usePointerMoved();
  // The query the latest search asked about, read when the history changes.
  const queryRef = useRef("");
  // Counts the searches, so that an answer to an older one is dropped.
  const searchCount = useRef(0);
  const { take, stop } = useTaking();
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
    if (visible) inputRef.current?.focus();
  }, [visible, shows]);

  useEffect(() => {
    if (changes !== first.changes) void search(queryRef.current);
  }, [changes, first, search]);

  useKeepFocus(true);

  const selected = selectedClip(listed);
  const whole = useWhole(listed, first);
  const found = useFound(selected);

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
    const { clip, styled } = open;
    const takes = TAKES_INTO[into].filter(({ how }) => how !== "pasteTextAlone" || styled);
    return [
      ...takes.map(({ how, ...action }) => ({
        ...action,
        run: () => {
          close();
          void take(() => takeClip(clip.id, how));
        },
      })),
      {
        name: "削除",
        also: ["さくじょ", "Delete"],
        shortcut: DELETE,
        danger: true,
        apart: true,
        run: () => removeClip(clip),
      },
      {
        name: "すべて削除…",
        also: ["すべてさくじょ", "Delete All"],
        danger: true,
        run: () => setOpen({ ...open, of: "all", total: totalOf(listed.answer) }),
      },
    ];
  }

  function takeSelected(how: How) {
    if (selected) void take(() => takeClip(selected.id, how));
  }

  function toggleActions() {
    touch();
    stop();
    if (open) close();
    else if (selected) setOpen({ of: "clip", clip: selected, styled: whole?.styled ?? false });
  }

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    settle();
    touch();
    if (isComposing(event.nativeEvent)) return;

    const pressed = TAKES_INTO[into].find(({ shortcut }) => isPressed(event, shortcut));
    if (pressed) {
      event.preventDefault();
      if (!event.repeat) takeSelected(pressed.how);
      return;
    }
    if (event.key !== "Enter" && !isModifier(event)) stop();

    if (event.key === "Escape") {
      event.preventDefault();
      // Held down, it is not for the screen that takes the place of this one.
      if (!event.repeat) onEscape();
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
    <div
      className="launcher clipboard"
      data-into={into}
      data-pointer={pointerMoved ? "" : undefined}
      data-actions={open && "over"}
    >
      {back && <Back visible={visible} onClick={onEscape} />}
      <SearchInput
        ref={inputRef}
        label="クリップボード履歴"
        expanded={visible && clips.length > 0}
        list={clips.length > 0 ? LIST_ID : undefined}
        value={query}
        onType={(text) => {
          touch();
          stop();
          setQuery(text);
          void search(text);
        }}
        onCompositionStart={() => setComposing(true)}
        onCompositionEnd={() => setComposing(false)}
        onKeyDown={handleKeyDown}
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
                touch();
                see();
              }}
              row={(index) => ({
                id: rowId(clips[index]),
                onClick: () => {
                  touch();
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
              <Footer
                visible={visible}
                enter={{ name: TAKES[0].name, run: () => takeSelected(TAKES[0].how) }}
                actions={{ open: open !== undefined, toggle: toggleActions }}
              >
                <span className="copied">
                  {whole?.app && <span className="copied-app">{whole.app}</span>}
                  <span>{copiedAt(selected.copiedAt, Date.now())}</span>
                </span>
              </Footer>
            </div>
          </>
        )}
        {open && (
          <ActionsPlace>
            {open.of === "all" ? (
              <ActionsQuestion
                question={`${open.total} 件の履歴をすべて削除しますか？`}
                answers={[
                  { name: "すべて削除", danger: true, run: removeAll },
                  { name: "キャンセル", run: () => setOpen({ ...open, of: "clip" }) },
                ]}
                onBack={() => setOpen({ ...open, of: "clip" })}
                onClose={close}
              />
            ) : (
              <Actions actions={actionsOf(open)} onClose={close} />
            )}
          </ActionsPlace>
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
  if (answer.state === "failed") return "履歴の読み込みに失敗しました";
  if (answer.state === "reading" || answer.clips.length > 0) return undefined;
  return answer.total === 0 ? "履歴はありません" : "見つかりません";
}

function totalOf(answer: Clips): number {
  return answer.state === "read" ? answer.total : 0;
}

function rowId(clip: Clip): string {
  return `clip-${clip.id}`;
}
