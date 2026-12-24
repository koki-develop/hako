import { type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";

import { onStepsChanged, readSteps, stepsDrawn, type StepsTo } from "./backend";
import { Hako, Press, Sign, Switch, Warnings } from "./parts";

type Step = { key: string; shows: ReactNode };
type Said = { heading: string; line?: string; steps?: Step[] };

// What to press on macOS 27.3, by the names its buttons have on the screen in
// Japanese. Apple's page calls the second one 「システムの保護を回避」, which it is not:
// https://support.apple.com/ja-jp/149699
const add: Step[] = [
  {
    key: "add",
    shows: (
      <>
        <Sign of="plus" />
        を押して
        <Hako /> を選ぶ
      </>
    ),
  },
  {
    key: "all apps",
    shows: (
      <>
        <Press>システム保護を上書き</Press>
        を押す
      </>
    ),
  },
  {
    key: "each warning",
    shows: (
      <>
        5つの項目の
        <Press alarming>OK</Press>
        をすべて押す
        <Warnings />
      </>
    ),
  },
  {
    key: "allow",
    shows: (
      <>
        <Press alarming>システムとアプリの保護の上書きを許可</Press>
        を押す
      </>
    ),
  },
];

const remove: Step = {
  key: "remove",
  shows: (
    <>
      <Hako /> を選んで
      <Sign of="minus" />
      を押す
    </>
  ),
};

// Hako is in the list already here. The menu is as macOS 26.7 shows it in Japanese.
const reading: Step[] = [
  {
    key: "allow",
    shows: (
      <>
        <Hako /> を<Press>許可</Press>
        にする
      </>
    ),
  },
];

// The row of the Finder is out of sight until that of Hako is open, on macOS 26.7
// and 27.0 alike.
const finder: Step[] = [
  {
    key: "open",
    shows: (
      <>
        <Hako /> の
        <Sign of="open" />
        を押す
      </>
    ),
  },
  {
    key: "turn on",
    shows: (
      <>
        Finder の
        <Switch />
        をオンにする
      </>
    ),
  },
];

const says: Record<StepsTo, Said> = {
  add: { heading: "システム設定で Hako を許可", steps: add },
  addAgain: {
    heading: "Hako を追加し直す",
    line: "一部のアプリしか許可されていません。",
    steps: [remove, ...add],
  },
  allowAllApps: {
    heading: "システム設定で Hako を許可",
    line: "すべてのアプリの操作を許可してください。",
  },
  allowReading: {
    heading: "システム設定で Hako を許可",
    steps: reading,
  },
  allowFinder: {
    heading: "システム設定で Hako を許可",
    steps: finder,
  },
};

// The small window beside System Settings, with the steps to a permission.
function Steps() {
  // Another object each time they are read: Rust waits for the height again,
  // also when the steps are the same.
  const [read, setRead] = useState<{ to: StepsTo | null }>({ to: null });
  const page = useRef<HTMLElement>(null);

  useEffect(() => {
    const look = async () => {
      const to = await readSteps();
      setRead({ to });
    };
    const listening = onStepsChanged(() => void look());
    void look();
    return () => void listening.then((stop) => stop());
  }, []);

  useLayoutEffect(() => {
    if (read.to && page.current) void stepsDrawn(page.current.offsetHeight);
  }, [read]);

  if (!read.to) return null;
  const { heading, line, steps } = says[read.to];
  return (
    <>
      <div className="title-bar" data-tauri-drag-region />
      <main ref={page}>
        <h1>{heading}</h1>
        {line && <p>{line}</p>}
        {steps && (
          <ol>
            {steps.map(({ key, shows }) => (
              <li key={key}>{shows}</li>
            ))}
          </ol>
        )}
      </main>
    </>
  );
}

export default Steps;
