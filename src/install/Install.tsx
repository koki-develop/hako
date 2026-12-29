import { useEffect, useLayoutEffect, useRef, useState } from "react";

import { windowReady } from "../shared/page/backend";
import { loaded } from "../shared/page/loaded";
import { Asking } from "../shared/ui/Asking";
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
  function install() {
    if (wentOn.current) return;
    wentOn.current = true;
    installExtension().catch(() => setFailed(true));
  }

  if (!question) return null;
  if (!extension) {
    return (
      <Asking
        ref={mainRef}
        says={`${question.file} をインストールできませんでした`}
        action="閉じる"
        onAct={leave}
        onLeave={leave}
        told
      />
    );
  }
  const { title, replaces } = extension;
  return (
    <Asking
      ref={mainRef}
      picture={<Preview of={extension} />}
      says={replaces ? `「${title}」を置き換えますか？` : `「${title}」をインストールしますか？`}
      more={
        replaces
          ? "同じ拡張機能がすでにインストールされています。"
          : "信頼できる提供元の拡張機能だけをインストールしてください。"
      }
      action={replaces ? "置き換え" : "インストール"}
      onAct={install}
      onLeave={leave}
    />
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
