import {
  type KeyboardEvent,
  type RefObject,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { isComposing, selectionStep } from "../shared/keys/keys";
import { ENTER } from "../shared/keys/shortcuts";
import { takesPlace } from "../shared/motion/motion";
import { usePointAt } from "../shared/page/usePointAt";
import { usePressElsewhere } from "../shared/page/usePressElsewhere";
import { type Action, ActionRow } from "./ActionRow";
import { isPressed, OPEN_ACTIONS } from "./keys";
import { matching } from "./matching";
import { useAnnounce } from "./useAnnounce";

const LABEL = "アクションを検索";
const NOTHING = "見つかりません";
// The space around the actions (actions.css).
const PADDING = 6;
// How high the end of the list is that fades out while there is more below it (actions.css).
const FADE = 32;

type Props = {
  actions: Action[];
  // Whether they are not known yet. What is typed meanwhile is for them, and the keys that choose
  // one do nothing.
  pending?: boolean;
  // The action that is selected at first.
  first?: number;
  // Closes the list, on Escape, on the key that opens it and on a press elsewhere.
  onClose: () => void;
  // Is told each time there are others in sight.
  onResize?: (anew: boolean) => void;
};

// The list of what can be done with what is selected, over the screen that opened it, which what
// is typed makes shorter. It knows nothing of what the actions do. Its input has the keyboard while
// it is open, and is a combobox to assistive technology, as that of the launcher is.
export function Actions({ actions, pending = false, first = 0, onClose, onResize }: Props) {
  const rootRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const [typed, setTyped] = useState("");
  // The text that the list is for. It is not what is typed while that is being composed and finds
  // nothing, as ほっt does on the way to ほっと: what was found stays then.
  const [query, setQuery] = useState("");
  const [composing, setComposing] = useState(false);
  const [selected, setSelected] = useState(first);
  // Whether the place of the actions is known, which goes by all of them (ActionsPlace.tsx). What was
  // typed before that counts right after, and nothing else is ever seen.
  const [placed, setPlaced] = useState(false);
  const id = useId();

  const hits = matching(actions, placed ? query : "");
  // Text that was composed before the actions were known has no list from before to stay.
  const found = hits.length === 0 && composing ? matching(actions, "") : hits;
  const nothing = !pending && found.length === 0;
  const isFiltered = placed && query.trim() !== "";

  useLayoutEffect(() => {
    // react-doctor-disable-next-line react-doctor/no-adjust-state-on-prop-change
    if (!pending) setPlaced(true);
  }, [pending]);

  // The window may have no room for it yet, and the page would scroll to show it.
  useLayoutEffect(() => inputRef.current!.focus({ preventScroll: true }), []);
  useLayoutEffect(() => takesPlace(rootRef.current!), []);

  const inSight = found.join();
  useLayoutEffect(() => {
    const list = listRef.current;
    const row = list?.children[selected];
    if (list && row instanceof HTMLElement) keepInSight(list, row);
  }, [selected, inSight]);
  // The screen sizes its window to them as they open.
  const told = useRef<string>(undefined);
  useLayoutEffect(() => {
    // The lines between them go as they are filtered, even where all are found.
    const drawn = `${isFiltered} ${inSight}`;
    if (!placed || told.current === drawn) return;
    if (told.current !== undefined) onResize?.(true);
    told.current = drawn;
  }, [placed, isFiltered, inSight, onResize]);

  const isMore = useIsMore(listRef, inSight);
  usePressElsewhere(rootRef, onClose);
  const rowId = (index: number) => `${id}-${index}`;
  usePointAt(inputRef, pending || nothing ? undefined : rowId(found[selected]));
  useAnnounce(nothing && !composing ? NOTHING : undefined, typed);

  function look(text: string, isWhole: boolean) {
    if (!isWhole && !pending && matching(actions, text).length === 0) return;
    setQuery(text);
    setSelected(0);
  }

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (isComposing(event.nativeEvent)) return;

    const closes = event.key === "Escape" || isPressed(event, OPEN_ACTIONS);
    if (closes) {
      event.preventDefault();
      // Held down, it is still the press that opened them.
      if (!event.repeat) onClose();
      return;
    }

    const step = selectionStep(event);
    if (step !== 0) {
      event.preventDefault();
      setSelected(Math.max(Math.min(selected + step, found.length - 1), 0));
      return;
    }

    const isEnter = isPressed(event, ENTER);
    // Those out of sight have their keys too.
    const pressed = isEnter
      ? actions[found[selected]]
      : actions.find(({ shortcut }) => shortcut && isPressed(event, shortcut));
    if (!isEnter && !pressed) return;
    // With text selected in the input, it is cut as anywhere else.
    const { selectionStart, selectionEnd } = event.currentTarget;
    if (isPressed(event, { key: "x" }) && selectionStart !== selectionEnd) return;
    event.preventDefault();
    // A key held down does what it does once.
    if (!event.repeat && !pending) pressed?.run();
  }

  return (
    // The screen around it stays as it is, and it closes as a menu does.
    // react-doctor-disable-next-line react-doctor/prefer-html-dialog
    <div ref={rootRef} className="actions" role="dialog" aria-label="アクション">
      <input
        ref={inputRef}
        className="actions-input"
        type="text"
        role="combobox"
        aria-label={LABEL}
        aria-autocomplete="list"
        aria-expanded={!pending && !nothing}
        aria-controls={pending || nothing ? undefined : id}
        placeholder={LABEL}
        value={typed}
        spellCheck={false}
        autoCorrect="off"
        autoComplete="off"
        autoCapitalize="off"
        onChange={({ target }) => {
          setTyped(target.value);
          look(target.value, !composing);
        }}
        onCompositionStart={() => setComposing(true)}
        onCompositionEnd={({ currentTarget }) => {
          setComposing(false);
          look(currentTarget.value, true);
        }}
        onKeyDown={handleKeyDown}
      />
      {nothing ? (
        <p className="actions-nothing">{NOTHING}</p>
      ) : (
        <div
          ref={listRef}
          id={id}
          className="actions-list"
          role="listbox"
          aria-label="アクション"
          data-more={isMore ? "" : undefined}
        >
          {found.map((at, index) => {
            const action = actions[at];
            const { apart, permitted, shortcut } = action;
            const isSelected = index === selected;
            // Enter does the selected one, which its own key says nothing new of.
            const own = shortcut === ENTER ? undefined : shortcut;
            return (
              <ActionRow
                // An extension can have two with the same name.
                key={at}
                id={rowId(at)}
                action={action}
                role="option"
                selected={isSelected}
                apart={apart && index > 0 && !isFiltered}
                shortcut={isSelected ? (permitted === false ? undefined : ENTER) : own}
              />
            );
          })}
        </div>
      )}
    </div>
  );
}

// Whether the list goes on below what is in sight.
function useIsMore(list: RefObject<HTMLElement | null>, inSight: string): boolean {
  const [isMore, setIsMore] = useState(false);
  useLayoutEffect(() => {
    const el = list.current;
    if (!el) return;
    const look = () => setIsMore(el.scrollTop + el.clientHeight < el.scrollHeight - PADDING);
    look();
    el.addEventListener("scroll", look);
    return () => el.removeEventListener("scroll", look);
  }, [list, inSight]);
  return isMore;
}

// Scrolls the list alone, as little as shows the action, with the padding at its top and out of
// the end that fades out. At the end of the list nothing does, and it scrolls no further.
function keepInSight(list: HTMLElement, row: HTMLElement) {
  const at = row.offsetTop;
  const above = at - PADDING;
  const below = at + row.offsetHeight + FADE - list.clientHeight;
  list.scrollTop = Math.max(Math.min(list.scrollTop, above), below);
}
