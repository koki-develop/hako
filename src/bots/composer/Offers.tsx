import { useEffectEvent, useLayoutEffect, useRef } from "react";

import { above } from "../../shared/motion/motion";
import { keepKeyboard } from "../../shared/page/keepKeyboard";
import type { Command } from "../backend";
import { rowOf } from "./useOffers";

// How far it is from the box, and from the top of the window at least.
const AWAY = 8;

type OffersProps = {
  id: string;
  commands: Command[];
  selected: number;
  // Whether they come as the user begins to write one, and not again as they go on.
  isNew: boolean;
  onSelect: (index: number) => void;
  // None while nothing can be picked.
  onPick: ((command: Command) => void) | undefined;
};

// The commands and skills above the box to write in, which keeps the keyboard.
export function Offers({ id, commands, selected, isNew, onSelect, onPick }: OffersProps) {
  const list = useRef<HTMLUListElement>(null);

  // Whether the pointer selected a row. One that is cut stays so then, or the next one
  // would come under the pointer.
  const pointed = useRef(false);
  const show = useEffectEvent(() => {
    if (!pointed.current) list.current!.children[selected].scrollIntoView({ block: "nearest" });
  });

  // As high as there is room for above the box, which it is in.
  useLayoutEffect(() => {
    const box = list.current!.parentElement!;
    const observer = new ResizeObserver(() => {
      const room = box.getBoundingClientRect().top - 2 * AWAY;
      list.current!.style.setProperty("--room", `${room}px`);
      show();
    });
    observer.observe(box);
    observer.observe(document.documentElement);
    return () => observer.disconnect();
  }, []);

  const comes = useEffectEvent(() => above(list.current!, isNew));
  useLayoutEffect(() => comes(), []);

  useLayoutEffect(() => {
    show();
    pointed.current = false;
  }, [commands, selected]);

  return (
    <ul
      ref={list}
      id={id}
      className="offers"
      role="listbox"
      aria-label="スキルとコマンド"
      onMouseDown={keepKeyboard}
    >
      {commands.map((command, index) => (
        <li
          key={command.name}
          id={rowOf(id, command)}
          role="option"
          aria-selected={index === selected}
          // Not when the list comes or scrolls under a pointer that rests.
          onMouseMove={({ movementX, movementY }) => {
            if (index === selected || (movementX === 0 && movementY === 0)) return;
            pointed.current = true;
            onSelect(index);
          }}
          onClick={() => onPick?.(command)}
        >
          <code>{`/${command.name}`}</code>
          <span>{command.description}</span>
        </li>
      ))}
    </ul>
  );
}
