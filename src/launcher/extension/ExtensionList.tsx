import {
  type KeyboardEvent,
  type RefObject,
  useCallback,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { isComposing, selectionStep } from "../../keys";
import { usePointAt } from "../../usePointAt";
import { type Action, Actions } from "../Actions";
import { Back } from "../Back";
import type { Came, ExtensionAction, OpenedExtension } from "../backend";
import { Footer } from "../Footer";
import { ENTER, ESCAPE, isPressed, OPEN_ACTIONS } from "../keys";
import { placeOfActions } from "../list";
import { Listbox } from "../Listbox";
import { NothingFound } from "../NothingFound";
import { useCovered } from "../useCovered";
import { useKeepFocus } from "../useKeepFocus";
import { usePointerMoved } from "../usePointerMoved";
import { useScrolled } from "../useScrolled";
import type { WindowSize } from "../windowSize";
import { answered, fresh, rowsOf, saidOf, selectedRow } from "./answers";
import { Field } from "./Field";
import { Row } from "./Row";
import { Spinner } from "./Spinner";
import { useAsking } from "./useAsking";
import { useRowActions } from "./useRowActions";
import { useSized } from "./useSized";
import { useSlow } from "./useSlow";

type Props = {
  // Tells the list and its rows apart from those of the others in the page.
  id: string;
  extension: OpenedExtension;
  // What it shows first, or the promise of that.
  came: Came | undefined;
  coming: Promise<Came> | undefined;
  // Whether no other list is over it.
  showing: boolean;
  // Whether the launcher is on the screen.
  visible: boolean;
  // The size the window has.
  size: RefObject<WindowSize | undefined>;
  search: (text: string) => Promise<Came>;
  // Has Rust stop the search that is on its way.
  stop: () => void;
  run: (script: string[]) => Promise<Came>;
  // What an action ran has a list to show.
  onOpened: (script: string[], came: Came) => void;
  onBack: () => void;
};

// A list of an extension: what its script answers to what is typed. The list before stays until
// the answer comes. When a script fails, what it says stands in the place of the list. The input
// is a combobox, as the launcher's is.
export function ExtensionList({ id, extension, came, coming, showing, visible, ...props }: Props) {
  const { size, search, stop, run, onOpened, onBack } = props;
  const [query, setQuery] = useState("");
  // Whether an input method is composing what is typed.
  const [composing, setComposing] = useState(false);
  const [listed, setListed] = useState(() => fresh(came));
  const rootRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const { listRef, see } = useScrolled(listed, setListed, showing);
  const { pointerMoved, settle } = usePointerMoved();

  const show = useCallback((next: Came) => setListed((current) => answered(current, next)), []);
  const { askFor, drop, isAsking } = useAsking({ coming, search, stop, onCame: show });
  const selected = selectedRow(listed);
  const { actions, open, isActing, act, enter, toggle, close } = useRowActions({
    name: extension.name,
    selected,
    run,
    onCame: (script, next) => {
      if (next.came === "screen") {
        onOpened(script, next);
        return;
      }
      drop();
      show(next);
    },
  });
  const { covered, read: uncovered } = useCovered(visible, close);
  const isSlow = useSlow(isAsking || isActing);

  const rows = rowsOf(listed.came);
  const count = rows.length;
  const said = saidOf(listed.came, composing);
  // Whether assistive technology is told of what it shows.
  const read = uncovered && showing;
  useSized(rootRef, size, showing, { count, open, said });

  useKeepFocus(inputRef, showing);
  const hasKeyboard = read && !open;
  useLayoutEffect(() => {
    if (hasKeyboard) inputRef.current?.focus();
  }, [hasKeyboard]);

  function goBack() {
    drop();
    onBack();
  }

  function type(text: string) {
    setQuery(text);
    askFor(text);
  }

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    settle();
    if (isComposing(event.nativeEvent)) return;

    const does = [
      { key: ESCAPE, does: goBack },
      { key: ENTER, does: enter },
      { key: OPEN_ACTIONS, does: toggle },
    ].find(({ key }) => isPressed(event, key));
    const step = selectionStep(event);
    if (!does && step === 0) return;
    event.preventDefault();
    if (step !== 0) see(step);
    // Held down, a key does what it does once: it is not for what takes the place of this.
    else if (!event.repeat) does?.does();
  }

  // As the actions list one: the first is what Enter does.
  const menuItem = (action: ExtensionAction, index: number): Action => ({
    name: action.name,
    shortcut: index === 0 ? ENTER : undefined,
    run: () => act(action),
  });

  const listId = `${id}-rows`;
  const rowId = (index: number) => `${id}-${listed.number}-${index}`;
  usePointAt(inputRef, read && selected ? rowId(listed.view.selected) : undefined);

  return (
    <div
      ref={rootRef}
      className="launcher extension"
      hidden={!showing}
      data-covered={covered}
      data-pointer={pointerMoved ? "" : undefined}
      data-actions={open && placeOfActions(listed.view)}
    >
      <Back visible={read} onClick={goBack} />
      <Field
        ref={inputRef}
        title={extension.title}
        listId={count > 0 ? listId : undefined}
        visible={read}
        covered={covered}
        text={query}
        onType={type}
        onCompose={setComposing}
        onKeyDown={handleKeyDown}
      />
      {isSlow && <Spinner />}
      {count > 0 && (
        <Listbox
          id={listId}
          label="候補"
          visible={read}
          view={listed.view}
          listRef={listRef}
          onScroll={() => see()}
          row={(index) => ({
            id: rowId(index),
            onClick: () => rows[index].actions.slice(0, 1).forEach(act),
            content: <Row row={rows[index]} />,
          })}
        />
      )}
      <NothingFound shown={read && said !== undefined} typed={query} text={said} />
      {(count > 0 || said !== undefined) && (
        <Keys
          actions={actions}
          visible={read}
          open={open !== undefined}
          onEnter={enter}
          onToggle={toggle}
        />
      )}
      {open && <Actions actions={open.actions.map(menuItem)} onBack={close} onClose={close} />}
    </div>
  );
}

type KeysProps = {
  // What can be done with the selected row.
  actions: ExtensionAction[];
  visible: boolean;
  // Whether the list of them is open.
  open: boolean;
  onEnter: () => void;
  onToggle: () => void;
};

// The keys at the bottom. A row with one action has nothing more to list, and one can have none.
function Keys({ actions, visible, open, onEnter, onToggle }: KeysProps) {
  return (
    <Footer
      visible={visible}
      enter={actions.length > 0 ? { name: actions[0].name, run: onEnter } : undefined}
      actions={actions.length > 1 ? { open, toggle: onToggle } : undefined}
    />
  );
}
