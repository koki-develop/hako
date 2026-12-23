import { type Ref, useId, useImperativeHandle, useRef } from "react";

import type { Hotkeys, How } from "../backend";
import { useChoosing } from "../useChoosing";
import type { AppRow } from "./backend";
import { CrossButton, HotkeyText, InUseLine } from "./parts";
import { useStopElsewhere } from "./useStopElsewhere";

export type AppHotkeyRowHandle = { choose: () => void };

type AppHotkeyRowProps = {
  app: AppRow;
  // The id of the row in the page.
  id: string;
  selected: boolean;
  onEnded: (hotkeys: Hotkeys, how: How) => Promise<void>;
  ref?: Ref<AppHotkeyRowHandle>;
};

// An app with its hotkey. Pressed anywhere, the row waits for the keys to become it.
export function AppHotkeyRow({ app, id, selected, onEnded, ref }: AppHotkeyRowProps) {
  const { choosing, inUse, start, stop, replace, remove } = useChoosing(app.id, onEnded);
  const row = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const nameId = useId();
  const hotkeyId = useId();
  useStopElsewhere(choosing, stop, (pressed) => row.current!.contains(pressed));

  // WebKit does not focus a button that is clicked, and Tab goes on from here.
  const focusAnd = (act: () => void) => () => {
    button.current?.focus();
    act();
  };
  const choose = focusAnd(start);
  useImperativeHandle(ref, () => ({ choose }));

  return (
    <div ref={row} id={id} className="row app" data-selected={selected} data-choosing={choosing}>
      <button
        ref={button}
        type="button"
        className="app-line"
        aria-labelledby={`${nameId} ${hotkeyId}`}
        // The second click of a double click on the button over it lands here.
        onClick={(event) => {
          if (event.detail < 2) choose();
        }}
      >
        <img
          className="app-icon"
          src={app.icon ?? undefined}
          alt=""
          loading="lazy"
          draggable={false}
        />
        <span id={nameId} className="app-name">
          {app.name}
        </span>
        <span
          id={hotkeyId}
          className="hotkey"
          data-choosing={choosing}
          data-none={app.hotkey === null}
        >
          <HotkeyText choosing={choosing} hotkey={app.hotkey} />
        </span>
      </button>
      {/* Tab ends the waiting, and what is only there meanwhile goes away with it. */}
      {choosing && app.hotkey && (
        <CrossButton tabIndex={-1} aria-label="なしにする" onClick={focusAnd(remove)} />
      )}
      {inUse && <InUseLine inUse={inUse} onReplace={focusAnd(replace)} />}
    </div>
  );
}

type GoneAppRowProps = { app: AppRow; id: string; selected: boolean; onRemove: () => void };

// An app that is not on the Mac any more, whose hotkey can only be removed. It works
// again once the app is back.
export function GoneAppRow({ app, id, selected, onRemove }: GoneAppRowProps) {
  const nameId = useId();
  return (
    <div id={id} className="row app" data-selected={selected} data-gone>
      <div className="app-line">
        <svg className="app-icon" viewBox="0 0 20 20" aria-hidden="true">
          <rect x="1" y="1" width="18" height="18" rx="4.5" />
          <path d="M6.500 13.500l3.500-7.500 3.500 7.500M7.700 11h4.600" />
        </svg>
        <span id={nameId} className="app-name">
          {app.name}
        </span>
        <span className="app-gone">見つかりません</span>
        <span className="hotkey">{app.hotkey}</span>
      </div>
      <CrossButton aria-label="なしにする" aria-describedby={nameId} onClick={onRemove} />
    </div>
  );
}
