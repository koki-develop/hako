import {
  type KeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
} from "react";

import { selectionStep } from "../../keys";
import { onLauncherShown, resizeLauncher } from "../backend";
import { ENTER, ESCAPE } from "../keys";
import { ShortcutKey } from "../ShortcutKey";
import { useAnnounceChanges } from "../useAnnounce";
import { useKeepFocus } from "../useKeepFocus";
import { sizeOf } from "../windowSize";

import "./uninstall.css";

// A key pressed as something new shows was not for it: the screen comes a moment after the
// user asked for it, and can show by itself. Chrome gives its prompts the same half a second.
const UNSEEN = 500;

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

  // When the user could first see what it is about.
  const seenAt = useRef(0);
  const see = useCallback(() => {
    seenAt.current = performance.now();
  }, []);
  useEffect(see, [see, about]);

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
    if (go.isReady && performance.now() - seenAt.current >= UNSEEN) go.run();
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
