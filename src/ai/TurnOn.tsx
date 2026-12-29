import { useEffect, useRef } from "react";

import icon from "../../src-tauri/icons/icon.png";
import { windowReady } from "../shared/page/backend";
import { loaded } from "../shared/page/loaded";
import { Asking } from "../shared/ui/Asking";
import { leaveAi, turnAiOn } from "./backend";

// How long the window waits for the icon of Hako, in milliseconds.
const ICON_WAIT = 1000;

// The window that asks before the AI features are turned on. It is the same whatever the
// user pressed, and names none of them, as there will be more.
export function TurnOn() {
  const main = useRef<HTMLElement>(null);
  useEffect(() => {
    const images = [...main.current!.querySelectorAll("img")];
    void loaded(images, ICON_WAIT).then(() => windowReady());
  }, []);

  // Once the user agreed there is no way back, unless it failed.
  const wentOn = useRef(false);
  function turnOn() {
    if (wentOn.current) return;
    wentOn.current = true;
    turnAiOn().catch(() => {
      wentOn.current = false;
    });
  }

  return (
    <Asking
      ref={main}
      picture={<Linked />}
      says="AI 機能を有効にしますか？"
      more="お使いの Claude アカウントで Claude Code を使用します。"
      action="有効にする"
      onAct={turnOn}
      onLeave={() => {
        if (!wentOn.current) void leaveAi();
      }}
    />
  );
}

// Who asks, and what it is to use.
function Linked() {
  return (
    <div className="linked" aria-hidden="true">
      <figure>
        <img src={icon} alt="" draggable={false} />
        <figcaption>Hako</figcaption>
      </figure>
      <span className="link" />
      <figure>
        <svg className="terminal" viewBox="0 0 64 64">
          <rect width="64" height="64" rx="16.6" />
          <path d="M18 23l10 9-10 9M34 42h13" />
        </svg>
        <figcaption>Claude Code</figcaption>
      </figure>
    </div>
  );
}
