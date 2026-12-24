import { signs } from "./modifiers";
import { useHeld } from "./useHeld";

import "./awaited.css";

const WAITING = "キーを入力";

// What stands where a hotkey does while the keys to become it are waited for: the
// ones held down already, as soon as they are. Assistive technology is told that it
// waits, and not of each key.
export function AwaitedKeys() {
  const held = useHeld();
  if (held.length === 0) return <span className="awaited">{WAITING}</span>;
  return (
    <span role="img" aria-label={WAITING}>
      {held.map((modifier) => signs[modifier]).join(" ")}
    </span>
  );
}
