import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";

import { useStill } from "../useStill";
import { type Flow, further, NOWHERE, placeOf } from "./flow";
import { Ink } from "./ink";
import type { Talk } from "./talk";

// How long after all has arrived the last letter begins to come at the latest, in
// milliseconds.
const REST = 350;
// The longest that a letter waits for the one before it, in milliseconds.
const SLOWEST = 40;
// After as long without a picture, in milliseconds, the window was hidden.
const HIDDEN = 1000;

export type Coming = {
  // Which answer it is.
  answer: number;
  // As much of it as has its place.
  text: string;
  // The item it became, once all of it has arrived.
  item: string | null;
  // For the element that it is drawn in.
  ref: RefObject<HTMLDivElement | null>;
};

// The answer that is on its way or not all in sight yet, if there is one. However it
// arrives, it comes in sight letter by letter.
export function useComing({ answers, arrived, writing, items }: Talk): Coming | null {
  const isStill = useStill();
  const what = arrived === null ? undefined : items.find(({ id }) => id === arrived)?.what;
  const isWhole = what?.type === "answer";
  const text = isWhole ? what.text : writing;

  // What was there when the conversation came in sight is just there.
  const [begun] = useState(arrived);
  const [placed, setPlaced] = useState(() => ({ answers, ...placeAll(writing) }));
  const [over, setOver] = useState<number | null>(null);
  const isOver = isWhole && (isStill || over === answers || arrived === begun);
  // Also once the user has things move again.
  if (isOver && over !== answers) setOver(answers);
  const isComing = text !== "" && !isOver;
  const moves = isComing && !isStill;

  const none = { end: 0, pace: 0 };
  const { end, pace } = isStill ? placeAll(text) : placed.answers === answers ? placed : none;

  const ref = useRef<HTMLDivElement>(null);
  const drawn = useRef({ text, isWhole, end, ink: new Ink() });
  // Before the first picture with them, so that no new letter shows at once.
  useLayoutEffect(() => {
    Object.assign(drawn.current, { text, isWhole, end });
    const { ink } = drawn.current;
    // An answer that is over at once, as the next one begins, stays where it is.
    if (!moves || ref.current === null) return ink.clear();
    const now = performance.now();
    ink.take(ref.current, now, pace);
    if (isWhole) ink.end(now, REST);
    ink.paint(now);
  }, [text, isWhole, end, pace, moves]);

  useEffect(() => {
    if (!moves) return;
    let asked = drawn.current.end;
    let flow: Flow = { ...NOWHERE, at: asked, end: asked };
    let last = performance.now();
    const step = () => {
      const now = performance.now();
      const { text, isWhole, end, ink } = drawn.current;
      const isHidden = now - last > HIDDEN;
      flow = isHidden
        ? { ...flow, ...placeOf(text, text.length) }
        : further(flow, text, now - last);
      last = now;
      if (isWhole) flow = { ...flow, end: text.length };
      if (flow.end !== asked) {
        asked = flow.end;
        const pace = isHidden ? 0 : Math.min(SLOWEST, 1 / flow.speed);
        setPlaced({ answers, end: flow.end, pace });
      }
      if (ink.paint(now) && isWhole && end === text.length) setOver(answers);
      else id = requestAnimationFrame(step);
    };
    let id = requestAnimationFrame(step);
    return () => cancelAnimationFrame(id);
  }, [moves, answers]);

  if (!isComing) return null;
  return {
    answer: answers,
    text: text.slice(0, end),
    item: isWhole ? arrived : null,
    ref,
  };
}

function placeAll(text: string) {
  return { end: placeOf(text, text.length).end, pace: 0 };
}
