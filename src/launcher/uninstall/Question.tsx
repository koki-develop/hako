import { type KeyboardEvent, type ReactNode, useEffect, useLayoutEffect, useRef } from "react";

import { selectionStep } from "../../shared/keys/keys";
import { ShortcutKey } from "../../shared/keys/ShortcutKey";
import { ENTER, ESCAPE } from "../../shared/keys/shortcuts";
import { useSeen } from "../../shared/page/useSeen";
import { onLauncherShown, resizeLauncher } from "../backend";
import { useAnnounceChanges } from "../useAnnounce";
import { useKeepFocus } from "../useKeepFocus";
import { sizeOf } from "../windowSize";

import "./uninstall.css";

type Props = {
  icon: string;
  title: string;
  // Whether the title says that something went wrong.
  failed: boolean;
  // Is another each time there is something else to agree to.
  about: string;
  // What Enter and the main button do. A key pressed before the user saw what it is about
  // does nothing, and none does while it is not ready. While something is being done the
  // button names no key.
  go: { name: string; danger: boolean; isReady: boolean; isBusy: boolean; run: () => void };
  // What Escape does, or nothing when it does what Enter does.
  onBack?: () => void;
  // Whether there is a button for that too.
  canCancel: boolean;
  // Is told which way the arrows go.
  onStep?: (step: number) => void;
  // What is under the title, and what is at the start of the line with the buttons.
  children?: ReactNode;
  foot?: ReactNode;
};

// What the launcher asks before it uninstalls something, on a screen of its own, and what it
// says of that then. The keyboard is in the screen itself.
export function Question({
  icon,
  title,
  failed,
  about,
  go,
  onBack,
  canCancel,
  onStep,
  children,
  foot,
}: Props) {
  const rootRef = useRef<HTMLDivElement>(null);

  const { see, isSeen } = useSeen(about);

  useKeepFocus(rootRef, true);
  useEffect(() => {
    rootRef.current?.focus();
    const listening = onLauncherShown(() => {
      see();
      rootRef.current?.focus();
    });
    return () => void listening.then((stop) => stop());
  }, [see]);

  // VoiceOver says the first title with the screen, which has the keyboard then.
  useAnnounceChanges(title);

  // The window has the height of what shows first with the turn (Screens.tsx).
  const height = useRef<number>(undefined);
  useLayoutEffect(() => {
    if (!rootRef.current) return;
    const size = sizeOf(rootRef.current);
    if (height.current !== undefined && height.current !== size.height) void resizeLauncher(size);
    height.current = size.height;
  });

  function goOn() {
    if (go.isReady && isSeen()) go.run();
  }

  function handleKeyDown(event: KeyboardEvent) {
    const step = selectionStep(event);
    if (step !== 0) onStep?.(step);
    else if (event.key === "Escape") (onBack ?? goOn)();
    else if (event.key !== "Enter") return;
    else if (!event.repeat) goOn();
    event.preventDefault();
  }

  return (
    <div
      ref={rootRef}
      className="uninstall"
      role="group"
      aria-label={title}
      tabIndex={-1}
      onKeyDown={handleKeyDown}
    >
      <header className="uninstall-head">
        <img src={icon} alt="" draggable={false} />
        <h1 data-failed={failed ? "" : undefined}>{title}</h1>
      </header>
      {children}
      <footer className="uninstall-foot">
        {foot}
        {canCancel && (
          <button type="button" tabIndex={-1} onClick={onBack}>
            キャンセル
            <ShortcutKey shortcut={ESCAPE} />
          </button>
        )}
        <button
          type="button"
          tabIndex={-1}
          data-danger={go.danger ? "" : undefined}
          disabled={!go.isReady}
          onClick={goOn}
        >
          {go.name}
          {!go.isBusy && <ShortcutKey shortcut={ENTER} />}
        </button>
      </footer>
    </div>
  );
}
