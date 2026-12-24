import {
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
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
  // Each does something, or can be `chosen` where one of them is what is on. One with a
  // `picture` shows that in the place of its name, which VoiceOver still reads.
  rows: { name: string; chosen?: boolean; danger?: boolean; picture?: ReactNode }[];
  // How many are in a row, where they are not one below the other.
  columns?: number;
  // Whether it was opened with the keyboard.
  byKey: boolean;
  // Where its corner is in the window, for one that is at the pointer.
  place?: { left: number; top: number };
  onClose: () => void;
  // Gets the number of the row.
  onChoose: (at: number) => void;
};

// A menu like those of macOS. It has the keyboard while it is open.
export function Menu({ label, rows, columns, byKey, place, onClose, onChoose }: MenuProps) {
  const menu = useRef<HTMLDivElement>(null);
  const chosen = Math.max(
    rows.findIndex((row) => row.chosen),
    0,
  );
  const [at, setAt] = useState(chosen);
  // Not before the user goes to one, with the pointer or a key. One with columns marks
  // the one that is chosen, so the keys start from it.
  const [shown, setShown] = useState(byKey || columns !== undefined);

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
    const step = selectionStep(event) * (columns ?? 1) + (columns ? sideStep(event) : 0);
    const last = rows.length - 1;
    // It stays where there is none that way.
    if (step !== 0) goTo(shown && at + step >= 0 && at + step <= last ? at + step : at);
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
      data-columns={columns}
      style={{
        ...(columns && ({ "--columns": columns } as CSSProperties)),
        ...(place && { position: "fixed", bottom: "auto", zIndex: 3, ...place }),
      }}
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
          aria-label={row.picture ? row.name : undefined}
          aria-checked={row.chosen}
          tabIndex={-1}
          data-danger={row.danger}
          data-selected={shown && index === at ? "" : undefined}
          onMouseMove={() => goTo(index)}
          onClick={() => onChoose(index)}
        >
          {row.picture ?? (
            <>
              <span title={row.name}>{row.name}</span>
              {row.chosen && <DoneMark />}
            </>
          )}
        </div>
      ))}
    </div>
  );
}

// One to the right or to the left, in a menu that has columns: the row goes on in the one
// below, and in the one above. Any modifier makes it a different shortcut.
function sideStep(event: KeyboardEvent): number {
  if (event.shiftKey || event.altKey || event.metaKey || event.ctrlKey) return 0;
  if (event.key === "ArrowRight") return 1;
  if (event.key === "ArrowLeft") return -1;
  return 0;
}
