import type { CSSProperties, RefObject } from "react";

import type { Emoji, EmojiHeading, EmojiSection } from "../backend";
import {
  COLUMNS,
  drawn,
  FADE,
  hasMore,
  HEADING_HEIGHT,
  LIST_HEIGHT,
  ROW_HEIGHT,
  type View,
} from "./grid";
import { cellId } from "./listed";

const HEADINGS: Record<EmojiHeading, string> = {
  used: "よく使う",
  emoji: "絵文字",
  people: "スマイリーと人々",
  nature: "動物と自然",
  food: "食べ物と飲み物",
  travel: "旅行と場所",
  activities: "アクティビティ",
  objects: "物",
  marks: "マーク",
  flags: "旗",
  symbols: "記号",
};

// The sizes the grid is drawn with, which its scrolling is worked out with.
const SIZES = {
  "--columns": COLUMNS,
  "--list-height": `${LIST_HEIGHT}px`,
  "--row-height": `${ROW_HEIGHT}px`,
  "--heading-height": `${HEADING_HEIGHT}px`,
  "--fade": `${FADE}px`,
} as CSSProperties;

// Has a symbol that macOS could draw as an emoji be drawn as a letter.
const AS_A_LETTER = "\u{fe0e}";

type Props = {
  id: string;
  label: string;
  // Whether assistive technology is told of it.
  visible: boolean;
  sections: EmojiSection[];
  view: View;
  listRef: RefObject<HTMLDivElement | null>;
  onScroll: () => void;
  onClick: (emoji: Emoji, index: number) => void;
};

// The emoji under their headings, with the selected one. Only the rows near the window and
// the selected one are drawn, each where it is in the whole.
export function EmojiGrid({
  id,
  label,
  visible,
  sections,
  view,
  listRef,
  onScroll,
  onClick,
}: Props) {
  const rows = drawn(view);
  return (
    <div
      ref={listRef}
      className="emoji-list"
      aria-hidden={!visible}
      data-more={hasMore(view) ? "" : undefined}
      style={SIZES}
      onScroll={onScroll}
    >
      <div
        id={id}
        className="emoji-grid"
        role="grid"
        aria-label={label}
        aria-rowcount={view.layout.rows.length}
        aria-colcount={COLUMNS}
        style={{ height: view.layout.height }}
      >
        {sections.map(({ heading, emoji }, group) => {
          const own = rows.filter((row) => row.group === group);
          if (own.length === 0) return null;
          return (
            <div
              key={heading ?? ""}
              role="rowgroup"
              aria-label={heading ? HEADINGS[heading] : undefined}
            >
              {heading && own[0].at === 0 && (
                <p className="emoji-heading" style={{ top: own[0].shown }} aria-hidden="true">
                  {HEADINGS[heading]}
                </p>
              )}
              {own.map((row) => (
                <div
                  key={row.from}
                  className="emoji-row"
                  role="row"
                  aria-rowindex={view.layout.rows.indexOf(row) + 1}
                  style={{ top: row.top }}
                >
                  {emoji.slice(row.at, row.at + row.count).map((one, column) => {
                    const index = row.from + column;
                    return (
                      <div
                        key={one.text}
                        id={cellId(heading, one)}
                        className="emoji-cell"
                        role="gridcell"
                        aria-label={one.name}
                        aria-colindex={column + 1}
                        aria-selected={index === view.selected}
                        data-symbol={one.symbol ? "" : undefined}
                        onClick={() => onClick(one, index)}
                      >
                        {one.symbol ? one.text + AS_A_LETTER : one.text}
                      </div>
                    );
                  })}
                </div>
              ))}
            </div>
          );
        })}
      </div>
    </div>
  );
}
