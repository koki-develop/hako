import { useEffect, useState } from "react";

import { Spinner } from "../shared/marks/marks";
import type { Holdup } from "./backend";
import { Named } from "./Line";
import { duration, saying, type Work } from "./work";

// How long something goes on before the line says it, in milliseconds. Many things take
// less, and the line would flicker.
const SHORT = 500;

// In the place of that line, what the Bot waits for.
export function HeldUp({ holdup: { says, soFar } }: { holdup: Holdup }) {
  return (
    <div className="working">
      <Spinner />
      <span>{says}</span>
      {soFar && <span className="so-far">{soFar}</span>}
    </div>
  );
}

// The line below the conversation while the Bot is at work and writes nothing.
export function Working({ work }: { work: Work }) {
  const [now, setNow] = useState(Date.now);
  const [shown, setShown] = useState(work.asked ? { work, from: now } : null);

  useEffect(() => {
    const from = Date.now();
    const timer = setTimeout(() => setShown({ work, from }), SHORT);
    return () => clearTimeout(timer);
    // The same thing is another object each time something else changes.
    // oxlint-disable-next-line react/exhaustive-deps
  }, [work.id]);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);

  if (shown === null) return null;
  const { id, tool, since } = shown.work;
  // What is over is in the line above already.
  const isOver = tool !== null && id !== work.id;
  const time = isOver ? "" : duration(now - (since ?? shown.from));
  const { rest, ...name } =
    tool && !isOver ? saying(tool) : { code: "", rest: time ? "考え中" : "" };
  return (
    <div className="working">
      <Spinner />
      {name.code && <Named {...name} />}
      {rest && <span>{rest}</span>}
      {time && <time>{time}</time>}
    </div>
  );
}
