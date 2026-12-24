import { type MouseEvent, useEffect, useEffectEvent, useRef, useState } from "react";

import { isComposing } from "../keys";
import { Question } from "../Question";
import { sentence } from "./asks";
import type { Row } from "./backend";
import { keepKeyboard } from "./keyboard";
import { BotMark, PlusMark, Spinner } from "./marks";
import { plain } from "./markup";
import { Menu } from "./Menu";
import { NameField } from "./NameField";

// How much room a menu needs at the pointer.
const MENU = { width: 158, height: 95 };

function says({ asks, last }: Row): string {
  return asks ? sentence(asks) : plain(last ?? "");
}

type SidebarProps = {
  rows: Row[];
  open: string | null;
  // Whether the user makes a Bot just now.
  making: boolean;
  onOpen: (id: string) => void;
  onMake: () => void;
  onRename: (id: string, name: string) => void;
  onDelete: (id: string) => void;
  // Gives the keyboard back to what the user writes in.
  onLeave: () => void;
};

export function Sidebar(props: SidebarProps) {
  const { rows, open, making, onOpen, onMake, onRename, onDelete, onLeave } = props;
  const [menu, setMenu] = useState<{
    id: string;
    byKey: boolean;
    left: number;
    top: number;
  } | null>(null);
  const [renamed, setRenamed] = useState<string | null>(null);
  const [asked, setAsked] = useState<string | null>(null);
  const deleted = rows.find(({ id }) => id === asked);

  const onMenu = (event: MouseEvent, id: string) =>
    setMenu({
      id,
      // As VoiceOver opens it.
      byKey: event.button !== 2 && !event.ctrlKey,
      left: Math.min(event.clientX, window.innerWidth - MENU.width),
      top: Math.min(event.clientY, window.innerHeight - MENU.height),
    });

  return (
    <aside data-tauri-drag-region>
      <button
        type="button"
        className="new"
        aria-label="Bot を作る"
        aria-pressed={making}
        onMouseDown={keepKeyboard}
        onClick={onMake}
      >
        <PlusMark />
      </button>
      <ul className="bots" aria-label="Bot">
        {rows.map((row) =>
          row.id === renamed ? (
            <li key={row.id} className="bot" data-current={row.id === open}>
              <BotMark mark={row.mark} />
              <Rename
                name={row.name}
                onDone={(name) => {
                  setRenamed(null);
                  if (name !== null) onRename(row.id, name);
                  onLeave();
                }}
              />
            </li>
          ) : (
            <li key={row.id}>
              <button
                type="button"
                className="bot"
                data-unread={row.unread}
                data-menu={row.id === (menu?.id ?? asked)}
                aria-current={row.id === open}
                onClick={() => onOpen(row.id)}
                onContextMenu={(event) => onMenu(event, row.id)}
              >
                <BotMark mark={row.mark} />
                <span className="words">
                  <strong onDoubleClick={() => setRenamed(row.id)}>{row.name}</strong>
                  {says(row) && <small>{says(row)}</small>}
                </span>
                <span className="sign">
                  {row.unread ? (
                    <i className="dot" role="img" aria-label="未読" />
                  ) : (
                    row.atWork && <Spinner label="動作中" />
                  )}
                </span>
              </button>
            </li>
          ),
        )}
      </ul>
      {menu && (
        <Menu
          key={menu.id}
          label="Bot"
          rows={[{ name: "名前を変える" }, { name: "削除…", danger: true }]}
          byKey={menu.byKey}
          place={{ left: menu.left, top: menu.top }}
          onClose={() => {
            setMenu(null);
            onLeave();
          }}
          onChoose={(at) => {
            setMenu(null);
            if (at === 0) setRenamed(menu.id);
            else setAsked(menu.id);
          }}
        />
      )}
      {deleted && (
        <Question
          fact={`「${deleted.name}」を削除しますか？`}
          question={`会話と記憶が消えます。元に戻せません。${
            deleted.workers ? "\n動いているワーカーも止まります。" : ""
          }`}
          action="削除"
          onAct={() => {
            setAsked(null);
            onDelete(deleted.id);
            onLeave();
          }}
          onCancel={() => {
            setAsked(null);
            onLeave();
          }}
        />
      )}
    </aside>
  );
}

type RenameProps = {
  name: string;
  // Gets nothing when the name stays.
  onDone: (name: string | null) => void;
};

function Rename({ name, onDone }: RenameProps) {
  // react-doctor-disable-next-line react-doctor/no-derived-useState
  const [value, setValue] = useState(name);
  const field = useRef<HTMLSpanElement>(null);
  // Going away takes the keyboard from it, which would end it once more.
  const isDone = useRef(false);
  const end = (name: string | null) => {
    if (isDone.current) return;
    isDone.current = true;
    onDone(name);
  };
  // Also where it takes the keyboard from nothing, as where the window is moved.
  const onPress = useEffectEvent(() => end(value));
  useEffect(() => {
    const input = field.current!.querySelector("input")!;
    input.focus();
    input.select();
    const listener = ({ target }: globalThis.MouseEvent) => {
      if (target !== input) onPress();
    };
    document.addEventListener("mousedown", listener, true);
    return () => document.removeEventListener("mousedown", listener, true);
  }, []);
  return (
    <span ref={field} className="rename">
      <NameField
        value={value}
        onValue={setValue}
        onBlur={({ target }) => {
          // It keeps the keyboard when another app comes to the front.
          if (document.activeElement !== target) end(value);
        }}
        onKeyDown={(event) => {
          if (isComposing(event.nativeEvent)) return;
          if (event.key === "Enter") end(value);
          else if (event.key === "Escape") end(null);
          else return;
          event.preventDefault();
        }}
      />
    </span>
  );
}
