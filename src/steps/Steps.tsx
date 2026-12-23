import { type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";

import {
  onStepsChanged,
  onStepsGiven,
  readSteps,
  stepsDrawn,
  stepsFinished,
  type StepsTo,
} from "./backend";
import { Hako, Press, Sign, Then } from "./parts";

// How long the page shows that the permission is given.
const GIVEN_MS = 1000;

type Step = { key: string; shows: ReactNode };
type Said = { heading: string; line?: string; steps?: Step[] };

// What to press on macOS 27.3, by the names it gives its buttons in Japanese:
// https://support.apple.com/ja-jp/149699
const add: Step[] = [
  {
    key: "add",
    shows: (
      <>
        <Sign of="plus" />
        <Then />
        <Hako />
      </>
    ),
  },
  { key: "all apps", shows: <Press>システムの保護を回避</Press> },
  {
    key: "each warning",
    shows: (
      <>
        <Press alarming>OK</Press>5回
      </>
    ),
  },
  { key: "allow", shows: <Press alarming>システムとアプリの保護の上書きを許可</Press> },
  { key: "confirm", shows: "Touch ID かパスワード" },
];

const remove: Step = {
  key: "remove",
  shows: (
    <>
      <Hako />
      <Then />
      <Sign of="minus" />
    </>
  ),
};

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
    line: "「ほかのアプリからペースト」で許可してください。",
  },
  allowFinder: {
    heading: "システム設定で Hako を許可",
    line: "「オートメーション」で許可してください。",
  },
};

// The small window beside System Settings: the steps to a permission, and then
// that it is given.
function Steps() {
  // Another object each time they are read: Rust waits for the height again,
  // also when the steps are the same.
  const [read, setRead] = useState<{ to: StepsTo | null }>({ to: null });
  const [given, setGiven] = useState(false);
  const page = useRef<HTMLElement>(null);

  useEffect(() => {
    const look = async () => {
      const to = await readSteps();
      setRead({ to });
      setGiven(false);
    };
    const listening = [onStepsChanged(() => void look()), onStepsGiven(() => setGiven(true))];
    void look();
    return () => {
      for (const one of listening) void one.then((stop) => stop());
    };
  }, []);

  useLayoutEffect(() => {
    if (read.to && page.current) void stepsDrawn(page.current.offsetHeight);
  }, [read]);

  useEffect(() => {
    if (!given) return;
    const timer = setTimeout(() => void stepsFinished(), GIVEN_MS);
    return () => clearTimeout(timer);
  }, [given]);

  if (!read.to) return null;
  const { heading, line, steps } = says[read.to];
  return (
    <>
      <div className="title-bar" data-tauri-drag-region />
      <main ref={page} data-given={given}>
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
      {given && (
        <div className="given" role="img" aria-label="許可されました">
          <svg viewBox="0 0 60 60">
            <path d="M17.5 31.5L26 40l17-18.5" />
          </svg>
        </div>
      )}
    </>
  );
}

export default Steps;
