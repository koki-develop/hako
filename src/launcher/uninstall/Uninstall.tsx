import { useEffect, useLayoutEffect, useRef, useState } from "react";

import {
  hideLauncher,
  type Leftover,
  leaveUninstall,
  readUninstall,
  uninstall,
  type Uninstalling,
} from "../backend";
import { bytes } from "./bytes";
import { Question } from "./Question";

const FILE_HEIGHT = 30;

// What Rust had of the app as the page turned to this screen, and how often that had
// changed when it was asked.
export type FirstUninstall = { changes: number; read: Uninstalling };

type Props = { first: FirstUninstall; changes: number };

// Uninstalling an app: what goes to the Trash, before it does, and what became of it.
// Rust does it, and this shows how far it is. `changes` counts how often that has
// changed. The arrows scroll the files.
export function Uninstall({ first, changes }: Props) {
  const [app, setApp] = useState(first.read);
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

  useEffect(() => {
    wentOn.current = false;
  }, [stage, app.measured]);

  // Whether there are files under the edge of the list.
  function see() {
    const list = filesRef.current;
    if (list) setHasMore(list.scrollHeight - list.clientHeight - list.scrollTop > 4);
  }
  useLayoutEffect(see, [files.length]);

  function goOn() {
    if (stage === "left") void hideLauncher();
    if ((stage !== "asking" && stage !== "stuck") || wentOn.current) return;
    wentOn.current = true;
    void uninstall(stage === "stuck");
  }

  const isBusy = stage === "quitting" || stage === "moving";

  return (
    <Question
      icon={app.icon}
      title={titleOf(app)}
      failed={stage === "stuck" || stage === "left"}
      about={`${stage} ${app.measured}`}
      go={{
        name: goOnBy(app),
        danger: stage !== "left" && !isBusy,
        isReady: !isBusy && app.measured,
        isBusy,
        run: goOn,
      }}
      onBack={stage === "left" ? undefined : () => void leaveUninstall()}
      canCancel={stage !== "left" && stage !== "moving"}
      onStep={(step) => filesRef.current?.scrollBy(0, step * FILE_HEIGHT)}
      foot={<p className="total">{app.measured && stage !== "left" && <Total files={files} />}</p>}
    >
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
    </Question>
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
