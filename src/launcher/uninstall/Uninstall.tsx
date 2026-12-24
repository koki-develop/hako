import { type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from "react";

import { selectionStep } from "../../keys";
import {
  hideLauncher,
  type Leftover,
  leaveUninstall,
  onLauncherShown,
  readUninstall,
  resizeLauncher,
  uninstall,
  type Uninstalling,
} from "../backend";
import { ENTER, ESCAPE } from "../keys";
import { ShortcutKey } from "../ShortcutKey";
import { useKeepFocus } from "../useKeepFocus";
import { sizeOf } from "../windowSize";
import { bytes } from "./bytes";

import "./uninstall.css";

const FILE_HEIGHT = 30;
// A key pressed as something new shows was not for it: the screen comes a moment after the
// user asked for it, and what stayed even shows by itself. Chrome gives its prompts the
// same half a second.
const UNSEEN = 500;

// What Rust had of the app as the page turned to this screen, and how often that had
// changed when it was asked.
export type FirstUninstall = { changes: number; read: Uninstalling };

type Props = { first: FirstUninstall; changes: number };

// Uninstalling an app: what goes to the Trash, before it does, and what became of it.
// Rust does it, and this shows how far it is. `changes` counts how often that has
// changed. The keyboard is in the screen itself, where Enter goes on and Escape goes
// back, and the arrows scroll the files.
export function Uninstall({ first, changes }: Props) {
  const [app, setApp] = useState(first.read);
  const rootRef = useRef<HTMLDivElement>(null);
  const filesRef = useRef<HTMLUListElement>(null);
  const { stage, files } = app;
  // Whether the user went on, until Rust says what came of it, so that a key pressed
  // twice does it once.
  const wentOn = useRef(false);
  const [hasMore, setHasMore] = useState(false);

  useEffect(() => {
    if (changes === first.changes) return;
    let isStale = false;
    void readUninstall().then((read) => {
      if (read && !isStale) setApp(read);
    });
    return () => {
      isStale = true;
    };
  }, [changes, first]);

  // When the user could first see how far it is.
  const seenAt = useRef(0);
  useEffect(() => {
    wentOn.current = false;
    seenAt.current = performance.now();
  }, [stage, app.measured]);

  useKeepFocus(rootRef, true);
  useEffect(() => {
    rootRef.current?.focus();
    const listening = onLauncherShown(() => {
      seenAt.current = performance.now();
      rootRef.current?.focus();
    });
    return () => void listening.then((stop) => stop());
  }, []);

  // The window has the height of the first files with the turn (Screens.tsx).
  const sizedFor = useRef(files.length);
  useLayoutEffect(() => {
    if (!rootRef.current || sizedFor.current === files.length) return;
    sizedFor.current = files.length;
    void resizeLauncher(sizeOf(rootRef.current));
  }, [files.length]);

  // Whether there are files under the edge of the list.
  function see() {
    const list = filesRef.current;
    if (list) setHasMore(list.scrollHeight - list.clientHeight - list.scrollTop > 4);
  }
  useLayoutEffect(see, [files.length]);

  function goOn() {
    if (performance.now() - seenAt.current < UNSEEN) return;
    if (stage === "left") void hideLauncher();
    if ((stage !== "asking" && stage !== "stuck") || !app.measured || wentOn.current) return;
    wentOn.current = true;
    void uninstall(stage === "stuck");
  }

  function goBack() {
    if (stage !== "left") void leaveUninstall();
    else if (performance.now() - seenAt.current >= UNSEEN) void hideLauncher();
  }

  function handleKeyDown(event: KeyboardEvent) {
    const step = selectionStep(event);
    if (step !== 0) filesRef.current?.scrollBy(0, step * FILE_HEIGHT);
    else if (event.key === "Escape") goBack();
    else if (event.key !== "Enter") return;
    else if (!event.repeat) goOn();
    event.preventDefault();
  }

  const title = titleOf(app);
  const isBusy = stage === "quitting" || stage === "moving";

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
        <img src={app.icon} alt="" draggable={false} />
        <h1 aria-live="polite" data-failed={stage === "stuck" || stage === "left" ? "" : undefined}>
          {title}
        </h1>
      </header>
      <ul ref={filesRef} className="leftovers" data-more={hasMore ? "" : undefined} onScroll={see}>
        {files.map(({ name, folder, size }, index) => (
          <li
            key={`${folder}/${name}`}
            className="leftover"
            data-app={index === 0 && stage !== "left" ? "" : undefined}
          >
            <span className="leftover-name">{name}</span>
            <span className="leftover-folder">{folder}</span>
            <span className="leftover-size" data-unknown={size === null ? "" : undefined}>
              {app.measured && (size === null ? "不明" : bytes(size))}
            </span>
          </li>
        ))}
      </ul>
      <footer className="uninstall-foot">
        <p className="total">{app.measured && stage !== "left" && <Total files={files} />}</p>
        {stage !== "left" && stage !== "moving" && (
          <button type="button" tabIndex={-1} onClick={goBack}>
            キャンセル
            <ShortcutKey shortcut={ESCAPE} />
          </button>
        )}
        <button
          type="button"
          tabIndex={-1}
          data-danger={stage === "left" || isBusy ? undefined : ""}
          disabled={isBusy || !app.measured}
          onClick={goOn}
        >
          {goOnBy(app)}
          {!isBusy && <ShortcutKey shortcut={ENTER} />}
        </button>
      </footer>
    </div>
  );
}

// How many files there are, and what they take: at least this, when that of one cannot
// be told.
function Total({ files }: { files: Leftover[] }) {
  const total = files.reduce((sum, { size }) => sum + (size ?? 0), 0);
  return (
    <>
      {files.length} 項目<b>{bytes(total)}</b>
      {files.some(({ size }) => size === null) && " 以上"}
    </>
  );
}

function titleOf({ name, stage, runs, files }: Uninstalling): string {
  switch (stage) {
    case "quitting":
      return `${name} を終了しています…`;
    case "moving":
      return `${name} をゴミ箱に入れています…`;
    case "stuck":
      return `${name} を終了できませんでした`;
    case "left":
      return `${name} の ${files.length} 項目をゴミ箱に入れられませんでした`;
    default:
      return `${name} を${runs ? "終了して" : ""}アンインストールしますか？`;
  }
}

function goOnBy({ stage }: Uninstalling): string {
  if (stage === "left") return "閉じる";
  return stage === "stuck" ? "強制終了してゴミ箱に入れる" : "ゴミ箱に入れる";
}
