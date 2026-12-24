import {
  type KeyboardEvent,
  type Ref,
  useCallback,
  useEffect,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { onItemsChanged } from "../backend";
import { isComposing, selectionStep } from "../keys";
import { usePointAt } from "../usePointAt";
import {
  type Answer,
  type Hit,
  hideLauncher,
  launcherDrawn,
  onLauncherDraw,
  onLauncherHidden,
  onLauncherShown,
  resizeLauncher,
  runItem,
  searchItems,
  type TakeAnswer,
  takeAnswer,
} from "./backend";
import { EntryActions } from "./EntryActions";
import { isModifier, isPressed, OPEN_ACTIONS, WITH_COMMAND } from "./keys";
import { Listbox } from "./Listbox";
import { NothingFound } from "./NothingFound";
import { answered, type Entry, findsNothing, fresh, type Results, selectedEntry } from "./results";
import { useEntryActions } from "./useEntryActions";
import { useKeepFocus } from "./useKeepFocus";
import { usePointerMoved } from "./usePointerMoved";
import { useReady } from "./useReady";
import { useScrolled } from "./useScrolled";
import { useTaking } from "./useTaking";

const NO_ANSWER: Answer = { hits: [], complete: false, calculation: { state: "other" } };
const NO_RESULTS: Results = fresh("", NO_ANSWER);
// The height the window has before the page first sizes it: the input alone. It
// matches the window's height in tauri.conf.json.
const INPUT_HEIGHT = 60;
// The window as tauri.conf.json sizes it needs no sizing.
const SIZED = Promise.resolve();
const LIST_ID = "hits";

export type LauncherHandle = { empty: () => void; closeActions: () => void };

// The input and the list under it. It searches as the text changes and as Rust
// says the items changed, does what the row chosen is for or opens what else can be
// done with it, sizes the window to what it shows, and keeps the keyboard in the
// input. The input is a combobox to assistive technology, which hears of the
// selected row through it:
// https://www.w3.org/WAI/ARIA/apg/patterns/combobox/
//
// While the page shows another screen (`showing` is false), this one stays in it
// out of sight, so that it is there at once with its list and its icons when the
// page turns back. The page empties it as it turns to the history.
function Launcher({ showing = true, ref }: { showing?: boolean; ref?: Ref<LauncherHandle> }) {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<Results>(NO_RESULTS);
  // Whether the launcher is on the screen. Hako starts with it hidden.
  const [visible, setVisible] = useState(false);
  // Whether the input says that its list is open.
  const [expanded, setExpanded] = useState(false);
  // Whether the text the results are for was still being composed.
  const [composed, setComposed] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const { listRef, see } = useScrolled(results, setResults, showing);
  const selected = selectedEntry(results);
  const { open, isOpening, openFor, close } = useEntryActions(selected);
  const { take, stop, forget } = useTaking();
  // The query the latest search asked about, read when the items change.
  const queryRef = useRef("");
  // The latest answer for an empty input, put back at once each time the
  // launcher is hidden, so that no row of the text it was hidden with is left.
  const emptyAnswer = useRef(NO_ANSWER);
  // Whether an input method is composing what is typed.
  const composing = useRef(false);
  // Counts the searches, so that an answer to an older one is dropped.
  const searchCount = useRef(0);
  const windowHeight = useRef(INPUT_HEIGHT);
  // Whether the page showed this screen as it was last drawn.
  const shown = useRef(showing);
  // The window being sized to what the page shows, which the page waits for
  // before it says it is ready.
  const sized = useRef<Promise<void>>(SIZED);
  const { pointerMoved, settle } = usePointerMoved();
  useReady(results, listRef, sized);

  // Lists the items that match the text: with no text, every item, the ones
  // used lately first.
  const search = useCallback(
    (text: string) => {
      queryRef.current = text;
      const asked = ++searchCount.current;
      const unfinished = composing.current;

      void searchItems(text).then((answer) => {
        if (asked !== searchCount.current) return;
        if (text === "") emptyAnswer.current = answer;
        see();
        setResults((current) => answered(current, text, answer));
        setComposed(unfinished);
      });
    },
    [see],
  );

  // Empties the input, and lists every item at once with the list for an empty
  // input it had last, until the new one comes.
  const empty = useCallback(() => {
    close();
    forget();
    setQuery("");
    composing.current = false;
    setResults(fresh("", emptyAnswer.current));
    search("");
    settle();
  }, [search, settle, close, forget]);
  useImperativeHandle(ref, () => ({ empty, closeActions: close }), [empty, close]);

  useEffect(() => {
    // macOS shows the window again with what it drew last, so the page empties
    // itself while the launcher is hidden, and sizes the window to the list
    // for an empty input: it is shown with that list from its first frame.
    const stopHidden = onLauncherHidden(() => {
      setVisible(false);
      empty();
    });
    const stopShown = onLauncherShown(() => {
      setVisible(true);
      // Text can still reach the input after the launcher was hidden: an input
      // method could finish what was typed once the input loses the keyboard.
      // Otherwise the list made while it was hidden stays, and so does a
      // selection moved since it was shown.
      if (queryRef.current !== "") empty();
      if (shown.current) inputRef.current?.focus();
    });
    const stopChanged = onItemsChanged(() => search(queryRef.current));
    // Two frames: the first has the page laid out, the second drawn.
    const stopDraw = onLauncherDraw(() => {
      requestAnimationFrame(() => requestAnimationFrame(() => void launcherDrawn()));
    });

    // The list for an empty input is there from the start, asked for once the
    // page hears the items change, so that a change while Hako starts is not
    // missed: the launcher shows once the page has its full list.
    let stopped = false;
    const listening = Promise.all([stopHidden, stopShown, stopChanged, stopDraw]);
    void listening.then(() => {
      if (!stopped) search("");
    });

    return () => {
      stopped = true;
      void listening.then((stops) => stops.forEach((stop) => stop()));
    };
  }, [search, empty]);

  useKeepFocus(inputRef, showing);

  // The window is only as tall as what it shows, so it grows with the list,
  // until the list is as tall as it gets and scrolls. When the page turns to this
  // screen, the window takes its height with the turn (Screens.tsx).
  const count = results.entries.length;
  // Whether the page says that nothing is found. A kana being typed ends in a letter
  // for a moment ("めm" on the way to "めも"), which finds nothing, so it says so only
  // of text that was done when it was looked for. And VoiceOver would say it over the
  // app in front while the launcher is hidden.
  const nothing = visible && findsNothing(results) && !composed;
  const fit = useCallback(() => {
    const root = rootRef.current;
    if (!root || !showing) return;
    const height = Math.ceil(root.getBoundingClientRect().height);
    if (height === windowHeight.current) return;

    windowHeight.current = height;
    if (shown.current) sized.current = resizeLauncher(height);
  }, [showing]);
  useLayoutEffect(fit, [fit, count, open, nothing]);

  useLayoutEffect(() => {
    shown.current = showing;
  }, [showing]);

  const focusInput = useCallback(() => inputRef.current?.focus(), []);
  // The keyboard is in the input again once the page turned back to this screen, and
  // once the actions closed.
  const hasKeyboard = showing && !open;
  useLayoutEffect(() => {
    if (hasKeyboard) focusInput();
  }, [hasKeyboard, focusInput]);

  // Does what a row is for, the selected one on Enter or the one clicked: opens the
  // item, or copies the answer.
  function run(entry: Entry) {
    if (entry.kind === "answer") {
      void takeOut(entry.copied, "copy");
      return;
    }
    stop();
    void runItem(entry.hit.id);
  }

  // A copy goes through whatever is pressed next: Command+V can come before Enter is
  // up. The actions stay open until the launcher hides, or nothing came of it: the
  // window would get smaller before the eyes of the user.
  async function takeOut(copied: string, how: TakeAnswer) {
    if (await take(() => takeAnswer(copied, how), { surely: how === "copy" })) close();
  }

  const leaveActions = useCallback(() => {
    close();
    stop();
  }, [close, stop]);

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    // The keys are in charge now, and only the selected row is lit, even while
    // an input method composes.
    settle();

    if (isComposing(event.nativeEvent)) return;
    if (event.key !== "Enter" && !isModifier(event)) stop();

    if (event.key === "Escape") {
      event.preventDefault();
      void hideLauncher();
      return;
    }

    const step = selectionStep(event);
    const opens = isPressed(event, OPEN_ACTIONS);

    // These are meant for the actions, which are about to open.
    if (isOpening() && (event.key === "Enter" || opens || step !== 0)) {
      event.preventDefault();
      return;
    }

    if (event.key === "Enter") {
      if (!selected) return;
      event.preventDefault();
      // The launcher stays until Enter is up, and another row can be the selected one
      // by then.
      if (event.repeat) return;
      if (selected.kind === "answer" && isPressed(event, WITH_COMMAND))
        void takeOut(selected.copied, "paste");
      else run(selected);
      return;
    }

    if (opens) {
      event.preventDefault();
      if (!selected || event.repeat) return;
      setResults((current) => ({ ...current, picked: true }));
      void openFor(selected);
      return;
    }

    if (step === 0) return;
    // Otherwise the input would move its cursor as well.
    event.preventDefault();
    see(step);
  }

  // While the launcher is hidden its list changes, and VoiceOver would talk of it
  // over the app in front. So until the launcher shows again, assistive technology
  // is told of no row, has no list to read, and is not told that the list opened.
  if (visible && expanded !== count > 0) setExpanded(count > 0);
  const pointedAt = visible ? selected : undefined;

  usePointAt(inputRef, pointedAt && rowId(pointedAt));

  return (
    <div
      ref={rootRef}
      className="launcher"
      hidden={!showing}
      data-pointer={pointerMoved ? "" : undefined}
      data-actions={open ? "" : undefined}
    >
      <input
        ref={inputRef}
        className="search"
        type="text"
        role="combobox"
        aria-label="検索"
        aria-autocomplete="list"
        aria-expanded={expanded}
        aria-controls={count > 0 ? LIST_ID : undefined}
        placeholder="検索"
        value={query}
        onChange={(event) => {
          close();
          stop();
          setQuery(event.target.value);
          search(event.target.value);
        }}
        onCompositionStart={() => {
          composing.current = true;
        }}
        // The text is done now, and is looked for again as such.
        onCompositionEnd={(event) => {
          composing.current = false;
          search(event.currentTarget.value);
        }}
        onKeyDown={handleKeyDown}
        // The launcher exists to type into this input.
        // react-doctor-disable-next-line react-doctor/no-autofocus
        autoFocus
        spellCheck={false}
        autoCorrect="off"
        autoComplete="off"
        autoCapitalize="off"
      />
      {count > 0 && (
        <Listbox
          id={LIST_ID}
          label="候補"
          visible={visible}
          view={results.view}
          listRef={listRef}
          onScroll={() => see()}
          row={(index) => {
            const entry = results.entries[index];
            const content =
              entry.kind === "item" ? <Item hit={entry.hit} /> : <Calculated shown={entry.shown} />;
            return { id: rowId(entry), onClick: () => run(entry), content };
          }}
        />
      )}
      <NothingFound shown={nothing} typed={query} />
      <p>{`visible=${visible} count=${count} nothing=${nothing} for=${results.query}`}</p>
      {open && (
        <EntryActions
          open={open}
          takeOut={takeOut}
          onClose={leaveActions}
          onChosen={focusInput}
          onResize={fit}
        />
      )}
    </div>
  );
}

// The name beside the icon says all the icon does, and a row is not for dragging.
// An icon at a new address keeps its image: WebKit shows the picture it had until
// the new one has loaded, which can take macOS seconds after the icon style
// changes, and an empty row would say less.
function Item({ hit }: { hit: Hit }) {
  return (
    <>
      <img
        className={hit.inside ? "hit-icon inside" : "hit-icon"}
        src={hit.icon}
        alt=""
        draggable={false}
      />
      <span className="hit-name">{hit.name}</span>
      {hit.place !== null && (
        <>
          {/* Drawn as nothing, and read as the space between the two. */}{" "}
          <span className="hit-place">{hit.place}</span>
        </>
      )}
      {hit.lacksPermission && (
        <>
          {/* Drawn as nothing, and read as the space between the two. */}{" "}
          <span className="hit-lacks">
            許可が必要
            <svg viewBox="0 0 8 12" aria-hidden="true">
              <path d="M2 2l4 4-4 4" />
            </svg>
          </span>
        </>
      )}
    </>
  );
}

// What a calculation comes to, as large as the text it was typed as. The sign is
// where the other rows have their icon.
function Calculated({ shown }: { shown: string }) {
  return (
    <>
      <span className="equals" aria-hidden="true">
        =
      </span>
      <span className="calculated">{shown}</span>
    </>
  );
}

// The id of a row in the page. An id can hold no space.
function rowId({ id }: Entry): string {
  return `hit-${encodeURIComponent(id)}`;
}

export default Launcher;
