import { useEffect, useRef, useState } from "react";

import { BotMark } from "../shared/marks/marks";
import { windowReady } from "../shared/page/backend";
import { Asking } from "../shared/ui/Asking";
import { type Bot, leaveQuit, quitHako, readQuit } from "./backend";

// How many there is room for side by side, the words for the others among them.
const ROOM = 4;

// The window that asks before Hako quits while a Bot is at work. It stays as it is when a
// Bot is done meanwhile.
export function Quit() {
  const [bots, setBots] = useState<Bot[]>();
  useEffect(() => {
    void readQuit().then(setBots);
  }, []);
  useEffect(() => {
    if (bots) void windowReady();
  }, [bots]);

  // Once the user agreed there is no way back.
  const wentOn = useRef(false);
  function quit() {
    if (wentOn.current) return;
    wentOn.current = true;
    void quitHako();
  }

  if (!bots) return null;
  return (
    <Asking
      picture={<AtWork bots={bots} />}
      says="実行中の Bot があります"
      more="Hako を終了すると停止します。次に開いて「再開」を押すと続けられます。"
      action="停止して終了"
      onAct={quit}
      onLeave={() => {
        if (!wentOn.current) void leaveQuit();
      }}
    />
  );
}

function AtWork({ bots }: { bots: Bot[] }) {
  const shown = bots.length > ROOM ? bots.slice(0, ROOM - 1) : bots;
  const others = bots.length - shown.length;
  return (
    <ul className="at-work">
      {shown.map(({ name, mark }, at) => (
        <li key={at}>
          <BotMark mark={mark} />
          <span>{name}</span>
        </li>
      ))}
      {others > 0 && (
        <li className="others">
          <span>ほか {others} つ</span>
        </li>
      )}
    </ul>
  );
}
