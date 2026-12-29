import { useEffect, useReducer, useRef } from "react";

import { loaded } from "../shared/page/loaded";
import { onSwitcher, switcherDrawn, switcherReady, switchTo, type Tile } from "./backend";
import { next } from "./list";

// How long the page waits for the pictures it was given before it says it has drawn. They are in
// the memory of Hako, and the list is not to wait for one that is not.
const PICTURE_WAIT_MS = 100;

// The windows to choose from. Rust says which there are, where each is and which is chosen, and
// hears the keys: the page only draws.
export function Switcher() {
  const [list, hear] = useReducer(next, null);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const listening = onSwitcher(hear);
    void listening.then(() => switcherReady());
    return () => void listening.then((stop) => stop());
  }, []);

  const round = list?.round;
  useEffect(() => {
    if (round === undefined) return;
    // Assistive technology follows the choice from there. A click beside the windows takes it away.
    box.current?.focus();
    let over = false;
    const images = Array.from(box.current?.querySelectorAll("img") ?? []);
    void loaded(images, PICTURE_WAIT_MS).then(() => {
      requestAnimationFrame(() =>
        requestAnimationFrame(() => {
          if (!over) void switcherDrawn(round);
        }),
      );
    });
    return () => {
      over = true;
    };
  }, [round]);

  // WebKit tells assistive technology of a list only where its windows are right in it.
  return (
    <div className="windows">
      <div
        ref={box}
        className="rows"
        role="listbox"
        aria-label="ウィンドウ"
        aria-orientation="horizontal"
        aria-activedescendant={list ? tileId(list.chosen) : undefined}
        tabIndex={0}
        style={list ? { transform: `translateY(${-list.scrolled}px)` } : undefined}
      >
        {list?.tiles.map((tile) => (
          <Window
            key={tile.id}
            tile={tile}
            roomHeight={list.roomHeight}
            chosen={tile.id === list.chosen}
          />
        ))}
      </div>
    </div>
  );
}

function tileId(id: number): string {
  return `window-${id}`;
}

function Window({ tile, roomHeight, chosen }: { tile: Tile; roomHeight: number; chosen: boolean }) {
  return (
    <div
      id={tileId(tile.id)}
      className="tile"
      role="option"
      aria-label={tile.title === tile.app ? tile.title : `${tile.title}、${tile.app}`}
      aria-selected={chosen}
      style={{ left: tile.left, top: tile.top, width: tile.width }}
      onClick={() => void switchTo(tile.id)}
    >
      <div className="room" style={{ height: roomHeight }}>
        <Picture tile={tile} />
      </div>
      <div className="name">
        <img src={tile.icon} alt="" draggable={false} width={18} height={18} />
        <span>{tile.title}</span>
      </div>
    </div>
  );
}

function Picture({ tile }: { tile: Tile }) {
  const size = { width: tile.pictureWidth, height: tile.pictureHeight };
  if (tile.picture) {
    return <img className="picture" src={tile.picture} alt="" draggable={false} {...size} />;
  }
  return (
    <div className="picture none" style={size}>
      <img src={tile.icon} alt="" draggable={false} width={48} height={48} />
    </div>
  );
}
