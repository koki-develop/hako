import { type KeyboardEvent, useId, useLayoutEffect, useRef, useState } from "react";

import type { AppId, Hotkeys, How } from "../backend";
import { isComposing, selectionStep } from "../keys";
import { usePointAt } from "../usePointAt";
import { AppHotkeyRow, type AppHotkeyRowHandle, GoneAppRow } from "./AppHotkeyRow";
import { type AppRow, removeAppHotkey } from "./backend";
import type { CategoryProps } from "./categories";
import { Group, Page } from "./parts";
import { SearchField } from "./SearchField";
import { useAppRows } from "./useAppRows";

// Every app, each with the hotkey that brings it to the front. The keyboard is in the
// search, from where the arrows select a row and Return chooses the hotkey of it.
export default function Apps({ name, hotkeysChosen }: CategoryProps) {
  const { shown, find, update } = useAppRows();
  const [query, setQuery] = useState("");
  // The row the arrows went to since something was typed.
  const [arrowed, setArrowed] = useState<AppId>();
  const search = useRef<HTMLInputElement>(null);
  const selectedRow = useRef<AppHotkeyRowHandle>(null);
  const list = useRef<HTMLDivElement>(null);
  // Whether the hotkey is chosen from the search, which has the keyboard again then.
  const fromSearch = useRef(false);
  const listId = useId();

  const rows = shown?.rows ?? [];
  const selected = shown?.query.trim() ? Math.max(rows.findIndex(isArrowed), 0) : undefined;
  const pointedAt = selected === undefined ? undefined : rows[selected];
  usePointAt(search, pointedAt && rowId(pointedAt));

  // The rows start over from the top as something is typed. Rows that come or go
  // scroll nothing.
  const found = shown?.query;
  useLayoutEffect(() => {
    if (found !== undefined) scrollTo(list.current?.querySelector(".app"));
  }, [found]);

  function isArrowed({ id }: AppRow) {
    return id === arrowed;
  }

  function type(typed: string) {
    setQuery(typed);
    setArrowed(undefined);
    void find(typed);
  }

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    // The input method has the keys while it composes, Return too.
    if (isComposing(event.nativeEvent)) return;
    if (event.key === "Escape" && query) {
      type("");
      return;
    }
    if (selected === undefined) return;
    if (event.key === "Enter") {
      // Pressed here, it would press the row as well, which has the keyboard by then.
      event.preventDefault();
      if (event.repeat || !selectedRow.current) return;
      fromSearch.current = true;
      selectedRow.current.choose();
      return;
    }
    const step = selectionStep(event);
    if (step === 0) return;
    // Otherwise the input would move its cursor as well.
    event.preventDefault();
    const next = rows[Math.min(Math.max(selected + step, 0), rows.length - 1)];
    if (!next) return;
    setArrowed(next.id);
    scrollTo(document.getElementById(rowId(next)));
  }

  async function handleEnded(hotkeys: Hotkeys, how: How) {
    const returns = fromSearch.current && how !== "left";
    fromSearch.current = false;
    hotkeysChosen(hotkeys);
    await update();
    if (!returns) return;
    search.current?.focus();
    search.current?.select();
  }

  async function remove(id: AppId) {
    await removeAppHotkey(id).catch(() => {});
    await update();
    // The button pressed is gone with its row.
    search.current?.focus();
  }

  return (
    <Page
      name={name}
      beside={
        <SearchField
          ref={search}
          value={query}
          onChange={type}
          onKeyDown={handleKeyDown}
          list={listId}
        />
      }
    >
      {rows.length > 0 && (
        <div ref={list} id={listId} role="group" aria-label={name}>
          <Group heading="ホットキー">
            {rows.map((app, index) => {
              const row = { app, id: rowId(app), selected: index === selected };
              return app.icon === null ? (
                <GoneAppRow key={app.id} {...row} onRemove={() => void remove(app.id)} />
              ) : (
                <AppHotkeyRow
                  key={app.id}
                  {...row}
                  ref={index === selected ? selectedRow : undefined}
                  onEnded={handleEnded}
                />
              );
            })}
          </Group>
        </div>
      )}
      {/* Always there, as assistive technology tells of what comes into one that is. */}
      <div role="status">
        {shown?.complete && rows.length === 0 && <p className="nothing-found">見つかりません</p>}
      </div>
    </Page>
  );
}

function rowId({ id }: AppRow): string {
  return `row-${id}`;
}

// Scrolls as little as shows all of the row.
function scrollTo(row: Element | null | undefined) {
  row?.scrollIntoView({ block: "nearest" });
}
