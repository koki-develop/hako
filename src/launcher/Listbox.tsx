import type { ReactNode, RefObject } from "react";

import { drawn, type View } from "./list";
import { LIST_SIZES } from "./sizes";

// A row: the id it has in the page, which comes from what it stands for and not
// from its place (a new first row has to be another id, or assistive technology is
// not told that it changed), what a click on it does, and what is in it.
export type Row = { id: string; onClick: () => void; content: ReactNode };

type Props = {
  id: string;
  label: string;
  // Whether assistive technology is told of the list.
  visible: boolean;
  view: View;
  listRef: RefObject<HTMLDivElement | null>;
  onScroll: () => void;
  row: (index: number) => Row;
};

// The list of a screen of the launcher, with its selected row. Only the rows near
// the window and the selected one are drawn. The space around them stands in for
// the rest.
export function Listbox({ id, label, visible, view, listRef, onScroll, row }: Props) {
  const { rows, after } = drawn(view);
  return (
    <div
      ref={listRef}
      className="hits"
      aria-hidden={!visible}
      style={LIST_SIZES}
      onScroll={onScroll}
    >
      <ul
        id={id}
        className="rows"
        role="listbox"
        aria-label={label}
        style={{ paddingBottom: after }}
      >
        {rows.map(({ index, gap }) => {
          const { id: rowId, onClick, content } = row(index);
          return (
            <li
              key={rowId}
              id={rowId}
              className="hit"
              style={{ marginTop: gap }}
              role="option"
              aria-selected={index === view.selected}
              aria-setsize={view.count}
              aria-posinset={index + 1}
              onClick={onClick}
            >
              {content}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
