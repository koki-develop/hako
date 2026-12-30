import { type Ref, useId, useImperativeHandle, useLayoutEffect, useRef } from "react";

import { HotkeyText } from "../shared/keys/HotkeyText";
import { useChoosing } from "../shared/keys/useChoosing";
import { fold, scrollTo } from "../shared/motion/motion";
import { useComing } from "../shared/motion/useComing";
import type { Hotkeys, How } from "../shared/page/backend";
import { RowButton } from "../shared/ui/buttons";
import { CrossButton } from "../shared/ui/CrossButton";
import type { AppRow } from "./backend";
import { InUseLine } from "./parts";
import { useStopElsewhere } from "./useStopElsewhere";

export type AppHotkeyRowHandle = { choose: () => Promise<How | undefined> };

type AppHotkeyRowProps = {
  app: AppRow;
  // The id in the page of what stands for the row.
  id: string;
  selected: boolean;
  onEnded: (hotkeys: Hotkeys) => Promise<void>;
  ref?: Ref<AppHotkeyRowHandle>;
};

// An app with its hotkey. Pressed anywhere, the row waits for the keys to become it.
export function AppHotkeyRow({ app, id, selected, onEnded, ref }: AppHotkeyRowProps) {
  const { choosing, inUse, start, stop, replace, remove } = useChoosing(app.id, onEnded);
  const row = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const nameId = useId();
  const folds = useComing(fold);
  const hotkeyId = useId();
  useStopElsewhere(choosing, stop, (pressed) => row.current!.contains(pressed));

  // WebKit does not focus a button that is clicked, and Tab goes on from here.
  const focusAnd =
    <T,>(act: () => T) =>
    () => {
      button.current?.focus();
      return act();
    };
  const choose = focusAnd(start);
  useImperativeHandle(ref, () => ({ choose }));

  // The row is taller then, and may not be seen to the end.
  useLayoutEffect(() => {
    if (!inUse) return;
    const line = row.current!;
    scrollTo(line.closest(".page-content")!, () => line.scrollIntoView({ block: "nearest" }));
  }, [inUse]);

  return (
    <div ref={row} className="row app" data-selected={selected} data-choosing={choosing}>
      <RowButton
        ref={button}
        id={id}
        className="app-line"
        aria-labelledby={`${nameId} ${hotkeyId}`}
        // The second click of a double click on the button over it lands here.
        onClick={(event) => {
          if (event.detail < 2) void choose();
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
      </RowButton>
      {/* Tab ends the waiting, and goes on from the row. Delete does what this does then. */}
      {app.hotkey && (
        <CrossButton
          tabIndex={choosing ? -1 : 0}
          aria-label="ホットキーを解除"
          aria-describedby={nameId}
          onClick={focusAnd(remove)}
        />
      )}
      {inUse && <InUseLine ref={folds} inUse={inUse} onReplace={focusAnd(replace)} />}
    </div>
  );
}

type GoneAppRowProps = { app: AppRow; id: string; selected: boolean; onRemove: () => void };

// An app that is not on the Mac any more, whose hotkey can only be removed. It works
// again once the app is back.
export function GoneAppRow({ app, id, selected, onRemove }: GoneAppRowProps) {
  const nameId = useId();
  return (
    <div className="row app" data-selected={selected} data-gone>
      <div id={id} role="group" aria-labelledby={nameId} className="app-line">
        <svg className="app-icon" viewBox="0 0 20 20" aria-hidden="true">
          <rect x="1" y="1" width="18" height="18" rx="4.5" />
          <path d="M6.500 13.500l3.500-7.500 3.500 7.500M7.700 11h4.600" />
        </svg>
        <span id={nameId} className="app-name">
          {app.name}
        </span>
        <span className="app-gone">見つかりません</span>
        <span className="hotkey">
          <HotkeyText hotkey={app.hotkey} />
        </span>
      </div>
      <CrossButton aria-label="ホットキーを解除" aria-describedby={nameId} onClick={onRemove} />
    </div>
  );
}
