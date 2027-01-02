import { type KeyboardEvent, type RefObject, useLayoutEffect, useRef, useState } from "react";

import { isComposing, selectionStep } from "../../shared/keys/keys";
import { ENTER, ESCAPE } from "../../shared/keys/shortcuts";
import { usePointAt } from "../../shared/page/usePointAt";
import { Spinner } from "../../shared/ui/Spinner";
import type { Action } from "../ActionRow";
import { Actions } from "../Actions";
import { ActionsPlace } from "../ActionsPlace";
import { Back } from "../Back";
import type { Came, ExtensionAction, OpenedExtension } from "../backend";
import { Footer } from "../Footer";
import { isPressed, OPEN_ACTIONS } from "../keys";
import { placeOfActions, seen } from "../list";
import { Listbox } from "../Listbox";
import { NothingFound } from "../NothingFound";
import { useCovered } from "../useCovered";
import { useKeepFocus } from "../useKeepFocus";
import { usePointerMoved } from "../usePointerMoved";
import { useScrolled } from "../useScrolled";
import type { WindowSize } from "../windowSize";
import { type Level, rowsOf, saidOf, selectedRow } from "./answers";
import type { Listed } from "./answers";
import { Field } from "./Field";
import { Row } from "./Row";
import { useListed } from "./useListed";
import { useRowActions } from "./useRowActions";
import { useSized } from "./useSized";
import { useSlow } from "./useSlow";

type Props = {
  // Tells the list and its rows apart from those of the others in the page.
  id: string;
  extension: OpenedExtension;
  level: Level;
  // Whether no other list is over it.
  showing: boolean;
  // Whether the launcher is on the screen.
  visible: boolean;
  // The size the window has.
  size: RefObject<WindowSize>;
  search: (run: string[] | null, text: string) => Promise<Came>;
  // Has Rust stop the search that is on its way.
  stop: () => void;
  // Runs what an action says, unless another does, and whether one does.
  run: (script: string[]) => Promise<Came> | undefined;
  isActing: boolean;
  // What an action ran has nothing to show.
  onDone: () => void;
  // What an action ran has a list to show.
  onOpened: (level: Level) => void;
  onBack: () => void;
};

// A list of an extension: what its script answers to what is typed. The list before stays until
// the answer comes. When a script fails, what it says stands in the place of the list. The input
// is a combobox, as the launcher's is.
export function ExtensionList({ id, extension, level, showing, visible, ...props }: Props) {
  const { size, search, stop, run, isActing, onDone, onOpened, onBack } = props;
  const [query, setQuery] = useState("");
  const { listed, setListed, askFor, hold, drop, showInstead, compose, isAsking } = useListed(
    level,
    search,
    stop,
  );
  const rootRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const { listRef, see } = useScrolled(listed, setListed, seen<Listed>, showing);
  const { pointerMoved, settle } = usePointerMoved();

  const selected = selectedRow(listed);
  const { actions, open, act, enter, toggle, close, leave } = useRowActions({
    name: extension.name,
    selected,
    run,
    onCame: (script, next) => {
      if (next.came === "nothing") onDone();
      else if (next.came === "screen") onOpened({ run: script, came: next, onLeft: hold() });
      else showInstead(next);
    },
  });
  const { covered, read: uncovered } = useCovered(visible, leave);
  const isSlow = useSlow(isAsking || isActing);

  const rows = rowsOf(listed.came);
  const count = rows.length;
  const said = saidOf(listed);
  // Whether assistive technology is told of what it shows.
  const read = uncovered && showing;
  const fit = useSized(rootRef, size, showing, { count, open, said });

  useKeepFocus(showing);
  const hasKeyboard = read && !open;
  useLayoutEffect(() => {
    if (hasKeyboard) inputRef.current?.focus();
  }, [hasKeyboard]);

  function goBack() {
    drop();
    onBack();
  }

  function type(text: string) {
    leave();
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
  const listedAs = (action: ExtensionAction, index: number): Action => ({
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
        onCompose={compose}
        onKeyDown={handleKeyDown}
      />
      {isSlow && (
        <span className="busy">
          <Spinner />
        </span>
      )}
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
            onClick: () => {
              see(index - listed.view.selected);
              rows[index].actions.slice(0, 1).forEach(act);
            },
            content: <Row row={rows[index]} />,
          })}
        />
      )}
      <NothingFound shown={visible && showing && said !== undefined} typed={query} text={said} />
      <Keys
        shown={count > 0 || said !== undefined}
        actions={actions}
        visible={read}
        open={open !== undefined}
        onEnter={enter}
        onToggle={toggle}
      />
      {open && (
        <ActionsPlace>
          <Actions actions={open.actions.map(listedAs)} onClose={close} onResize={fit} />
        </ActionsPlace>
      )}
    </div>
  );
}

type KeysProps = {
  // Whether there is something above them.
  shown: boolean;
  // What can be done with the selected row.
  actions: ExtensionAction[];
  visible: boolean;
  // Whether the list of them is open.
  open: boolean;
  onEnter: () => void;
  onToggle: () => void;
};

// The keys at the bottom. A row with one action has nothing more to list, and one can have none.
function Keys({ shown, actions, visible, open, onEnter, onToggle }: KeysProps) {
  if (!shown) return null;
  return (
    <Footer
      visible={visible}
      enter={actions.length > 0 ? { name: actions[0].name, run: onEnter } : undefined}
      actions={actions.length > 1 ? { open, toggle: onToggle } : undefined}
    />
  );
}
