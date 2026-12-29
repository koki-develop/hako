import { useEffect, useEffectEvent, useLayoutEffect, useRef } from "react";

import { NEW } from "./asks";

type Frame = {
  // Is another one as soon as the frames move, or have other buttons.
  order: string;
  // The number of the question that shows.
  page: number;
  // Gives the keyboard back to the box to write in.
  onBack: () => void;
};

// What every frame of something that waits for an answer needs.
export function useFrame({ order, page, onBack }: Frame) {
  const since = useRef(Infinity);
  useEffect(() => {
    since.current = performance.now();
  }, [order, page]);
  // Whether a press now is for what shows, and not for what was there before.
  const isMeant = () => performance.now() - since.current >= NEW;
  const press = (act: () => void) => () => {
    if (isMeant()) act();
  };

  const frame = useRef<HTMLFormElement>(null);
  const leave = () => {
    if (frame.current?.contains(document.activeElement)) onBack();
  };
  // Claude Code can take the question back, or end, while the keyboard is in here.
  const onGone = useEffectEvent(leave);
  useLayoutEffect(() => () => onGone(), []);

  return { frame, leave, isMeant, press };
}
