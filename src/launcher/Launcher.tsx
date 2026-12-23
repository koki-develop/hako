import {
  type CSSProperties,
  type KeyboardEvent,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import {
  type Answer,
  type Hit,
  hideLauncher,
  launcherDrawn,
  onItemsChanged,
  onLauncherDraw,
  onLauncherHidden,
  onLauncherShown,
  resizeLauncher,
  runItem,
  searchItems,
} from "./backend";
import { drawn, MAX_HEIGHT, PADDING_TOP, ROW_HEIGHT } from "./list";
import { answered, fresh, type Results, seen, selectedHit } from "./results";
import { usePointerMoved } from "./usePointerMoved";
import { useReady } from "./useReady";

const NO_ANSWER: Answer = { hits: [], complete: false };
const NO_RESULTS: Results = fresh("", NO_ANSWER);
// The sizes the list is drawn with come from where its scrolling is worked out.
const LIST_SIZES = {
  "--list-height": `${MAX_HEIGHT}px`,
  "--list-padding-top": `${PADDING_TOP}px`,
  "--row-height": `${ROW_HEIGHT}px`,
} as CSSProperties;
// The height the window has before the page first sizes it: the input alone. It
// matches the window's height in tauri.conf.json.
const INPUT_HEIGHT = 60;
// The window as tauri.conf.json sizes it needs no sizing.
const SIZED = Promise.resolve();
const LIST_ID = "hits";

// The input and the list under it. It searches as the text changes and as Rust
// says the items changed, runs the item chosen, sizes the window to what it
// shows, and keeps the keyboard in the input. The input is a combobox to
// assistive technology, which hears of the selected row through it:
// https://www.w3.org/WAI/ARIA/apg/patterns/combobox/
function Launcher() {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<Results>(NO_RESULTS);
  // Whether the launcher is on the screen. Hako starts with it hidden.
  const [visible, setVisible] = useState(false);
  // Whether the input says that its list is open.
  const [expanded, setExpanded] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  // The placement the list in the page has taken. Until it has taken the
  // placement of the view in the state, the page still scrolls an earlier
  // list, and how far it is scrolled says nothing about this one.
  const shownPlacement = useRef(NO_RESULTS.view.placed);
  // The query the latest search asked about, read when the items change.
  const queryRef = useRef("");
  // The latest answer for an empty input, put back at once each time the
  // launcher is hidden, so that no row of the text it was hidden with is left.
  const emptyAnswer = useRef(NO_ANSWER);
  // Counts the searches, so that an answer to an older one is dropped.
  const searchCount = useRef(0);
  const windowHeight = useRef(INPUT_HEIGHT);
  // The window being sized to what the page shows, which the page waits for
  // before it says it is ready.
  const sized = useRef<Promise<void>>(SIZED);
  const { pointerMoved, settle } = usePointerMoved();
  useReady(results, listRef, sized);

  // Lists the items that match the text: with no text, every item, the ones
  // used lately first.
  function search(text: string) {
    queryRef.current = text;
    const asked = ++searchCount.current;

    void searchItems(text).then((answer) => {
      if (asked !== searchCount.current) return;
      if (text === "") emptyAnswer.current = answer;
      // A scroll by hand is heard of a moment after it happens, and the answer
      // can come first.
      see(listRef.current?.scrollTop ?? 0);
      setResults((current) => answered(current, text, answer));
    });
  }

  // Empties the input, and lists every item at once with the list for an empty
  // input it had last, until the new one comes.
  function empty() {
    setQuery("");
    setResults(fresh("", emptyAnswer.current));
    search("");
  }

  useEffect(() => {
    // macOS shows the window again with what it drew last, so the page empties
    // itself while the launcher is hidden, and sizes the window to the list
    // for an empty input: it is shown with that list from its first frame.
    const stopHidden = onLauncherHidden(() => {
      setVisible(false);
      empty();
      settle();
    });
    const stopShown = onLauncherShown(() => {
      setVisible(true);
      // Text can still reach the input after the launcher was hidden: an input
      // method could finish what was typed once the input loses the keyboard.
      // Otherwise the list made while it was hidden stays, and so does a
      // selection moved since it was shown.
      if (queryRef.current !== "") empty();
      inputRef.current?.focus();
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
  }, [settle]);

  // A press anywhere but in the input would take the keyboard from the input,
  // and with it the keys that move the selection, run an item and hide the
  // launcher. So a press anywhere else leaves the keyboard where it is, and
  // still ends in a click, which opens the item in a row.
  useEffect(() => {
    function keepFocus(event: MouseEvent) {
      if (event.target !== inputRef.current) event.preventDefault();
    }

    document.addEventListener("mousedown", keepFocus);
    return () => document.removeEventListener("mousedown", keepFocus);
  }, []);

  // The window is only as tall as what it shows, so it grows with the list,
  // until the list is as tall as it gets and scrolls.
  const count = results.hits.length;
  useLayoutEffect(() => {
    const root = rootRef.current;
    if (!root) return;
    const height = Math.ceil(root.getBoundingClientRect().height);
    if (height === windowHeight.current) return;

    windowHeight.current = height;
    sized.current = resizeLauncher(height);
  }, [count]);

  // Scrolls the list each time it places itself, and at no other time: a
  // scroll by hand is only followed.
  const { placed } = results.view;
  useLayoutEffect(() => {
    const list = listRef.current;
    if (list) list.scrollTop = placed.top;
    shownPlacement.current = placed;
  }, [placed]);

  // Follows how far the page has scrolled the list, then, with a step, moves
  // the selection by that many rows.
  function see(top: number, step?: number) {
    setResults((current) => {
      const shown = current.view.placed === shownPlacement.current;
      return seen(current, shown ? top : current.view.top, step);
    });
  }

  // Opens an item: the selected one on Enter, the one in a row clicked.
  function run(hit: Hit) {
    void runItem(hit.id);
  }

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    // The keys are in charge now, and only the selected row is lit, even while
    // an input method composes.
    settle();

    // Keys during a composition belong to the input method. WebKit reports
    // the key that ends a composition with keyCode 229 and isComposing false.
    if (event.nativeEvent.isComposing || event.keyCode === 229) return;

    // Nothing else in the launcher takes the keyboard, and Tab would move it out
    // of the input all the same.
    if (event.key === "Tab") {
      event.preventDefault();
      return;
    }

    if (event.key === "Escape") {
      event.preventDefault();
      void hideLauncher();
      return;
    }

    if (event.key === "Enter") {
      const hit = selectedHit(results);
      if (!hit) return;
      event.preventDefault();
      run(hit);
      return;
    }

    const step = selectionStep(event);
    if (step === 0) return;
    // Otherwise the input would move its cursor as well.
    event.preventDefault();
    // A scroll by hand is heard of a moment after it happens, and the key can
    // come first.
    see(listRef.current?.scrollTop ?? 0, step);
  }

  const { rows, after } = drawn(results.view);

  // While the launcher is hidden its list changes, and VoiceOver would talk of it
  // over the app in front. So until the launcher shows again, assistive technology
  // is told of no row, has no list to read, and is not told that the list opened.
  if (visible && expanded !== count > 0) setExpanded(count > 0);
  const pointedAt = visible ? selectedHit(results) : undefined;

  // Points the input at the selected row, once the row is in the page. WebKit
  // looks for the row as the attribute is written, and says nothing of one it
  // does not find. In the JSX, React would write it before it adds the row.
  const pointedAtId = pointedAt && rowId(pointedAt);
  useLayoutEffect(() => {
    if (pointedAtId) inputRef.current?.setAttribute("aria-activedescendant", pointedAtId);
    else inputRef.current?.removeAttribute("aria-activedescendant");
  }, [pointedAtId]);

  return (
    <div ref={rootRef} className="launcher" data-pointer={pointerMoved ? "" : undefined}>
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
          setQuery(event.target.value);
          search(event.target.value);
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
        <div
          ref={listRef}
          className="hits"
          aria-hidden={!visible}
          style={LIST_SIZES}
          onScroll={(event) => see(event.currentTarget.scrollTop)}
        >
          {/* Only the items near the window and the selected one are drawn. The space
              around them stands in for the rest. */}
          <ul
            id={LIST_ID}
            className="rows"
            role="listbox"
            aria-label="候補"
            style={{ paddingBottom: after }}
          >
            {rows.map(({ index, gap }) => {
              const hit = results.hits[index];
              return (
                <li
                  key={hit.id}
                  id={rowId(hit)}
                  className="hit"
                  style={{ marginTop: gap }}
                  role="option"
                  aria-selected={index === results.view.selected}
                  aria-setsize={count}
                  aria-posinset={index + 1}
                  onClick={() => run(hit)}
                >
                  {/* The name beside it says all the icon does, and a row is not for dragging.
                      An icon at a new address keeps its image: WebKit shows the picture it had
                      until the new one has loaded, which can take macOS seconds after the icon
                      style changes, and an empty row would say less. */}
                  <img className="hit-icon" src={hit.icon} alt="" draggable={false} />
                  <span className="hit-name">{hit.name}</span>
                </li>
              );
            })}
          </ul>
        </div>
      )}
    </div>
  );
}

// The id of an item's row in the page. It comes from the item, not from its
// place: a new first item has to be another id, or assistive technology is not
// told that it changed. An id can hold no space.
function rowId(hit: Hit): string {
  return `hit-${encodeURIComponent(hit.id)}`;
}

// The down arrow moves the selection down one item and the up arrow up one, and
// so do ctrl+n and ctrl+p, as in Emacs and the macOS text fields. Any other
// modifier makes it a different shortcut. Caps Lock reports a letter in upper
// case, and changes nothing here.
function selectionStep(event: KeyboardEvent): number {
  if (event.shiftKey || event.altKey || event.metaKey) return 0;
  const key = event.ctrlKey ? `ctrl+${event.key.toLowerCase()}` : event.key;
  if (key === "ArrowDown" || key === "ctrl+n") return 1;
  if (key === "ArrowUp" || key === "ctrl+p") return -1;
  return 0;
}

export default Launcher;
