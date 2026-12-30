import { useLayoutEffect, useRef } from "react";

import { above } from "../../shared/motion/motion";
import { addressOf, type Image } from "../backend";

// How large it is at most, in points, and how far above what it is of.
const WIDTH = 300;
const HEIGHT = 320;
const ABOVE = 5;

type PeekProps = {
  image: Image;
  // The small one.
  place: HTMLElement;
};

// An image larger, above the small one. It is in no way further right than what it is in.
export function Peek({ image, place }: PeekProps) {
  const peek = useRef<HTMLImageElement>(null);
  useLayoutEffect(() => {
    const { style, offsetWidth, parentElement } = peek.current!;
    const inside = parentElement!.getBoundingClientRect();
    const { left, top } = place.getBoundingClientRect();
    const most = inside.right - offsetWidth;
    style.left = `${Math.min(left, most) - inside.left}px`;
    style.bottom = `${inside.bottom - top + ABOVE}px`;
  }, [image, place]);
  // Another one takes its place at once, as the pointer goes on.
  useLayoutEffect(() => above(peek.current!, true), []);
  const scale = Math.min(1, WIDTH / image.width, HEIGHT / image.height);
  const width = Math.max(1, Math.round(image.width * scale));
  const height = Math.max(1, Math.round(image.height * scale));
  // The one below it has its name.
  return (
    <img ref={peek} className="peek" src={addressOf(image)} alt="" width={width} height={height} />
  );
}
