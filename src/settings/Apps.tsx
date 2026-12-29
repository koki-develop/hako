import { type KeyboardEvent, useId, useLayoutEffect, useRef, useState } from "react";

import { isComposing, selectionStep } from "../shared/keys/keys";
import { type AppId, type Hotkeys, removeHotkeyOf } from "../shared/page/backend";
import { usePointAt } from "../shared/page/usePointAt";
import { SearchField } from "../shared/ui/SearchField";
import { AppHotkeyRow, type AppHotkeyRowHandle, GoneAppRow } from "./AppHotkeyRow";
import type { AppRow } from "./backend";
import type { CategoryProps } from "./categories";
import { Group, Page } from "./parts";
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
  const listId = useId();

  const rows = shown?.rows ?? [];
  const selected = shown?.query.trim() ? selectedIndex() : undefined;
  const pointedAt = selected === undefined ? undefined : rows[selected];
  usePointAt(search, pointedAt && rowId(pointedAt));

  // As something is typed or another row is selected, that row comes into sight, or
  // the top with none. Rows that come or go scroll nothing else.
  const found = shown?.query;
  const selectedId = pointedAt?.id;
  useLayoutEffect(() => {
    if (found === undefined) return;
    const row = selectedId === undefined ? ".app" : ".app[data-selected=true]";
    scrollTo(list.current?.querySelector(row));
  }, [found, selectedId]);

  // The one with the closest name, until the arrows go to another.
  function selectedIndex() {
    const index = rows.findIndex(({ id }) => id === arrowed);
    return index < 0 ? rows.findIndex(({ id }) => id === shown?.closest) : index;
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
      if (!event.repeat) void chooseSelected();
      return;
    }
    const step = selectionStep(event);
    if (step === 0) return;
    // Otherwise the input would move its cursor as well.
    event.preventDefault();
    const next = rows[Math.min(Math.max(selected + step, 0), rows.length - 1)];
    if (next) setArrowed(next.id);
  }

  // The search has the keyboard again then, for the next app.
  async function chooseSelected() {
    if (!selectedRow.current) return;
    const how = await selectedRow.current.choose();
    if (how === "left") return;
    search.current?.focus();
    search.current?.select();
  }

  async function handleEnded(hotkeys: Hotkeys) {
    hotkeysChosen(hotkeys);
    await update();
  }

  async function remove(id: AppId) {
    await removeHotkeyOf(id).catch(() => {});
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
          autoFocus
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

// An id can hold no space, which the place of an app can.
function rowId({ id }: AppRow): string {
  return `row-${encodeURIComponent(id)}`;
}

// Scrolls as little as shows all of the row.
function scrollTo(row: Element | null | undefined) {
  row?.scrollIntoView({ block: "nearest" });
}
