import {
  type KeyboardEvent,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { selectionStep } from "../keys";
import { usePressElsewhere } from "../usePressElsewhere";
import { DoneMark } from "./marks";

type MenuProps = {
  label: string;
  // Each does something, or can be `chosen` where one of them is what is on.
  rows: { name: string; chosen?: boolean; danger?: boolean }[];
  // Whether it was opened with the keyboard.
  byKey: boolean;
  // Where its corner is in the window, for one that is at the pointer.
  place?: { left: number; top: number };
  onClose: () => void;
  // Gets the number of the row.
  onChoose: (at: number) => void;
};

// A menu like those of macOS. It has the keyboard while it is open.
export function Menu({ label, rows, byKey, place, onClose, onChoose }: MenuProps) {
  const menu = useRef<HTMLDivElement>(null);
  const chosen = Math.max(
    rows.findIndex((row) => row.chosen),
    0,
  );
  const [at, setAt] = useState(chosen);
  // Not before the user goes to one, with the pointer or a key.
  const [shown, setShown] = useState(byKey);

  useLayoutEffect(() => {
    (menu.current!.children[at] as HTMLElement).focus({ preventScroll: true });
  }, [at]);

  usePressElsewhere(menu, onClose);

  const onBlur = useEffectEvent(onClose);
  useEffect(() => {
    const listener = () => onBlur();
    window.addEventListener("blur", listener);
    return () => window.removeEventListener("blur", listener);
  }, []);

  const goTo = (to: number) => {
    setAt(to);
    setShown(true);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const step = selectionStep(event);
    const last = rows.length - 1;
    if (step !== 0) goTo(shown ? Math.max(Math.min(at + step, last), 0) : at);
    else if (event.key === "Home") goTo(0);
    else if (event.key === "End") goTo(last);
    else if (event.key === "Escape" || event.key === "Tab") onClose();
    else if (event.key === "Enter" || event.key === " ") {
      // The key can still be down that opened the menu.
      if (event.repeat) return;
      if (shown) onChoose(at);
      else onClose();
    } else return;
    event.preventDefault();
  };

  return (
    <div
      ref={menu}
      className="menu"
      style={place && { position: "fixed", bottom: "auto", zIndex: 3, ...place }}
      role="menu"
      aria-label={label}
      tabIndex={-1}
      onKeyDown={onKeyDown}
      onMouseLeave={() => {
        setAt(chosen);
        setShown(false);
      }}
    >
      {rows.map((row, index) => (
        // The keys are for the menu as a whole.
        // react-doctor-disable-next-line react-doctor/click-events-have-key-events
        <div
          // Two can have the same name, and they never change places.
          // oxlint-disable-next-line react/no-array-index-key
          // react-doctor-disable-next-line react-doctor/no-array-index-as-key
          key={index}
          role={row.chosen === undefined ? "menuitem" : "menuitemradio"}
          aria-checked={row.chosen}
          tabIndex={-1}
          data-danger={row.danger}
          data-selected={shown && index === at ? "" : undefined}
          onMouseMove={() => goTo(index)}
          onClick={() => onChoose(index)}
        >
          <span title={row.name}>{row.name}</span>
          {row.chosen && <DoneMark />}
        </div>
      ))}
    </div>
  );
}
