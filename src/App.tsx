import {
  type CSSProperties,
  type KeyboardEvent,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  type Hit,
  hideLauncher,
  onItemsChanged,
  onLauncherHidden,
  onLauncherShown,
  resizeLauncher,
  runItem,
  searchItems,
} from "./backend";
import {
  drawn,
  listed,
  MAX_HEIGHT,
  moved,
  relisted,
  ROW_HEIGHT,
  scrolled,
  type View,
} from "./list";

// The items listed, which query they answer, and the list as it is seen: which
// item is selected and how far the list is scrolled.
type Results = { query: string; hits: Hit[]; view: View };

const NO_RESULTS: Results = { query: "", hits: [], view: listed(0) };
// The sizes the list is drawn with come from where its scrolling is worked out.
const LIST_SIZES = {
  "--list-height": `${MAX_HEIGHT}px`,
  "--row-height": `${ROW_HEIGHT}px`,
} as CSSProperties;
// The height the window has before the page first sizes it: the input alone. It
// matches the window's height in tauri.conf.json.
const INPUT_HEIGHT = 60;

function App() {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<Results>(NO_RESULTS);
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
  const emptyHits = useRef<Hit[]>([]);
  // Counts the searches, so that an answer to an older one is dropped.
  const searchCount = useRef(0);
  const windowHeight = useRef(INPUT_HEIGHT);
  // Whether the row under the pointer is lit: from the time the pointer moves
  // until a key is pressed or the launcher is hidden.
  const [pointerMoved, setPointerMoved] = useState(false);

  // Lists the items that match the text: with no text, every item, the ones
  // used lately first. When the answer is for the text already listed and the
  // selection was moved off the first item, that item stays selected and the
  // list stays where it is, if the item is still listed. Otherwise the first
  // item is selected and the list starts at the top: the list may have changed
  // its order under a selection nobody moved, as when an item opened from the
  // launcher is recorded as used.
  function search(text: string) {
    queryRef.current = text;
    const asked = ++searchCount.current;

    void searchItems(text).then((hits) => {
      if (asked !== searchCount.current) return;
      if (text === "") emptyHits.current = hits;
      setResults((current) => {
        const keep = current.query === text && current.view.selected > 0;
        const id = keep ? current.hits[current.view.selected]?.id : undefined;
        const selected = hits.findIndex((hit) => hit.id === id);
        const view =
          selected < 0 ? listed(hits.length) : relisted(current.view, hits.length, selected);
        return { query: text, hits, view };
      });
    });
  }

  // Empties the input, and lists every item at once with the list for an empty
  // input it had last, until the new one comes.
  function empty() {
    setQuery("");
    const hits = emptyHits.current;
    setResults({ query: "", hits, view: listed(hits.length) });
    search("");
  }

  useEffect(() => {
    // The list for an empty input is there from the start.
    search("");

    // macOS shows the window again with what it drew last, so the page empties
    // itself while the launcher is hidden, and sizes the window to the list
    // for an empty input: it is shown with that list from its first frame.
    const stopHidden = onLauncherHidden(() => {
      empty();
      setPointerMoved(false);
    });
    const stopShown = onLauncherShown(() => {
      // Text can still reach the input after the launcher was hidden: an input
      // method could finish what was typed once the input loses the keyboard.
      // Otherwise the list made while it was hidden stays, and so does a
      // selection moved since it was shown.
      if (queryRef.current !== "") empty();
      inputRef.current?.focus();
    });
    void listen("probe-reveal", () => {
      requestAnimationFrame(() =>
        requestAnimationFrame(() => void invoke("launcher_painted")),
      );
    });
    const stopChanged = onItemsChanged(() => search(queryRef.current));

    return () => {
      void stopHidden.then((stop) => stop());
      void stopShown.then((stop) => stop());
      void stopChanged.then((stop) => stop());
    };
  }, []);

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

  // The pointer has moved when it says it went somewhere: WebKit also reports
  // a move, by nothing, each time the list scrolls or grows under a pointer at
  // rest, and when the launcher is shown again. A turn of the wheel counts as
  // the pointer moving too.
  useEffect(() => {
    function pointerWent(event: MouseEvent) {
      if (event.movementX !== 0 || event.movementY !== 0) setPointerMoved(true);
    }
    function turned() {
      setPointerMoved(true);
    }

    document.addEventListener("mousemove", pointerWent);
    document.addEventListener("wheel", turned, { passive: true });
    return () => {
      document.removeEventListener("mousemove", pointerWent);
      document.removeEventListener("wheel", turned);
    };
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
    void resizeLauncher(height).then(() => {
      if (count > 0) void invoke("launcher_ready");
    });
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
      const followed = shown ? scrolled(current.view, top) : current.view;
      const view = step === undefined ? followed : moved(followed, step);
      return view === current.view ? current : { ...current, view };
    });
  }

  // Opens an item: the selected one on Enter, the one in a row clicked.
  function run(hit: Hit) {
    void runItem(hit.id);
  }

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    // The keys are in charge now, and only the selected row is lit, even while
    // an input method composes.
    setPointerMoved(false);

    // Keys during a composition belong to the input method. WebKit reports
    // the key that ends a composition with keyCode 229 and isComposing false.
    if (event.nativeEvent.isComposing || event.keyCode === 229) return;

    if (event.key === "Escape") {
      event.preventDefault();
      void hideLauncher();
      return;
    }

    if (event.key === "Enter") {
      const hit = results.hits[results.view.selected];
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

  const rows = drawn(results.view);

  return (
    <div ref={rootRef} className="launcher" data-pointer={pointerMoved ? "" : undefined}>
      <input
        ref={inputRef}
        className="search"
        type="text"
        aria-label="検索"
        placeholder="検索"
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
          search(event.target.value);
        }}
        onKeyDown={handleKeyDown}
        // The launcher exists to type into this input, and the first time it is
        // shown, Rust can say so before the page listens for it.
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
          style={LIST_SIZES}
          onScroll={(event) => see(event.currentTarget.scrollTop)}
        >
          {/* Only the items near the window are drawn. The padding stands in for the rest. */}
          <ul
            className="rows"
            role="listbox"
            aria-label="候補"
            style={{ paddingTop: rows.before, paddingBottom: rows.after }}
          >
            {results.hits.slice(rows.first, rows.last).map((hit, offset) => {
              const index = rows.first + offset;
              return (
                <li
                  key={hit.id}
                  className="hit"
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

// ctrl+n moves the selection down one item and ctrl+p up one, as in Emacs and
// the macOS text fields. Any other modifier makes it a different shortcut.
// Caps Lock reports the letter in upper case, and changes nothing here.
function selectionStep(event: KeyboardEvent): number {
  if (!event.ctrlKey || event.shiftKey || event.altKey || event.metaKey) return 0;
  const key = event.key.toLowerCase();
  if (key === "n") return 1;
  if (key === "p") return -1;
  return 0;
}

export default App;
