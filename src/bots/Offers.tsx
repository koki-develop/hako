import { type RefObject, useLayoutEffect, useRef } from "react";

import type { Command } from "./backend";
import { keepKeyboard } from "./keyboard";
import { rowOf } from "./useOffers";

// How far it is from the box, and from the top of the window at least.
const AWAY = 8;

type OffersProps = {
  id: string;
  commands: Command[];
  selected: number;
  // The box that it is above.
  box: RefObject<HTMLElement | null>;
  onSelect: (index: number) => void;
  onPick: (command: Command) => void;
};

// The commands and skills above the box to write in, which keeps the keyboard.
export function Offers({ id, commands, selected, box, onSelect, onPick }: OffersProps) {
  const list = useRef<HTMLUListElement>(null);

  // As high as there is room for, with the selected row in view.
  useLayoutEffect(() => {
    const fit = () => {
      const room = box.current!.getBoundingClientRect().top - 2 * AWAY;
      list.current!.style.setProperty("--room", `${room}px`);
      list.current!.children[selected].scrollIntoView({ block: "nearest" });
    };
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(box.current!);
    observer.observe(document.documentElement);
    return () => observer.disconnect();
  }, [box, commands, selected]);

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
            if (movementX !== 0 || movementY !== 0) onSelect(index);
          }}
          onClick={() => onPick(command)}
        >
          <code>{`/${command.name}`}</code>
          <span>{command.description}</span>
        </li>
      ))}
    </ul>
  );
}
