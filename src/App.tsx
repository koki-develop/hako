import { type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from "react";

import { listen } from "@tauri-apps/api/event";
import {
  type Hit,
  hideLauncher,
  onAppsChanged,
  onLauncherShown,
  openApp,
  resizeLauncher,
  searchApps,
} from "./backend";

// The apps listed, which query they answer, and which one is selected.
type Results = { query: string; hits: Hit[]; selected: number };

const NO_RESULTS: Results = { query: "", hits: [], selected: 0 };
// The height Rust gives the window each time it shows the launcher: the input
// alone. It matches the window's height in tauri.conf.json.
const INPUT_HEIGHT = 60;

function App() {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<Results>(NO_RESULTS);
  const rootRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  // The query the latest search asked about, read when the apps change.
  const queryRef = useRef("");
  // Counts the searches, so that an answer to an older one is dropped.
  const searchCount = useRef(0);
  const windowHeight = useRef(INPUT_HEIGHT);

  // Lists the apps that match the text. With keepSelected, the app selected
  // when the answer arrives stays selected if it is still listed and the list
  // answers the same text; after new text, the first app is selected.
  function search(text: string, keepSelected = false) {
    queryRef.current = text;
    const count = ++searchCount.current;
    if (text.trim() === "") {
      setResults(NO_RESULTS);
      return;
    }

    void searchApps(text).then((hits) => {
      if (count !== searchCount.current) return;
      setResults((current) => {
        const keep = keepSelected && current.query === text;
        const path = keep ? current.hits[current.selected]?.path : undefined;
        const selected = hits.findIndex((hit) => hit.path === path);
        return { query: text, hits, selected: Math.max(selected, 0) };
      });
    });
  }

  useEffect(() => {
    const stopShown = onLauncherShown(() => {
      // Rust has already brought the window back to the input alone.
      windowHeight.current = INPUT_HEIGHT;
      inputRef.current?.focus();
    });
    const stopHidden = listen("launcher-hidden", () => {
      setQuery("");
      search("");
    });
    const stopChanged = onAppsChanged(() => search(queryRef.current, true));

    return () => {
      void stopShown.then((stop) => stop());
      void stopHidden.then((stop) => stop());
      void stopChanged.then((stop) => stop());
    };
  }, []);

  // The window is only as tall as what it shows, so it grows with the list.
  useLayoutEffect(() => {
    const root = rootRef.current;
    if (!root) return;
    const height = Math.ceil(root.getBoundingClientRect().height);
    if (height === windowHeight.current) return;

    windowHeight.current = height;
    void resizeLauncher(height);
  }, [results.hits]);

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    // Keys during a composition belong to the input method. WebKit reports
    // the key that ends a composition with keyCode 229 and isComposing false.
    if (event.nativeEvent.isComposing || event.keyCode === 229) return;

    if (event.key === "Escape") {
      event.preventDefault();
      void hideLauncher();
      return;
    }

    if (event.key === "Enter") {
      const hit = results.hits[results.selected];
      if (!hit) return;
      event.preventDefault();
      void openApp(hit.path);
      return;
    }

    const step = selectionStep(event);
    if (step === 0) return;
    // Otherwise the input would move its cursor as well.
    event.preventDefault();
    setResults((current) => ({
      ...current,
      selected: Math.min(Math.max(current.selected + step, 0), current.hits.length - 1),
    }));
  }

  return (
    <div ref={rootRef} className="launcher">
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
      {results.hits.length > 0 && (
        <ul className="hits" role="listbox" aria-label="アプリ">
          {results.hits.map((hit, index) => (
            <li
              key={hit.path}
              className="hit"
              role="option"
              aria-selected={index === results.selected}
            >
              {/* The name beside it says all the icon does, and a row is not for dragging. */}
              <img className="hit-icon" src={hit.icon} alt="" draggable={false} />
              <span className="hit-name">{hit.name}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

// ctrl+n moves the selection down one app and ctrl+p up one, as in Emacs and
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
