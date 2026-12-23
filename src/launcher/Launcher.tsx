import {
  type CSSProperties,
  type KeyboardEvent,
  type Ref,
  useCallback,
  useEffect,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { type Action, Actions } from "./Actions";
import {
  actOnItem,
  type Answer,
  type Hit,
  hideLauncher,
  type ItemAction,
  itemActions,
  launcherDrawn,
  onItemsChanged,
  onLauncherDraw,
  onLauncherHidden,
  onLauncherShown,
  resizeLauncher,
  runItem,
  searchItems,
} from "./backend";
import { isComposing, isPressed, OPEN_ACTIONS, selectionStep } from "./keys";
import { Listbox } from "./Listbox";
import { answered, fresh, type Results, selectedHit } from "./results";
import { useKeepFocus } from "./useKeepFocus";
import { usePointAt } from "./usePointAt";
import { usePointerMoved } from "./usePointerMoved";
import { useReady } from "./useReady";
import { useScrolled } from "./useScrolled";

const NO_ANSWER: Answer = { hits: [], complete: false };
const NO_RESULTS: Results = fresh("", NO_ANSWER);
// The height the window has before the page first sizes it: the input alone. It
// matches the window's height in tauri.conf.json.
const INPUT_HEIGHT = 60;
// The window as tauri.conf.json sizes it needs no sizing.
const SIZED = Promise.resolve();
const LIST_ID = "hits";

const ACTIONS: Record<ItemAction, Pick<Action, "name" | "danger">> = {
  quit: { name: "終了" },
  forceQuit: { name: "強制終了", danger: true },
};

// The actions that are open, and the item they are for. It is the selected one for
// as long as they are open, whatever the list does under them.
type Open = { hit: Hit; actions: ItemAction[] };

export type LauncherHandle = { empty: () => void };

// The input and the list under it. It searches as the text changes and as Rust
// says the items changed, runs the item chosen or opens what else can be done with
// it, sizes the window to what it shows, and keeps the keyboard in the input. The
// input is a combobox to assistive technology, which hears of the selected row
// through it:
// https://www.w3.org/WAI/ARIA/apg/patterns/combobox/
//
// While the page shows another screen (`showing` is false), this one stays in it
// out of sight, emptied as the page turns, so that it is there at once with its
// list and its icons when the page turns back.
function Launcher({ showing = true, ref }: { showing?: boolean; ref?: Ref<LauncherHandle> }) {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<Results>(NO_RESULTS);
  // Whether the launcher is on the screen. Hako starts with it hidden.
  const [visible, setVisible] = useState(false);
  // Whether the input says that its list is open.
  const [expanded, setExpanded] = useState(false);
  const [open, setOpen] = useState<Open>();
  const rootRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const { listRef, see } = useScrolled(results, setResults, showing);
  // The query the latest search asked about, read when the items change.
  const queryRef = useRef("");
  // The latest answer for an empty input, put back at once each time the
  // launcher is hidden, so that no row of the text it was hidden with is left.
  const emptyAnswer = useRef(NO_ANSWER);
  // Counts the searches, so that an answer to an older one is dropped.
  const searchCount = useRef(0);
  // The item Rust was asked for the actions of, until it answers or something else
  // was done meanwhile.
  const asking = useRef<Hit>(undefined);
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

      void searchItems(text).then((answer) => {
        if (asked !== searchCount.current) return;
        if (text === "") emptyAnswer.current = answer;
        see();
        setResults((current) => answered(current, text, answer));
      });
    },
    [see],
  );

  // Empties the input, and lists every item at once with the list for an empty
  // input it had last, until the new one comes.
  const empty = useCallback(() => {
    asking.current = undefined;
    setOpen(undefined);
    setQuery("");
    setResults(fresh("", emptyAnswer.current));
    search("");
    settle();
  }, [search, settle]);
  useImperativeHandle(ref, () => ({ empty }), [empty]);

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
  const count = results.hits.length;
  const actionCount = open && Math.max(open.actions.length, 1);
  useLayoutEffect(() => {
    const root = rootRef.current;
    if (!root || !showing) return;
    const height = Math.ceil(root.getBoundingClientRect().height);
    if (height === windowHeight.current) return;

    windowHeight.current = height;
    if (shown.current) sized.current = resizeLauncher(height);
  }, [count, actionCount, showing]);

  useLayoutEffect(() => {
    shown.current = showing;
  }, [showing]);

  // The keyboard is in the input again once the page turned back to this screen, and
  // once the actions closed.
  const hasKeyboard = showing && !open;
  useLayoutEffect(() => {
    if (hasKeyboard) inputRef.current?.focus();
  }, [hasKeyboard]);

  // Opens an item: the selected one on Enter, the one in a row clicked.
  function run(hit: Hit) {
    void runItem(hit.id);
  }

  async function openActions(hit: Hit) {
    asking.current = hit;
    setResults((current) => ({ ...current, picked: true }));
    const actions = await itemActions(hit.id);
    if (asking.current !== hit) return;
    asking.current = undefined;
    setOpen({ hit, actions });
  }

  const close = useCallback(() => setOpen(undefined), []);

  // Rust hides the launcher, which closes the actions.
  function act(action: ItemAction) {
    if (open) void actOnItem(open.hit.id, action);
  }

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    // The keys are in charge now, and only the selected row is lit, even while
    // an input method composes.
    settle();

    if (isComposing(event.nativeEvent)) return;

    if (event.key === "Escape") {
      event.preventDefault();
      void hideLauncher();
      return;
    }

    const step = selectionStep(event);
    const opens = isPressed(event, OPEN_ACTIONS);

    // These are meant for the actions, which are about to open.
    if (asking.current && (event.key === "Enter" || opens || step !== 0)) {
      event.preventDefault();
      return;
    }

    if (event.key === "Enter") {
      const hit = selectedHit(results);
      if (!hit) return;
      event.preventDefault();
      run(hit);
      return;
    }

    if (opens) {
      event.preventDefault();
      const hit = selectedHit(results);
      if (hit && !event.repeat) void openActions(hit);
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
  const selected = selectedHit(results);
  const pointedAt = visible ? selected : undefined;

  // The app is gone from the list.
  if (open && open.hit.id !== selected?.id) setOpen(undefined);

  usePointAt(inputRef, pointedAt && rowId(pointedAt));

  return (
    <div
      ref={rootRef}
      className="launcher"
      hidden={!showing}
      data-pointer={pointerMoved ? "" : undefined}
      data-actions={open ? "" : undefined}
      style={{ "--actions": actionCount } as CSSProperties}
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
          asking.current = undefined;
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
        <Listbox
          id={LIST_ID}
          label="候補"
          visible={visible}
          view={results.view}
          listRef={listRef}
          onScroll={() => see()}
          row={(index) => {
            const hit = results.hits[index];
            return { id: rowId(hit), onClick: () => run(hit), content: <Item hit={hit} /> };
          }}
        />
      )}
      {open && (
        <Actions
          actions={open.actions.map((action) => ({ ...ACTIONS[action], run: () => act(action) }))}
          onBack={close}
          onClose={close}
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
      <img className="hit-icon" src={hit.icon} alt="" draggable={false} />
      <span className="hit-name">{hit.name}</span>
    </>
  );
}

// The id of an item's row in the page. An id can hold no space.
function rowId(hit: Hit): string {
  return `hit-${encodeURIComponent(hit.id)}`;
}

export default Launcher;
