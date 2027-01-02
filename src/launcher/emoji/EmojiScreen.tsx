import { type KeyboardEvent, useCallback, useEffect, useRef, useState } from "react";

import { isComposing, selectionStep, sideStep } from "../../shared/keys/keys";
import { ENTER, type Shortcut } from "../../shared/keys/shortcuts";
import { usePointAt } from "../../shared/page/usePointAt";
import type { Action } from "../ActionRow";
import { Actions } from "../Actions";
import { ActionsPlace } from "../ActionsPlace";
import { Back } from "../Back";
import { type Emoji, type EmojiSection, searchEmoji, type TakeHow, takeEmoji } from "../backend";
import { Footer } from "../Footer";
import { isModifier, isPressed, OPEN_ACTIONS, WITH_COMMAND } from "../keys";
import { COPY, PASTE } from "../matching";
import { SearchInput } from "../SearchInput";
import { useAnnounce } from "../useAnnounce";
import { useKeepFocus } from "../useKeepFocus";
import { usePointerMoved } from "../usePointerMoved";
import { useScrolled } from "../useScrolled";
import { useTaking } from "../useTaking";
import { EmojiGrid } from "./EmojiGrid";
import { PAGE, seen, type Step } from "./grid";
import { cellId, fresh, type Listed, selectedOf } from "./listed";

import "./style.css";

const LABEL = "絵文字と記号";
const GRID_ID = "emoji";
const NOTHING = "見つかりません";
// What takes the selected one, in the order the actions list it.
const TAKES: { how: TakeHow; name: string; also: string[]; shortcut: Shortcut }[] = [
  { how: "paste", name: "貼り付け", also: PASTE, shortcut: ENTER },
  { how: "copy", name: "コピー", also: COPY, shortcut: WITH_COMMAND },
];

type Props = {
  // What is listed with nothing typed.
  first: EmojiSection[];
  // Whether the launcher is on the screen.
  visible: boolean;
  // What Escape does, which is up to where the user came from.
  onEscape: () => void;
  // Whether that is back to the items, which a button does then too.
  back: boolean;
};

// The emoji and the symbols: those that what is typed finds, or all of them. Nothing of what
// was typed stays in the page once it turns away, as this is then taken out of it.
export function EmojiScreen({ first, visible, onEscape, back }: Props) {
  const [query, setQuery] = useState("");
  const [composing, setComposing] = useState(false);
  const [listed, setListed] = useState<Listed>(() => fresh(first));
  const [open, setOpen] = useState<Emoji>();
  const inputRef = useRef<HTMLInputElement>(null);
  const { listRef, see } = useScrolled(listed, setListed, seen<Listed>);
  const { pointerMoved, settle } = usePointerMoved();
  const { take, stop } = useTaking();
  // Counts the searches, so that an answer to an older one is dropped.
  const searchCount = useRef(0);

  // While an input method composes, what is typed can be a word and a letter of the next one,
  // as おいw on the way to おいわい. What was found stays when that finds nothing.
  async function search(text: string, isWhole: boolean) {
    const asked = ++searchCount.current;
    const sections = await searchEmoji(text);
    if (asked !== searchCount.current || (sections.length === 0 && !isWhole)) return;
    setListed(fresh(sections));
  }

  useEffect(() => {
    if (visible) inputRef.current?.focus();
  }, [visible]);

  useKeepFocus(true);

  const selected = selectedOf(listed);

  const close = useCallback(() => {
    setOpen(undefined);
    inputRef.current?.focus();
  }, []);

  function takeOne({ text }: Emoji, how: TakeHow) {
    void take(() => takeEmoji(text, how));
  }

  function actionsOf(emoji: Emoji): Action[] {
    return TAKES.map(({ how, ...action }) => ({
      ...action,
      run: () => {
        close();
        takeOne(emoji, how);
      },
    }));
  }

  function toggleActions() {
    stop();
    if (open) close();
    else if (selected) setOpen(selected.emoji);
  }

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    settle();
    if (isComposing(event.nativeEvent)) return;

    const pressed = TAKES.find(({ shortcut }) => isPressed(event, shortcut));
    if (pressed) {
      event.preventDefault();
      // Held down, it is still that of the row that opened this screen.
      if (!event.repeat && selected) takeOne(selected.emoji, pressed.how);
      return;
    }
    if (event.key !== "Enter" && !isModifier(event)) stop();

    if (event.key === "Escape") {
      event.preventDefault();
      // Held down, it is not for the screen that takes the place of this one.
      if (!event.repeat) onEscape();
      return;
    }

    if (isPressed(event, OPEN_ACTIONS)) {
      event.preventDefault();
      if (!event.repeat) toggleActions();
      return;
    }

    const step = stepOf(event);
    if (!step) return;
    event.preventDefault();
    see(step);
  }

  const isNothing = listed.view.layout.count === 0;
  usePointAt(inputRef, visible && selected ? cellId(selected.heading, selected.emoji) : undefined);
  useAnnounce(visible && !composing && isNothing ? NOTHING : undefined, query);

  return (
    <div
      className="launcher emoji"
      data-pointer={pointerMoved ? "" : undefined}
      data-actions={open && "over"}
    >
      {back && <Back visible={visible} onClick={onEscape} />}
      <SearchInput
        ref={inputRef}
        label={LABEL}
        popup="grid"
        expanded={visible && !isNothing}
        list={isNothing ? undefined : GRID_ID}
        value={query}
        onType={(text) => {
          stop();
          setQuery(text);
          void search(text, !composing);
        }}
        onCompositionStart={() => setComposing(true)}
        onCompositionEnd={({ currentTarget }) => {
          setComposing(false);
          void search(currentTarget.value, true);
        }}
        onKeyDown={handleKeyDown}
      />
      <div className="emoji-body" aria-hidden={!visible}>
        {isNothing ? (
          <p className="nothing">{NOTHING}</p>
        ) : (
          <EmojiGrid
            id={GRID_ID}
            label={LABEL}
            visible={visible}
            {...listed}
            listRef={listRef}
            onScroll={() => see()}
            onClick={(emoji, index) => {
              stop();
              see({ by: index - listed.view.selected });
              takeOne(emoji, "paste");
            }}
          />
        )}
        {selected && (
          <Footer
            visible={visible}
            enter={{ name: TAKES[0].name, run: () => takeOne(selected.emoji, TAKES[0].how) }}
            actions={{ open: open !== undefined, toggle: toggleActions }}
          >
            <span className="emoji-name">{selected.emoji.name}</span>
          </Footer>
        )}
        {open && (
          <ActionsPlace>
            <Actions actions={actionsOf(open)} onClose={close} />
          </ActionsPlace>
        )}
      </div>
    </div>
  );
}

function stepOf(event: KeyboardEvent): Step | undefined {
  if (event.key === "PageDown") return { by: PAGE, rows: true };
  if (event.key === "PageUp") return { by: -PAGE, rows: true };
  const rows = selectionStep(event);
  if (rows !== 0) return { by: rows, rows: true };
  const by = sideStep(event);
  return by === 0 ? undefined : { by };
}
