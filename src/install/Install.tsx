import { useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from "react";

import { windowReady } from "../backend";
import { isComposing } from "../keys";
import { loaded } from "../loaded";
import { Button } from "../parts";
import { ShortcutKey } from "../ShortcutKey";
import { ENTER, ESCAPE } from "../shortcuts";
import { useSeen } from "../useSeen";
import {
  fitInstall,
  type Found,
  installExtension,
  leaveInstall,
  type Question,
  readInstall,
} from "./backend";

// How long the window waits for the icon of the extension, in milliseconds.
const ICON_WAIT = 1000;

// The window that asks before an extension is installed from a file the user opened, and says
// so when it cannot be.
export function Install() {
  const [question, setQuestion] = useState<Question>();
  const [failed, setFailed] = useState(false);
  const mainRef = useRef<HTMLElement>(null);

  useEffect(() => {
    void readInstall().then((read) => {
      if (read) setQuestion(read);
      else void leaveInstall();
    });
  }, []);

  const extension = failed ? null : question?.extension;
  const { see, isSeen } = useSeen(extension ? "asking" : "failed");
  useEffect(() => {
    addEventListener("focus", see);
    return () => removeEventListener("focus", see);
  }, [see]);

  // The window is out of sight until it is as tall as what it says, with the icon.
  const isShown = useRef(false);
  useLayoutEffect(() => {
    const main = mainRef.current;
    if (!main || !question) return;
    const fitted = fitInstall(main.getBoundingClientRect().height);
    if (isShown.current) return;
    isShown.current = true;
    const icons = loaded([...main.querySelectorAll("img")], ICON_WAIT);
    void Promise.allSettled([fitted, icons]).then(() => windowReady());
  }, [question, failed]);

  // Once the user agreed it is installed, so nothing is asked again and there is no way back.
  const wentOn = useRef(false);
  function leave() {
    if (!extension || !wentOn.current) void leaveInstall();
  }
  function goOn() {
    if (!isSeen()) return;
    if (!extension) {
      leave();
    } else if (!wentOn.current) {
      wentOn.current = true;
      installExtension().catch(() => setFailed(true));
    }
  }

  const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
    if (event.key !== "Escape" || isComposing(event)) return;
    event.preventDefault();
    if (!event.repeat) leave();
  });
  useEffect(() => {
    addEventListener("keydown", onKeyDown);
    return () => removeEventListener("keydown", onKeyDown);
  }, []);

  if (!question) return null;
  return (
    <main ref={mainRef} data-failed={extension ? undefined : ""}>
      <div className="title-bar" data-tauri-drag-region />
      {extension && <Preview of={extension} />}
      <Words of={extension} file={question.file} />
      <div className="buttons">
        {extension && (
          <Button onPress={leave}>
            キャンセル
            <ShortcutKey shortcut={ESCAPE} />
          </Button>
        )}
        <Button main onPress={goOn}>
          {doneBy(extension)}
          <ShortcutKey shortcut={ENTER} />
        </Button>
      </div>
    </main>
  );
}

// The extension as the launcher finds it.
function Preview({ of: { name, title, icon } }: { of: Found }) {
  return (
    <div className="preview" aria-hidden="true">
      <div className="preview-launcher">
        <div className="preview-input">{name}</div>
        <div className="preview-row">
          <img src={icon} alt="" draggable={false} />
          <span>{title}</span>
        </div>
      </div>
    </div>
  );
}

// The heading gets the keyboard each time it says something else, so that VoiceOver reads it,
// and no button is pressed by a key meant for something else.
function Words({ of: extension, file }: { of: Found | null | undefined; file: string }) {
  const heading = useRef<HTMLHeadingElement>(null);
  const says = !extension
    ? `${file} をインストールできませんでした`
    : extension.replaces
      ? `「${extension.title}」を置き換えますか？`
      : `「${extension.title}」をインストールしますか？`;
  useEffect(() => heading.current?.focus(), [says]);
  return (
    <div className="words">
      <h1 ref={heading} tabIndex={-1} data-quotes={extension ? "" : undefined}>
        {says}
      </h1>
      {extension && (
        <p>
          {extension.replaces
            ? "同じ拡張機能がすでにインストールされています。"
            : "信頼できる提供元の拡張機能だけをインストールしてください。"}
        </p>
      )}
    </div>
  );
}

function doneBy(extension: Found | null | undefined): string {
  if (!extension) return "閉じる";
  return extension.replaces ? "置き換え" : "インストール";
}
